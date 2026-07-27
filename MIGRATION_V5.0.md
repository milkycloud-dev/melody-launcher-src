# NoteBuns Launcher v5.0.0 Migration Guide

## Обзор / Overview

v5.0.0 — крупный рефакторинг против антивирусных ложных срабатываний. Все изменения **функционально обратно совместимы** — клиент не теряет возможностей, только меняет способы их реализации.

v5.0.0 is a major refactor to eliminate antivirus false positives. All changes are **functionally backward-compatible** — the client does not lose capabilities, only changes their implementation.

---

## 1. Архитектурные изменения / Architecture Changes

### 1.1. Управление процессами (Process Management)

**Было:** `taskkill /F /T`, `kill -9`, `pkill -P` — запуск внешних утилит → антивирусные сигналы.

**Стало:** `sysinfo::System` + native API (`TerminateProcess`, `kill(2)`) → нет запуска сторонних процессов.

**Файлы:** `src-tauri/src/main.rs:38–77` (`kill_process_by_pid`), `src-tauri/src/minecraft/anticheat.rs:242–288` (`scan_cheat_processes_in`).

**Механизм:**
```rust
// Старое поведение (удалено)
std::process::Command::new("taskkill").args(&["/F", "/PID", ...]).output()

// Новое поведение
let mut system = System::new();
system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
// Ходим вниз по дереву процессов, завершаем потомков перед корнем
for pid in targets.iter().rev() {
    if let Some(process) = system.process(*pid) {
        process.kill();
    }
}
```

**Область действия:** строго потомки процесса, который лаунчер сам создал. Чужие процессы недостижимы.

---

### 1.2. Самообновление (Self-update)

**Было:** временный `.bat`/`.sh` в `%TEMP%` → `cmd /C` → подмена exe → дроппер-паттерн → ложные срабатывания.

**Стало:** rename-swap в пределах одного тома (атомарная операция ОС).

**Файлы:** `src-tauri/src/main.rs:297–462` (`perform_launcher_update`, `cleanup_update_leftovers`).

**Механизм:**
```
1. Скачиваем update → %INSTALL_DIR%/NoteBuns.update.new
2. Проверяем SHA-256 (если sidecar есть)
3. %INSTALL_DIR%/NoteBuns.exe → %INSTALL_DIR%/NoteBuns.update.old (rename)
4. %INSTALL_DIR%/NoteBuns.update.new → %INSTALL_DIR%/NoteBuns.exe (rename)
5. Запускаем новый exe, старый процесс exit(0)
6. На следующем старте cleanup_update_leftovers() удаляет .old
```

**Важно:** temp-файлы теперь в `%INSTALL_DIR%`, а не в `%TEMP%`. Переименование должно быть на одном томе.

---

### 1.3. Сканирование процессов (Anti-cheat)

**Было:** `System::new_all()` каждые 5 секунд + `refresh_all()` → читаем коммандные строки, память, окружение всех процессов ПК → открываем хэндлы → разведка вредоноса.

**Стало:** `ProcessRefreshKind::nothing()` (только имена) на переиспользуемом `System` → минимум доступов.

**Файлы:** `src-tauri/src/minecraft/anticheat.rs:117–187` (`start_inmemory_runtime_guard`).

**Механизм:**
```rust
// Создаётся один раз
let mut system = System::new();

// Каждый тик только обновляем имена
system.refresh_processes_specifics(
    ProcessesToUpdate::All,
    true,
    ProcessRefreshKind::nothing(), // ← ключевое
);

// Сканируем ПРОЦЕССЫ за O(n), не открывая хэндлы
if let Some(bad_proc) = scan_cheat_processes_in(&mut system) { ... }
```

---

### 1.4. Телеметрия (Telemetry Transport)

**Было:** непрозрачный бинарный конверт на порту `:8443` → C2-канал для сетевых фильтров.

**Стало:** самоописывающийся JSON с явными алгоритмами, User-Agent, TLS-порогом.

**Файлы:** `src-tauri/src/utils/crash_log_handler.rs:99–127` (конверт), `post_encrypted()`.

**Механизм:**
```json
{
  "schema": "notebuns.telemetry.v1",
  "client": {
    "product": "NoteBuns Launcher",
    "version": "v5.0.0"
  },
  "protection": {
    "key_algorithm": "RSA-OAEP-SHA256",
    "content_algorithm": "AES-256-GCM"
  },
  "encrypted_key": "...",  // зашифрованный AES-ключ
  "iv": "...",              // инициализационный вектор
  "data": "..."              // зашифрованная полезная нагрузка
}
```

Полезная нагрузка (RSA-OAEP + AES-256-GCM) остаётся **полностью непрозрачной** — инспектор видит схему защиты, но не содержимое.

---

### 1.5. Бинарник (Binary Packing Heuristics)

**Было:** `strip = true` → бинарник без таблицы символов → похож на распакованный payload.

**Стало:** `strip = "debuginfo"` → таблица символов сохранена → читаемый бинарник.

**Файлы:** `src-tauri/Cargo.toml:[profile.release]`.

**Проверка:**
```bash
# Было (уязвимо для heuristic):
$ nm NoteBuns.exe | wc -l
0

# Теперь (безопасно):
$ nm NoteBuns.exe | wc -l
1234  # символы видны
```

---

## 2. Защита данных игрока / Player Data Protection

### 2.1. Атомарная запись конфига (Atomic Config Write)

**Проблема:** `fs::write` обрезает файл до нуля перед записью → краш/выключение питания в этот момент → пустой `config.json` → игрок теряет все настройки.

**Решение:** temp + rename (атомарная операция ОС).

**Файлы:** `src-tauri/src/launcher/config.rs:321–373` (`write_json_atomic`, `read_json_or_default`).

**Механизм:**
```rust
fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value)?;

    // 1. Пишем в temp рядом (ОДНА папка — атомарность гарантирована)
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json)?;

    // 2. На Windows удаляем цель (не заменяет существующий файл)
    #[cfg(target_os = "windows")]
    let _ = fs::remove_file(path);

    // 3. Rename = атомарная подмена
    fs::rename(&tmp_path, path)
        .map_err(|e| { let _ = fs::remove_file(&tmp_path); e.to_string() })
}

fn read_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    if !path.exists() {
        return T::default();
    }

    let Ok(data) = fs::read_to_string(path) else {
        tracing::warn!("не прочитать {:?}", path);
        return T::default();
    };

    match serde_json::from_str::<T>(&data) {
        Ok(value) => value,
        Err(e) => {
            // Повреждённый файл НЕ затирается молча — копируется как .corrupt
            let backup = path.with_extension("json.corrupt");
            let _ = fs::rename(path, &backup);
            tracing::warn!("повреждён {:?}, сохранён в {:?}", path, backup);
            T::default()
        }
    }
}
```

**Места использования:**
- `get_config()` — загрузка на старт лаунчера
- `save_config()` — сохранение из UI
- `fetch_remote_config()` — кэш удалённых настроек

---

### 2.2. Сохранение клиентских настроек модов (Client Mod Preferences)

**Проблема:** сервер при синхе перезаписывал клиентские файлы (микрофон голосового чата, выбор шейдера, эмодзи), игрок видел "сброс настроек".

**Решение:** `USER_OWNED_FALLBACK` — встроенный список файлов, которые **никогда** не перезаписываются.

**Файлы:** `src-tauri/src/minecraft/sync.rs:157–199` (`USER_OWNED_FALLBACK`, `is_user_owned`).

**Защищённые пути:**
```rust
pub const USER_OWNED_FALLBACK: &[&str] = &[
    // Ванильные настройки
    "options.txt",          // раскладка, графика, звук
    "optionsof.txt",        // OptiFine
    "servers.dat",          // список серверов

    // Голосовой чат (Simple Voice Chat)
    "config/voicechat/voicechat-client.properties",  // микрофон, громкость, mode

    // Эмодзи
    "config/emojiful-client.toml",

    // Выбор шейдера и его параметры
    "config/iris.properties",
    "config/oculus.properties",

    // Настройки рендера
    "config/sodium-options.json",
    "config/embeddium-options.json",
    "config/rubidium-options.json",

    // Интерфейс
    "config/jei/jei-client.ini",
];
```

**Механизм (в `build_sync_plan`):**
```rust
for (rel, meta) in &index.files {
    // Если файл в USER_OWNED_FALLBACK или в серверном list user_owned
    if is_user_owned(&rel_norm, &index.user_owned) {
        if !game_dir.join(&rel_norm).exists() {
            // Скачиваем ТОЛЬКО если отсутствует (первый раз)
            plan.to_download.push(rel.clone());
        }
        // Никогда не перезаписываем, даже если сервер прислал новую версию
        continue;
    }

    // Остальное (моды, баланс) — синхронизируем по SHA-256
    if get_hash(&game_dir.join(&rel_norm)) != meta.sha256 {
        plan.to_download.push(rel.clone());
    }
}
```

**Важно:** сервер может расширять список через `index_v3.json:user_owned[]` (если что-то забыли). Fallback — только страховка.

---

### 2.3. Директории, которые НИКОГДА не трогаются (PROTECTED_PATHS)

**Файлы:** `src-tauri/src/minecraft/sync.rs:107–116` (`PROTECTED_PATHS`).

```rust
pub const PROTECTED_PATHS: &[&str] = &[
    "saves",              // игровые сохранения
    "screenshots",        // скриншоты
    "resourcepacks",      // ресурспаки
    "shaderpacks",        // шейдеры
    "options.txt",        // гиперссылка для удобства
    "logs",               // логи
    "crash-reports",      // отчёты о краше
    "servers.dat",        // кэшированные серверы
];
```

Эти папки **не сканируются** `sync.rs` вообще. Даже если сервер прислал в индексе что-то из этого — игнорируется.

---

## 3. Безопасность / Security

### 3.1. Подписанный вайтлист античита (Signed Anti-cheat Whitelist)

**Проблема:** вайтлист можно подменить через hosts/прокси на машине игрока → отключить античит → обход.

**Решение:** Ed25519-подпись, проверка вшитым публичным ключом, fail-closed.

**Файлы:**
- `src-tauri/src/minecraft/whitelist.rs` — загрузка и проверка
- `logs-agent/keys/ed25519_public.key` — встроенный ключ (хардкод в коде)
- `windows-runs/notebuns_admin.py` — CLI управления вайтлистом (не используется лаунчером)

**Механизм:**
```rust
pub const WHITELIST_PUBLIC_KEY_B64: &str = "1373BxWd3wFtH8mH5hfMGqMY+cPTc3OEfFqLUU1di5c=";
pub const WHITELIST_URL: &str = "https://download.inflexus.world/cloud/anticheat_whitelist.json";

pub async fn load_whitelist() {
    // GET вайтлист с сервера (кэш через ?t=UNIX)
    let body = client.get(&url).send().await?.text().await?;

    // Раскодируем конверт
    let envelope: SignedEnvelope = serde_json::from_str(&body)?;

    // Проверяем подпись
    let key_bytes = B64.decode(WHITELIST_PUBLIC_KEY_B64)?;
    let verifying_key = VerifyingKey::from_bytes(&key_arr)?;
    let raw = B64.decode(&envelope.payload)?;
    let sig_bytes = B64.decode(&envelope.sig)?;

    verifying_key.verify_strict(&raw, &signature)?;  // ← fail-closed: любая ошибка = NO

    // Разбираем payload
    let payload: WhitelistPayload = serde_json::from_slice(&raw)?;

    // Проверяем срок (rollback protection)
    if payload.expires > 0 && now_unix > payload.expires {
        return Err("Whitelist expired");
    }

    // Сохраняем в RAM
    *WHITELIST.write()? = Some(payload);
}
```

**Формат на сервере:**
```json
{
  "alg": "ed25519",
  "sig": "<base64 подпись по RAW bytes payload>",
  "payload": "<base64 JSON>"
}
```

**Использование:**
```rust
// В antichat.rs:
if whitelist::is_nickname_exempt(username) {
    // Игрок в списке exempt —械 полностью отключён
    continue;
}
if !whitelist::is_pack_hash_allowed(&sha256) {
    // Ресурспак не в списке разрешённых — блок
    trigger_anticheat_ban(...);
}
```

---

### 3.2. Безопасное открытие внешних ссылок (Safe External URL Opening)

**Проблема:** ссылки из удалённых источников (remote config, news.json) → `javascript:` URL → XSS в лаунчере → доступ к `window.__TAURI__`.

**Решение:** фронтенд валидирует схему перед открытием.

**Файлы:** `src/utils/safeOpen.ts`.

**Механизм:**
```typescript
export function isSafeExternalUrl(url: string): boolean {
  if (!url || typeof url !== "string") return false;

  try {
    const parsed = new URL(url);
    // Только http, https, mailto — остальное отклоняется
    return ["http:", "https:", "mailto:"].includes(parsed.protocol.toLowerCase());
  } catch {
    return false; // Не парсится как URL — опасно
  }
}

export async function openExternalSafely(url: string): Promise<void> {
  if (!isSafeExternalUrl(url)) {
    console.warn("[safeOpen] Blocked unsafe URL:", url);
    return; // Просто молча ничего не делаем
  }

  try {
    await openUrl(url); // Tauri opener
  } catch (err) {
    // Fallback ТОЛЬКО если валидирована схема
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
```

**Использование:** все ссылки на компонентах (News, Sidebar, etc.) → `openExternalSafely()`.

---

## 4. Версионирование и сборка / Versioning & Build

### 4.1. Версия — один источник истины

**Было:** версия дублирована в 4+ местах, при выпуске релиза старели файлы → игрок видит старую версию.

**Стало:** версия в `package.json`, остальное подставляется.

**Файлы:**
- `package.json:2` — `"version": "5.0.0"` (единственный источник)
- `src-tauri/Cargo.toml:3` — auto-обновляется из `package.json` перед сборкой
- `src-tauri/tauri.conf.json:4` — auto-обновляется
- `src/components/sidebar/Sidebar.tsx` — теперь получает из `__APP_VERSION__` (inject Vite)
- `vite.config.ts:define` — `__APP_VERSION__` = `pkg.version`

**Механизм:**
```typescript
// vite.config.ts
import pkg from "./package.json" assert { type: "json" };
// ↓ fallback без assert (для старых Node):
const pkg = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf-8"));

export default defineConfig({
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),      // "5.0.0"
    __BUILD_DATE__: JSON.stringify(new Date()...),     // "26.07.2026"
  },
});

// vite-env.d.ts
declare const __APP_VERSION__: string;
declare const __BUILD_DATE__: string;

// Sidebar.tsx
<span>{showMilky ? `MilkyCloud © 2026 (Сборка ${__BUILD_DATE__})` : `v${__APP_VERSION__}`}</span>
```

---

### 4.2. Профиль сборки (Release Profile)

**Файлы:** `src-tauri/Cargo.toml:[profile.release]`.

```toml
[profile.release]
lto = "fat"              # Оптимизация на этапе линковки
opt-level = 3            # Максимум по скорости
codegen-units = 1        # Лучше оптимизирует
panic = "abort"          # Меньше код на крах
strip = "debuginfo"      # ← ключевое: таблица символов СОХРАНЕНА
```

`strip = "debuginfo"` убирает только debug-секции, но оставляет `.symtab` и `.strtab` (имена функций/переменных). Бинарник выглядит как обычная программа, а не распакованный payload.

---

## 5. Миграция для разработчиков / Migration for Developers

### 5.1. Локальные изменения

Если вы работаете на версии < 5.0.0:

1. **Обновитесь:**
   ```bash
   git pull origin main
   git checkout v5.0.0  # или stay на main
   ```

2. **Пересоберите ноды модули (если версия Cargo.toml поменялась):**
   ```bash
   cargo clean
   cargo check --all
   npm install  # на случай new deps
   npm run build
   ```

3. **Запустите тесты:**
   ```bash
   cargo test --all
   npm run test  # если есть
   ```

### 5.2. Если вы добавляете новый код

- **Запись конфига:** используйте `launcher::config::write_json_atomic()`, не `fs::write()`.
- **Открытие URL:** используйте `openExternalSafely()`, не `window.open()` напрямую.
- **Процессы:** используйте `sysinfo::System`, не `Command::new("taskkill")`.
- **Защита данных:** добавляйте пути в `USER_OWNED_FALLBACK`, если они — клиентские.

### 5.3. Архивные коммиты

- `a9ecdcf` — release(v5.0.0): основной функционал
- `50db2c1` — fix(tests): версионирование
- `5174e03` — fix(version): версия в UI
- Перед v5.0.0 смотрите `MIGRATION_V4.0.md` (v4.0 → v4.4 изменения)

---

## 6. Известные ограничения / Known Limitations

### 6.1. Телеметрия по-прежнему на `:8443`

Одно изменение AV-признака нельзя закрыть в клиенте: исходящее соединение на нестандартный высокий порт с непрозрачным телом остаётся сигналом для сетевых фильтров.

**Решение:** на сервере повесить nginx на 443, проксирующий на `:8443`. **Это требует работы на сервере**, не в клиенте.

### 6.2. Anti-cheat по-прежнему blacklist-based

`PROHIBITED_PROCESSES` — это массив из 16 substring-проверок. Переименование exe (`cheatengine.exe` → `anally.exe`) его обойдёт. Это **известное ограничение дизайна**, не баг.

### 6.3. Версия в v5.0.0 exe остаётся "v4.4.0"

В уже разосланном бинарнике UI показывает v4.4.0, потому что фиксы версии закоммичены **после** тега. Функционально всё работает (телеметрия шлёт v5.0.0). Фиксится только новой сборкой.

---

## 7. Справочник / Reference

| Компонент | Файл | Задача |
|---|---|---|
| Управление процессами | `main.rs:38–77` | Завершение дерева процессов без shell-out |
| Self-update | `main.rs:297–462` | Rename-swap без temp-scripts |
| Anti-cheat scan | `anticheat.rs:242–288` | Refresh только имён процессов |
| Telemetry transport | `crash_log_handler.rs` | Самоописывающийся JSON конверт |
| Config write | `config.rs:321–373` | Atomic write temp+rename |
| User-owned paths | `sync.rs:157–199` | Fallback список защищённых файлов |
| Whitelist | `whitelist.rs` | Ed25519 verify fail-closed |
| Safe URLs | `safeOpen.ts` | Схема-валидация перед open |
| Версионирование | `vite.config.ts` | Inject __APP_VERSION__ в build |

---

## 8. Контакты / Contacts

Вопросы по миграции → проверьте сначала:
1. Коммиты: `git log --oneline v4.4.0..v5.0.0`
2. Тесты: `cargo test --all`
3. Локальная wiki (если есть)
