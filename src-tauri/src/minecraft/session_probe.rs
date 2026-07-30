// =============================================================================
// Наблюдение за игровой сессией / Game session observation
// =============================================================================
//
// Отвечает на два вопроса о запущенной игре:
//
//   1. Подключён ли НАШ процесс игры к игровому серверу.
//   2. Нет ли соединений к тому же серверу от ЧУЖИХ процессов.
//
// Живого процесса недостаточно, чтобы считать сессию действительной: значение
// имеет факт сетевого соединения, а не наличие процесса.
//
// Таблица соединений читается напрямую через GetExtendedTcpTable. Запускать
// netstat было бы проще, но каждый порождённый процесс — лишний повод для
// антивирусной эвристики, а их у нас и так хватает.
//
// Answers two questions about the running game:
//
//   1. Is OUR game process connected to the game server.
//   2. Are there connections to that same server from FOREIGN processes.
//
// A live process is not enough to call a session valid: what matters is the
// network connection, not the presence of a process.
//
// The connection table is read directly through GetExtendedTcpTable. Spawning
// netstat would be simpler, but every spawned process is another trigger for
// antivirus heuristics, and we have enough of those already.
// =============================================================================

/// Что лаунчер видит о сессии в данный момент.
/// What the launcher currently sees about the session.
#[derive(Debug, Clone, Copy, Default, serde::Serialize)]
pub struct SessionState {
    /// Наш процесс игры имеет установленное соединение с сервером.
    /// Our game process has an established connection to the server.
    pub game_connected: bool,

    /// Сколько соединений к тому же серверу открыто ДРУГИМИ процессами.
    /// How many connections to that same server are open by OTHER processes.
    pub foreign_connections: u32,
}

/// Проверяет соединения. `None` — проверить не удалось (не Windows либо отказ
/// системного вызова); вызывающий код должен трактовать это как «нет данных», а
/// не как нарушение.
///
/// Checks the connections. `None` means the check could not run (not Windows, or
/// the system call failed); the caller must treat that as "no data" rather than
/// as a violation.
#[cfg(windows)]
pub fn probe(game_pid: u32, server_ips: &[std::net::Ipv4Addr], server_port: u16) -> Option<SessionState> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
    };
    use windows::Win32::Networking::WinSock::AF_INET;

    if server_ips.is_empty() || game_pid == 0 {
        return None;
    }

    // Размер таблицы заранее неизвестен: спрашиваем нужный, потом читаем.
    // The table size is not known up front: ask for it, then read.
    let mut size: u32 = 0;
    unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        );
    }
    if size == 0 {
        return None;
    }

    let mut buf = vec![0u8; size as usize];
    let rc = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr() as *mut _),
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if rc != 0 {
        return None;
    }

    // MIB_TCP_STATE_ESTAB. Числом, а не константой: имя типа у неё менялось
    // между выпусками крейта, а значение в API зафиксировано.
    // MIB_TCP_STATE_ESTAB. A number rather than the constant: its type name has
    // moved between crate releases, while the API value is fixed.
    const ESTABLISHED: u32 = 5;

    let table = unsafe { &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
    let rows = unsafe {
        std::slice::from_raw_parts(
            table.table.as_ptr() as *const MIB_TCPROW_OWNER_PID,
            table.dwNumEntries as usize,
        )
    };

    let mut state = SessionState::default();

    for row in rows {
        if row.dwState != ESTABLISHED {
            continue;
        }
        // Порт лежит в сетевом порядке байт в младшем слове.
        // The port sits in network byte order in the low word.
        let remote_port = u16::from_be((row.dwRemotePort & 0xFFFF) as u16);
        if remote_port != server_port {
            continue;
        }
        let remote_ip = std::net::Ipv4Addr::from(u32::from_be(row.dwRemoteAddr));
        if !server_ips.contains(&remote_ip) {
            continue;
        }

        if row.dwOwningPid == game_pid {
            state.game_connected = true;
        } else {
            // Соединение к игровому серверу от процесса, которого мы не
            // запускали.
            //
            // A connection to the game server from a process we did not start.
            state.foreign_connections = state.foreign_connections.saturating_add(1);
        }
    }

    Some(state)
}

#[cfg(not(windows))]
pub fn probe(_game_pid: u32, _server_ips: &[std::net::Ipv4Addr], _server_port: u16) -> Option<SessionState> {
    None
}

/// Разрешает адрес игрового сервера в набор IPv4.
///
/// Адрес приходит от сервера авторизации, а не зашит в лаунчер: сменить его
/// нужно уметь без выпуска новой сборки.
///
/// Resolves the game server address into a set of IPv4 addresses.
///
/// The address comes from the auth server rather than being hardcoded: changing
/// it must not require shipping a new build.
pub fn resolve(host: &str, port: u16) -> Vec<std::net::Ipv4Addr> {
    use std::net::ToSocketAddrs;

    match (host, port).to_socket_addrs() {
        Ok(addrs) => addrs
            .filter_map(|a| match a.ip() {
                std::net::IpAddr::V4(v4) => Some(v4),
                std::net::IpAddr::V6(_) => None,
            })
            .collect(),
        Err(e) => {
            tracing::warn!("[Gate] Не удалось разрешить адрес сервера {}: {}", host, e);
            Vec::new()
        }
    }
}

/// Ищет уже запущенный процесс игры этой сборки.
///
/// Нужно после того, как лаунчер перезапустил сам себя при автообновлении:
/// игра продолжает работать, а поток подтверждений умер вместе со старым
/// процессом. Без этого игрок, ничего не нарушавший, выглядит как закрывший
/// лаунчер и получает кик через несколько минут.
///
/// Опознаём по java-процессу, чья командная строка ссылается на наш каталог
/// игры. Проверка каталога обязательна: у игрока может быть запущен и другой
/// Minecraft, к нашему серверу отношения не имеющий.
///
/// Finds an already-running game process from this installation.
///
/// Needed after the launcher restarts itself on auto-update: the game keeps
/// running while the stream of confirmations died with the old process. Without
/// this a player who did nothing wrong looks like someone who closed the
/// launcher and is kicked minutes later.
///
/// Identified by a java process whose command line references our game
/// directory. Checking the directory is essential: the player may well have a
/// different Minecraft running that has nothing to do with our server.
pub fn find_running_game(game_dir: &std::path::Path) -> Option<u32> {
    use sysinfo::System;

    let needle = game_dir.to_string_lossy().to_lowercase();
    if needle.is_empty() {
        return None;
    }

    let mut sys = System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    for (pid, proc_) in sys.processes() {
        let name = proc_.name().to_string_lossy().to_lowercase();
        if !name.contains("java") {
            continue;
        }
        let cmd = proc_
            .cmd()
            .iter()
            .map(|s| s.to_string_lossy().to_lowercase())
            .collect::<Vec<_>>()
            .join(" ");
        if cmd.contains(&needle) {
            return Some(pid.as_u32());
        }
    }
    None
}
