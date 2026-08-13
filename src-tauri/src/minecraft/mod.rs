// Модуль minecraft отвечает за подготовку и запуск клиента игры.
// The minecraft module is responsible for preparing and launching the game client.
// launch.rs — запуск, sync.rs — delta-sync V3, migrate.rs — миграция v2 -> v3,
// relocate.rs — перенос игровой папки.
// launch.rs — launching, sync.rs — V3 delta-sync, migrate.rs — v2 -> v3
// migration, relocate.rs — game folder relocation.
pub mod anticheat;
pub mod gate;
pub mod server_ping;
pub mod session_probe;
pub mod launch;
pub mod net_stack;
pub mod lockmod;
pub mod migrate;
pub mod relocate;
pub mod sync;
pub mod whitelist;

#[cfg(test)]
mod tests_v3;
