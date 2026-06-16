<p align="center"><img src="public/images/notebuns_icon_256.png" width="128" height="128" alt="NoteBuns Launcher icon"></p>

<h1 align="center">NoteBuns Launcher</h1>

<p align="center">Cross-platform Tauri 2 + Rust desktop Minecraft launcher and signed modpack orchestrator for the NoteBuns server. Atomic delta sync, Ed25519-verified updates and manifests, isolated Temurin Java provisioning, and transparent client integrity checks.</p>

<p align="center">
  <a href="https://github.com/milkycloud-dev/melody-launcher-src/actions/workflows/ci.yml"><img src="https://github.com/milkycloud-dev/melody-launcher-src/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/milkycloud-dev/melody-launcher-src/actions/workflows/release.yml"><img src="https://github.com/milkycloud-dev/melody-launcher-src/actions/workflows/release.yml/badge.svg" alt="Release"></a>
  <a href="https://github.com/milkycloud-dev/melody-launcher-minecraft/releases/latest"><img src="https://img.shields.io/github/v/release/milkycloud-dev/melody-launcher-minecraft" alt="Latest release"></a>
  <a href="https://github.com/milkycloud-dev/melody-launcher-minecraft/releases"><img src="https://img.shields.io/github/downloads/milkycloud-dev/melody-launcher-minecraft/total" alt="Downloads"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License: MIT"></a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-informational" alt="Platforms: Windows, macOS, Linux">
</p>

<p align="center"><a href="#english">English</a> | <a href="#русский">Русский</a></p>

---

<a id="english"></a>

## English

**Version 7.0.0** · Publisher: Sergi Marchenko · Homepage: [notebuns.inflexus.world](https://notebuns.inflexus.world) · Contact: milky@milkycloud.online

### 1. Overview

NoteBuns Launcher is an open-source desktop client that installs, synchronizes, verifies, and launches a modded Minecraft installation for the [NoteBuns](https://notebuns.inflexus.world) multiplayer server. Built on Tauri 2 and Rust with a React 19 + TypeScript UI, it ships as a lightweight cross-platform executable for Windows, macOS (Apple Silicon and Intel), and Linux.

Core responsibilities:

1. **Signed delta synchronization**: keeps the local modpack identical to the server manifest using SHA-256 / BLAKE3 verification and atomic file replacements while preserving player configs, keybinds, shaders, and saves.
2. **Isolated Java provisioning**: downloads and verifies a private Eclipse Temurin runtime inside the game directory so Minecraft always starts on a known, tested JVM.
3. **Cryptographically verified updates**: self-updates exclusively from GitHub Releases over TLS with Ed25519 signature verification against keys compiled into the binary.
4. **Transparent client integrity**: enforces fair multiplayer using local, Ed25519-signed modpack indexes and resource pack whitelists with quarantine support.

The application contains no ads, bundles no third-party software, does not modify system settings, and stays strictly within its own installation directory and per-user application data folder.

### 2. Quick start

#### For players

Download the latest signed build for Windows, macOS, or Linux from the official releases repository:
[github.com/milkycloud-dev/melody-launcher-minecraft/releases/latest](https://github.com/milkycloud-dev/melody-launcher-minecraft/releases/latest)

#### For developers

Prerequisites: Node.js 20+, Rust 1.77.2+ (stable toolchain), and platform-specific [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/milkycloud-dev/melody-launcher-src.git
cd melody-launcher-src
npm ci
```

Run frontend and Rust test suites:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Run in development mode or build a release bundle:

```bash
npx tauri dev
npx tauri build
```

### 3. Technology stack

| Layer | Technology |
|---|---|
| User interface | React 19, TypeScript, Vite, Tailwind CSS |
| Desktop runtime | Tauri 2 (system WebView; no bundled browser engine) |
| Application core | Rust (edition 2021), Tokio, Reqwest |
| Integrity & crypto | SHA-256, BLAKE3, Ed25519 (`ed25519-dalek`), RSA-OAEP-SHA256, AES-256-GCM |
| Testing & CI | Vitest, React Testing Library, `cargo test`, GitHub Actions |

### 4. Architecture & component responsibilities

| Component | Responsibility |
|---|---|
| `src-tauri/src/minecraft/sync.rs` | Delta synchronization of the modpack against the signed server index; SHA-256 comparison; atomic downloads |
| `src-tauri/src/minecraft/launch.rs` | Assembles the Java command line, classpath, and JVM parameters; starts and monitors the game |
| `src-tauri/src/minecraft/anticheat.rs` | Client integrity verification before and during a session |
| `src-tauri/src/minecraft/whitelist.rs` | Retrieval and Ed25519 signature verification of the exemption and resource pack allowlist |
| `src-tauri/src/minecraft/migrate.rs`, `relocate.rs` | Migration of legacy installations; moving the game directory between drives |
| `src-tauri/src/java/download.rs` | Provisioning and SHA-256 validation of the Eclipse Temurin Java runtime |
| `src-tauri/src/launcher/config.rs` | Reading and atomic writing of user settings |
| `src-tauri/src/utils/crash_log_handler.rs` | Session events, crash diagnostics, and abuse-prevention reporting |
| `src-tauri/src/utils/hash.rs` | SHA-1, SHA-256, and BLAKE3 file hashing |

### 5. Behaviours that security software may flag

This section documents every operation that heuristic engines commonly treat as suspicious, the reason it exists, and the constraints applied to it. All of it is directly observable in the published source.

#### 5.1 Process enumeration

**Observed behaviour.** Every five seconds during an active game session the launcher enumerates running process names.

**Purpose.** Detection of memory editors and injection tools used to cheat in multiplayer (for example Cheat Engine, debuggers, known injector utilities).

**Constraints.** Only process *names* are requested. The launcher does not read command lines, environment blocks, memory, loaded modules, or handles of any process. Enumeration stops when no game session is running.

#### 5.2 Process termination

**Observed behaviour.** The launcher can terminate a process tree.

**Purpose.** Ending the game session when a violation is detected, and stopping the game when the user closes the launcher.

**Constraints.** Termination is limited to the Java process the launcher itself started and its descendants. The target is resolved by walking the parent-child tree downward from the launcher's own child process, so unrelated processes cannot be reached. Termination uses the native operating-system API; the launcher does not invoke `taskkill`, `kill`, `pkill`, or any external utility.

#### 5.3 Replacement of the launcher executable

**Observed behaviour.** The launcher can download a new copy of itself and replace the running executable.

**Purpose.** Delivering updates without requiring a manual reinstall.

**Constraints.** The update is downloaded exclusively from the project's GitHub releases over TLS. Every release file is accompanied by an Ed25519 signature that covers the file name and its SHA-256. The launcher checks it against public keys compiled into the executable before installation; a missing, invalid, or mismatched signature aborts the update. Installation is performed by renaming files within the installation directory. No temporary scripts are written and no command interpreter is invoked. The previous executable is retained and removed on the next start. A failed swap is rolled back automatically. Updates are only ever applied when the published version is strictly newer than the installed one.

#### 5.4 Downloading and executing a Java runtime

**Observed behaviour.** The launcher downloads an archive, extracts it, and executes a binary from it.

**Purpose.** Minecraft requires a Java runtime. The launcher provisions a private copy rather than depending on a system-wide installation, so the game always runs on a known, tested version.

**Constraints.** The runtime is Eclipse Temurin, downloaded over TLS from the official Adoptium distribution. Its SHA-256 is verified against a value compiled into the launcher before extraction. Archive extraction rejects absolute paths and directory traversal, so entries cannot be written outside the target directory. The runtime is installed inside the game directory and is used only to start Minecraft.

#### 5.5 Encrypted outbound network traffic

**Observed behaviour.** The launcher sends encrypted payloads to `handler.milkycloud.online` over TLS.

**Purpose.** Session accounting, crash diagnostics, and abuse prevention. See section 7.

**Constraints.** The transport is HTTPS. The request body is JSON with named fields that identify the product, its version, and the protection algorithms in use (RSA-OAEP-SHA256 for the key, AES-256-GCM for the content); only the payload itself is encrypted. The request carries a User-Agent naming the product, version, and homepage. Encryption protects player data in transit; it is not used to conceal the protocol, whose structure is documented here and in the source.

#### 5.6 Hardware fingerprint

**Observed behaviour.** The launcher derives a stable identifier from machine characteristics.

**Purpose.** Correlating a sanctioned account with the machine it used, so that a banned cheater cannot immediately return under a new nickname.

**Constraints.** The identifier is a truncated SHA-256 digest of the operating system name and version, CPU architecture, the local account name, the CPU model string, and the total installed memory. It is a one-way hash; the source values cannot be recovered from it. No serial numbers, disk identifiers, MAC addresses, or hardware IDs are read.

### 6. Client integrity verification

The launcher enforces the published modpack. The mechanism is entirely local: rules are loaded once at start-up and evaluated in memory, with no network request per check.

- **Reference set.** At start-up the launcher loads the server's file index, which lists every legitimate file with its expected size and SHA-256. The index is signed with Ed25519 and rejected if the signature does not verify. The last verified copy is kept in the game directory, so verification stays in force when the server cannot be reached.
- **Start-up verification.** Before the game launches, the contents of `resourcepacks/` and `texturepacks/` are compared against the reference set. Unrecognised packs are moved to `resourcepacks-quarantine/` inside the game directory and returned automatically once they are permitted. If a file can be neither moved nor removed, the launch is refused.
- **Session verification.** While the game runs, `mods/`, `resourcepacks/`, and `texturepacks/` are re-examined every five seconds. A file that is absent from the reference set is removed (packs go to quarantine) and the session is ended. A file that is present but whose content no longer matches the expected size and hash is treated the same way, which detects a legitimate file whose contents were swapped after launch. Hashes are recomputed only for files whose modification time changed, so untouched files impose no disk cost.
- **Resource pack whitelist.** Resource packs are matched by SHA-256 against a list published by the server. This blocks packs that grant an unfair advantage, such as X-Ray textures or transparent blocks, while allowing players to request that a cosmetic pack be added to the permitted list.
- **Exemption list integrity.** The list of exempt nicknames and permitted pack hashes is signed with Ed25519 and verified against a public key compiled into the launcher. A list that fails verification or has expired is discarded and full enforcement remains in effect. When the list cannot be retrieved, the last verified copy is used for at most 14 days. Consequently the list cannot be forged locally to disable verification, and blocking the server does not weaken it.
- **Scope.** Verification is confined to the game directory. The launcher does not inspect, modify, or report on unrelated files, applications, or user documents.

### 7. Telemetry and abuse prevention

Multiplayer integrity requires that sanctions be enforceable. Telemetry exists solely for session accounting, crash diagnostics, and abuse prevention; it is never used for advertising, profiling, or resale, and no data is shared with third parties.

- **Events reported.** Launcher start, game session start, game session end, launcher exit, integrity violation, and game crash.
- **Data transmitted.** Player nickname, derived hardware fingerprint, network interface address, OS name and version, CPU model and core count, total and allocated memory, launcher version, and timestamps. Violation reports additionally name the offending file or process and the reason. Crash reports include the tail of the game log, and only when the user has left crash reporting enabled in settings.
- **Not collected.** Browsing history, credentials, documents, keystrokes, screenshots, clipboard contents, contacts, location, and the contents of any file outside the game directory.
- **User control.** Crash report submission is a toggle in the launcher settings.

### 8. Build and release verification

Release binaries are built automatically by [GitHub Actions](.github/workflows/release.yml) directly from the source in this repository and published as GitHub release assets, each accompanied by an Ed25519 signature file (`.sig`).

The release profile applies ordinary compiler optimization only. No packer, protector, obfuscator, or anti-debugging technique is used at any stage, and the build script performs no code generation beyond the standard Tauri step.

### 9. Reporting a false positive or vulnerability

- **Security vulnerabilities**: see [SECURITY.md](SECURITY.md) for private disclosure instructions.
- **Antivirus false positives**: if this application has been classified as malicious, please re-evaluate using the public source, build workflow, release artefacts, and section 5 above. Contact: milky@milkycloud.online.

### 10. Contributing & license

Contributions, bug reports, and pull requests are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) and our [Code of Conduct](CODE_OF_CONDUCT.md) before opening a PR. See [CHANGELOG.md](CHANGELOG.md) for release history.

Licensed under the [MIT License](LICENSE).

---

<a id="русский"></a>

## Русский

**Версия 7.0.0** · Издатель: Sergi Marchenko · Сайт: [notebuns.inflexus.world](https://notebuns.inflexus.world) · Контакт: milky@milkycloud.online

### 1. Обзор

NoteBuns Launcher - настольный клиент с открытым исходным кодом, который устанавливает, синхронизирует, проверяет и запускает модифицированную сборку Minecraft для сервера [NoteBuns](https://notebuns.inflexus.world). Построен на Tauri 2 и Rust с интерфейсом на React 19 и TypeScript; собирается под Windows, macOS (Apple Silicon и Intel) и Linux.

Основные задачи:

1. **Подписанная дельта-синхронизация**: поддерживает локальную сборку в точном соответствии с серверным манифестом (SHA-256 / BLAKE3, атомарная замена файлов), сохраняя настройки игрока, бинды, шейдеры и миры.
2. **Изолированная среда Java**: скачивает и проверяет отдельную копию Eclipse Temurin внутри папки игры, чтобы Minecraft всегда запускался на проверенной JVM.
3. **Криптографически проверенные обновления**: самообновление происходит только из GitHub Releases по TLS с проверкой подписи Ed25519 открытыми ключами, вшитыми в бинарник.
4. **Прозрачная проверка целостности**: защищает честную игру локальными правилами на основе подписанных Ed25519 списков сборки и вайтлиста ресурспаков с поддержкой карантина.

Приложение не содержит рекламы, не устанавливает стороннее ПО, не изменяет системные настройки и не выходит за пределы каталога установки и пользовательской папки данных приложения.

### 2. Быстрый старт

#### Для игроков

Скачайте актуальную подписанную сборку для Windows, macOS или Linux из репозитория релизов:
[github.com/milkycloud-dev/melody-launcher-minecraft/releases/latest](https://github.com/milkycloud-dev/melody-launcher-minecraft/releases/latest)

#### Для разработчиков

Требования: Node.js 20+, Rust 1.77.2+ (stable) и системные зависимости [Tauri 2](https://v2.tauri.app/start/prerequisites/).

```bash
git clone https://github.com/milkycloud-dev/melody-launcher-src.git
cd melody-launcher-src
npm ci
```

Запуск тестов фронтенда и Rust:

```bash
npm test
cargo test --manifest-path src-tauri/Cargo.toml
```

Запуск в режиме разработки или релизная сборка:

```bash
npx tauri dev
npx tauri build
```

### 3. Технологии

| Уровень | Технологии |
|---|---|
| Интерфейс | React 19, TypeScript, Vite, Tailwind CSS |
| Среда выполнения | Tauri 2 (системный WebView, без встроенного браузерного движка) |
| Ядро приложения | Rust (edition 2021), Tokio, Reqwest |
| Целостность и криптография | SHA-256, BLAKE3, Ed25519 (`ed25519-dalek`), RSA-OAEP-SHA256, AES-256-GCM |
| Тестирование и CI | Vitest, React Testing Library, `cargo test`, GitHub Actions |

### 4. Архитектура и назначение компонентов

| Компонент | Назначение |
|---|---|
| `src-tauri/src/minecraft/sync.rs` | Дельта-синхронизация сборки с подписанным серверным индексом, сверка SHA-256, атомарная загрузка |
| `src-tauri/src/minecraft/launch.rs` | Формирование командной строки Java, classpath и параметров JVM, запуск и контроль игры |
| `src-tauri/src/minecraft/anticheat.rs` | Проверка целостности клиента до и во время сессии |
| `src-tauri/src/minecraft/whitelist.rs` | Получение и проверка подписи Ed25519 у списка исключений и разрешённых ресурспаков |
| `src-tauri/src/minecraft/migrate.rs`, `relocate.rs` | Миграция старых установок, перенос каталога игры между дисками |
| `src-tauri/src/java/download.rs` | Установка и проверка SHA-256 среды выполнения Java Eclipse Temurin |
| `src-tauri/src/launcher/config.rs` | Чтение и атомарная запись пользовательских настроек |
| `src-tauri/src/utils/crash_log_handler.rs` | События сессии, диагностика сбоев и предотвращение злоупотреблений |
| `src-tauri/src/utils/hash.rs` | Хеширование файлов SHA-1, SHA-256 и BLAKE3 |

### 5. Поведение, вызывающее срабатывание эвристик

Ниже описана каждая операция, которую эвристические механизмы антивирусов традиционно считают подозрительной, причина её наличия и наложенные ограничения. Всё перечисленное наблюдаемо в опубликованных исходных текстах.

#### 5.1 Перечисление процессов

**Наблюдаемое поведение.** Каждые пять секунд во время игровой сессии приложение перечисляет имена запущенных процессов.

**Назначение.** Обнаружение редакторов памяти и средств внедрения кода, применяемых для получения преимущества в многопользовательской игре.

**Ограничения.** Запрашиваются только *имена* процессов. Приложение не читает командные строки, блоки окружения, память, загруженные модули и дескрипторы каких-либо процессов. Вне игровой сессии перечисление не выполняется.

#### 5.2 Завершение процессов

**Наблюдаемое поведение.** Приложение может завершить дерево процессов.

**Назначение.** Прекращение игровой сессии при обнаружении нарушения и остановка игры при закрытии лаунчера.

**Ограничения.** Завершение ограничено процессом Java, который запустил сам лаунчер, и его потомками. Цель определяется обходом дерева «родитель-потомок» вниз от собственного дочернего процесса, поэтому посторонние процессы недостижимы. Используется системный интерфейс ОС; утилиты `taskkill`, `kill`, `pkill` и иные внешние программы не вызываются.

#### 5.3 Замена исполняемого файла лаунчера

**Наблюдаемое поведение.** Приложение может загрузить свою новую копию и заменить работающий исполняемый файл.

**Назначение.** Доставка обновлений без ручной переустановки.

**Ограничения.** Обновление загружается исключительно из релизов проекта на GitHub по TLS. К каждому файлу релиза приложена подпись Ed25519, охватывающая имя файла и его SHA-256. До установки лаунчер проверяет её открытыми ключами, вшитыми в исполняемый файл. Если подписи нет, она не сходится или относится к другому файлу, обновление прерывается. Установка выполняется переименованием файлов внутри каталога установки: временные сценарии не создаются, командный интерпретатор не запускается. Предыдущий исполняемый файл сохраняется и удаляется при следующем запуске. При неудачной замене выполняется автоматический откат. Обновление применяется только если опубликованная версия строго новее установленной.

#### 5.4 Загрузка и запуск среды Java

**Наблюдаемое поведение.** Приложение загружает архив, распаковывает его и запускает содержащийся в нём исполняемый файл.

**Назначение.** Minecraft требует среды выполнения Java. Лаунчер устанавливает отдельную копию вместо использования системной, чтобы игра всегда работала на известной проверенной версии.

**Ограничения.** Используется Eclipse Temurin, загружаемый по TLS из официального дистрибутива Adoptium. Его SHA-256 сверяется со значением, вшитым в лаунчер, до распаковки. При распаковке отвергаются абсолютные пути и выход за пределы каталога. Среда размещается внутри каталога игры и применяется только для запуска Minecraft.

#### 5.5 Шифрованный исходящий трафик

**Наблюдаемое поведение.** Приложение отправляет шифрованные сообщения на `handler.milkycloud.online` по TLS.

**Назначение.** Учёт сессий, диагностика сбоев и предотвращение злоупотреблений. См. раздел 7.

**Ограничения.** Транспорт: HTTPS. Тело запроса представляет собой JSON с именованными полями, указывающими продукт, его версию и алгоритмы защиты (RSA-OAEP-SHA256 для ключа, AES-256-GCM для содержимого); шифруется только полезная нагрузка. Запрос снабжён заголовком User-Agent с названием продукта, версией и адресом сайта. Шифрование защищает данные игроков при передаче и не служит сокрытию протокола.

#### 5.6 Отпечаток оборудования

**Наблюдаемое поведение.** Приложение вычисляет устойчивый идентификатор машины.

**Назначение.** Сопоставление наказанной учётной записи с использованным устройством, чтобы заблокированный нарушитель не возвращался немедленно под новым псевдонимом.

**Ограничения.** Идентификатор: усечённый хеш SHA-256 от названия и версии ОС, архитектуры процессора, имени локальной учётной записи, строки модели процессора и общего объёма памяти. Преобразование одностороннее. Серийные номера, идентификаторы дисков, MAC-адреса и аппаратные идентификаторы не считываются.

### 6. Проверка целостности клиента

Лаунчер обеспечивает соответствие опубликованной сборке. Механизм полностью локальный: правила загружаются один раз при запуске и вычисляются в памяти, без сетевого запроса на каждую проверку.

- **Эталонный набор.** При запуске загружается серверный индекс файлов с ожидаемым размером и SHA-256. Индекс подписан Ed25519 и отбрасывается при неверной подписи. Последняя проверенная копия хранится в каталоге игры, поэтому проверки действуют и без связи с сервером.
- **Проверка при запуске.** До старта игры содержимое `resourcepacks/` и `texturepacks/` сверяется с эталонным набором. Неопознанные пакеты переносятся в `resourcepacks-quarantine/` внутри каталога игры и возвращаются сами, когда их разрешат.
- **Проверка во время сессии.** Во время игры `mods/`, `resourcepacks/` и `texturepacks/` перепроверяются каждые пять секунд. Посторонний или изменённый файл удаляется (пакеты уходят в карантин), а сессия прекращается. Хеши пересчитываются только при изменении времени модификации файла.
- **Вайтлист ресурспаков.** Ресурспаки сверяются по SHA-256 со списком, публикуемым сервером. Это блокирует X-Ray и читерские текстуры, оставляя возможность одобрить косметические пакеты.
- **Целостность списка исключений.** Список освобождённых псевдонимов и разрешённых хешей подписан Ed25519 и проверяется открытым ключом, вшитым в лаунчер. При недоступности сервера последняя проверенная копия действует не более 14 дней.
- **Область действия.** Проверка ограничена каталогом игры и не затрагивает посторонние файлы или документы пользователя.

### 7. Телеметрия и предотвращение злоупотреблений

Телеметрия используется исключительно для учёта сессий, диагностики сбоев и предотвращения злоупотреблений; данные не используются для рекламы или профилирования и не передаются третьим лицам.

- **Передаваемые события.** Запуск лаунчера, начало и завершение игровой сессии, выход из лаунчера, нарушение целостности, сбой игры.
- **Передаваемые данные.** Игровой псевдоним, вычисленный отпечаток оборудования, адрес сетевого интерфейса, название и версия ОС, модель и число ядер процессора, общий и выделенный объём памяти, версия лаунчера, временные метки. Отчёты о сбоях включают конец журнала игры только при включённой пользователем настройке.
- **Не собирается.** История посещений, учётные данные, документы, нажатия клавиш, снимки экрана, буфер обмена, контакты, местоположение и файлы вне каталога игры.
- **Управление.** Отправка отчётов о сбоях отключается в настройках лаунчера.

### 8. Сборка и проверка релизов

Релизные бинарники собираются автоматически через [GitHub Actions](.github/workflows/release.yml) из исходных текстов этого репозитория и публикуются с файлами подписей Ed25519 (`.sig`).

Релизный профиль применяет только стандартную оптимизацию компилятора. Упаковщики, протекторы, обфускаторы и приёмы противодействия отладке не используются.

### 9. Сообщения об уязвимостях и ложных срабатываниях

- **Уязвимости безопасности**: порядок приватного уведомления описан в [SECURITY.md](SECURITY.md).
- **Ложные срабатывания антивирусов**: исходные тексты, процесс сборки и артефакты релизов открыты, а поведение описано в разделе 5. Контакт: milky@milkycloud.online.

### 10. Участие в разработке и лицензия

Мы рады баг-репортам и pull request'ам. Перед отправкой изменений ознакомьтесь с [CONTRIBUTING.md](CONTRIBUTING.md) и [Кодексом поведения](CODE_OF_CONDUCT.md). История изменений доступна в [CHANGELOG.md](CHANGELOG.md).

Распространяется под лицензией [MIT](LICENSE).
