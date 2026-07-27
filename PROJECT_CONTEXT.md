# PROJECT_CONTEXT — NoteBuns Launcher

**Session date:** 2026-07-27
**Version at session start:** 4.4.0 → **at session end:** 5.0.2
**Repository (source, `origin`):** `https://github.com/milkycloud-dev/melody-launcher-src`
**Repository (public, launcher-facing):** `https://github.com/milkycloud-dev/melody-launcher-minecraft`
**Working directory:** repository root
**Test suite:** 38 passing, 0 failing

> Self-contained handover document. Everything needed to resume without
> re-running research is below.

---

## 1. Executive Summary

### 1.1 Initial problem statement

The user opened the session with a Tauri 2 + React 19 + Rust Minecraft launcher
("NoteBuns", publisher MilkyDev / Sergi Marchenko) suffering four independent
problems:

1. **Antivirus false positives.** The launcher was intermittently flagged as
   malicious. The user's hypothesis was that build-time obfuscation caused it.
2. **Player settings reset on every rejoin.** Keybinds, shader selection and mod
   configs did not survive a session.
3. **No anti-cheat exemption mechanism.** No way to let admins/testers run with
   anti-cheat disabled, or to permit specific resource packs.
4. **Repository bloat.** 26.7 GB of build artefacts and archives.

### 1.2 Objectives pursued

| # | Objective | Status |
|---|---|---|
| 1 | Reclaim disk space | Done — 26.7 GB freed |
| 2 | Full code audit (agent work, bugs, security) | Done — 5 High, 10 Medium, 11 Low |
| 3 | Eliminate AV false-positive triggers | Largely done; **signing still missing** |
| 4 | Fix settings persistence | Done |
| 5 | Signed anti-cheat whitelist + admin CLI | Done (largely pre-existing) |
| 6 | Fix all audit findings | Done except two accepted-risk items |
| 7 | Blue (sky) theme instead of green | Done |
| 8 | In-app changelog fed from the public repo | Done |
| 9 | Analyst-oriented README for AV labs | Done |
| 10 | Desktop shortcut on launch | Done |

### 1.3 Critical unresolved finding

**Every Windows release ever published is unsigned.** `gh secret list` returns
only `MANIFEST_ED25519_PUB`, `MANIFEST_SYM_KEY`, `RELEASES_GITHUB_TOKEN`. The
workflow's signing step exits early when `WINDOWS_CERTIFICATE` is absent. This is
the dominant cause of detections and outweighs every code change made this
session.

---

## 2. Research & Deep-Dive Findings

### 2.1 Antivirus detection — root-cause investigation

The user's hypothesis (build obfuscation) was **disproved**. Evidence gathered:

| Check | Method | Result |
|---|---|---|
| Build-script obfuscation | Read `src-tauri/build.rs` | Empty — only `tauri_build::build()`. XOR key embedding was removed back in V3. |
| Custom compiler flags | Searched for `.cargo/config.toml` | None exists. No `RUSTFLAGS` anywhere. |
| CI extra flags | Grepped `release.yml` | None passed. |
| Source-level obfuscation | Grepped for `xor`/`obfusc`/cryptic identifiers | Only legitimate base64 (public key, log attachment). `crash_log_handler.rs` had already been de-obfuscated before this session. |
| Symbol stripping | `strip = true` in `[profile.release]` | Confirmed present; changed to `"debuginfo"`. |

**Empirical binary measurement** (release build, Windows MSVC, 10 min 12 s):

```
size:                9.9 MB
.rs source paths:    1002
module name strings: 72   (anticheat, whitelist, crash_log_handler, minecraft)
PDB reference:       present (NoteBuns.pdb, 3.8 MB alongside)
Rust mangled symbols: 0
```

**Correction recorded during the session:** the `strip = true → "debuginfo"`
change was initially described as a major AV lever. On **Windows MSVC this is
largely wrong** — Rust symbols live in the separate `.pdb`, never in the `.exe`,
so `strip` matters far less than on ELF. The change is still correct (preserves
the debug directory and PDB link) but is **not** a significant detection factor.
The Cargo.toml comment was rewritten to say so.

Note: GNU `nm` and `strings` from Git Bash **do not read PE/COFF** — both
returned 0 on a valid 9.9 MB binary. Use PowerShell byte-scanning instead:

```powershell
$p="...\target\release\NoteBuns.exe"; $b=[IO.File]::ReadAllBytes($p)
$t=[Text.Encoding]::ASCII.GetString($b)
"rs_paths: " + ([regex]::Matches($t,'[A-Za-z0-9_\\/\.\-]+\.rs')).Count
```

### 2.2 Ranked detection causes (final assessment)

| Rank | Cause | Removable? |
|---|---|---|
| 1 | **Binary is unsigned** | Requires a CA certificate — user action |
| 2 | **Zero file reputation** | EV cert (instant) or accumulated downloads |
| 3 | JRE download → extract → execute | No — inherent; hash-verified |
| 4 | Third-party IP-lookup services | **Removed this session** |
| 5 | Opaque payload to nonstandard port `:8443` | Needs nginx on 443 — server-side |
| 6 | Process enumeration | No — core anti-cheat function; minimised |
| 7 | NSIS installer artefact | Attempted removal — **had to be reverted**, see 3.7 |
| 8 | Empty version resource | **Fixed this session** |

### 2.3 Self-signed certificate evaluation

`signing/` contains **only** `NoteBuns-codesign-public.cer` — the public half. No
`.pfx`/`.p12`/`.key` exists, so signing with it is physically impossible.

Even with a private key, a self-signed certificate gives **≈0% detection
benefit**: no chain to a trusted root, Windows shows "Unknown Publisher",
SmartScreen still blocks. Self-signing is a common malware practice, so some
engines treat an untrusted signature as *more* suspicious than none.

Only CA-issued certificates help:
- **OV** (~$200–400/yr) — valid signature, reputation accrues with downloads
- **EV** (~$300–600/yr, hardware token) — immediate SmartScreen reputation
- Since 2023 all such certs require HSM/token storage, so CI signing needs a
  cloud service. **Azure Trusted Signing** (~$9/mo) is the practical option;
  SignPath is free for OSS.

### 2.4 Settings-reset root cause

`PROTECTED_PATHS` (sync.rs) already covered `saves`, `screenshots`,
`resourcepacks`, `shaderpacks`, `options.txt`, `logs`, `crash-reports`,
`servers.dat` — but **not `config/`**, where all mod keybinds and shader
selection live.

The user rejected a blanket `config/` exclusion: *"we are changing mods config
frequently — if we exclude config we just cannot change mods config."* Correct
objection. The resolution was a **per-file** split, not per-directory, because
mods keep client and server files side by side (e.g. Simple Voice Chat has both
`voicechat-client.properties` and `voicechat-server.properties`).

A second, independent cause was found: `fs::write` truncates in place, so a
crash mid-write leaves a zero-length `config.json`.

### 2.5 Two-repository topology

The launcher must read **only** from the public repo. Verified all three
endpoints:

| Data | Source | Status |
|---|---|---|
| Remote settings | `melody-launcher-minecraft` (`config.rs:499`) | Correct already |
| Release lookup | `melody-launcher-minecraft` (`fetchmanifest.rs:102`) | Correct already |
| Changelog | initially pointed at `-src` | **Fixed** |

A user report of "no commits pushed" was traced to them viewing the public
mirror, which only updates when the release job's mirror step runs. Pushes to
`-src` were confirmed via `git ls-remote` and the GitHub API.

### 2.6 Splash animation performance investigation

User report: animation very slow for some players after pressing Play.

Root cause found in `PlaySplashOverlay.tsx`: each of 110 particles drew with
`ctx.shadowBlur = 10 * scale`, and `scale` reaches `14.0` — a blur radius of up
to **140 px, 110 times per frame**. Canvas shadow blur is among the most
expensive 2D operations; this alone drops integrated graphics to single-digit
FPS.

Secondary: `requestAnimationFrame` was scheduled unconditionally, running for the
entire launcher lifetime and calling `clearRect` 60×/s on an empty canvas.

Residual, **not fixable in code**: launching the game saturates the CPU during
modpack load, and the launcher window minimises — WebViews throttle animation
callbacks for background windows by design.

### 2.7 "Blue slimes" investigation

Not a particle type. The block animation drew a **solid-colour fallback square**
when a texture had not finished loading. It was `#4ade80` (green, read as slime)
before the palette change and `#38bdf8` (blue) after.

**The animation exists in two independent copies** — this caused an incomplete
first fix:
- `src/components/splash/PlaySplashOverlay.tsx` — in-app overlay, fires on Play
- `index.html` — startup splash, shown before the window opens

Both are now fixed. Verification command:

```bash
grep -rn "fillRect(-hs\|fillRect(-renderSize\|fillStyle = '#38bdf8'" index.html src/
# must return nothing
```

### 2.8 Credential exposure (remediated immediately)

`creds/creds.txt` contains live **root passwords for two production servers**
(download host `94.26.249.202`, game host `212.41.30.76`) and was **not
gitignored**. It was untracked but one `git add -A` from permanent capture.
Added to `.gitignore` at session start. Git history confirmed clean —
`logs-agent/keys/` private keys were never committed either.

`windows-runs/server.local.json` (the admin CLI's credential cache) was verified
already ignored.

> **Never** echo the contents of `creds/creds.txt` into output, commits, or
> documents.

### 2.9 Prior-session work discovered in flight

Substantial uncommitted work existed at session start and was **not** authored
this session: `whitelist.rs`, `safeOpen.ts`, `windows-runs/` (admin CLI + test
bat), the zip-slip fix (`enclosed_name()`), the code-signing CI scaffold, the
telemetry de-obfuscation, and the `is_user_owned` server-driven mechanism.

---

## 3. Key Architectural & Design Decisions

### 3.1 Native process termination, scoped to own tree

**Decision.** Replace `taskkill /F /T`, `kill`, `pkill` shell-outs with
`sysinfo`'s native `Process::kill()`, limited to the launcher's own spawned Java
child and its descendants.

**Rationale.** Spawning an external process-killing utility is a classic malware
signal. Walking the parent-child tree downward from our own child makes it
impossible to reach unrelated processes even on a caller bug. No new dependency
(`sysinfo` was already present), and it works cross-platform without `unsafe`.

### 3.2 Rename-swap self-updater

**Decision.** Remove the temporary `.bat`/`.sh` + `cmd /C` mechanism. Stage the
new binary **next to the current executable**, verify SHA-256, rename current →
`.old`, rename new → current, spawn, exit. Sweep `.old` on next start.

**Rationale.** "Download → write script to Temp → run via interpreter → replace
own .exe" is exactly dropper behaviour. Windows forbids overwriting a running
`.exe` but **permits renaming it**. Staging next to the executable matters
because rename is atomic only within one volume, and Temp is often on another
drive.

**Two follow-on bugs this introduced** (both fixed, see 3.3 and 3.7):
macOS destruction, and the single-instance handover.

### 3.3 Update handover via `--updated-from=<pid>`

**Decision.** The spawned new launcher receives the old PID and waits for it to
exit **before** `tauri::Builder` runs.

**Rationale.** `tauri-plugin-single-instance` initialises inside the builder. If
the old process is still alive, the new one forwards its args and exits
immediately; the old one then calls `app.exit(0)`, leaving **no launcher
running**. The update landed on disk, so it appeared as "the update button just
closes the program". The old `.bat` used `timeout /t 2` for this. 15 s timeout so
a hung predecessor cannot block startup permanently.

### 3.4 Anti-cheat: content verification with metadata gating

**Decision.** Store `path → {sha256, size}` from the server index. On each 5 s
tick, compare size first (metadata only); hash **only** when size matches *and*
mtime changed since last verification.

**Rationale.** The index previously stored names/paths only, so swapping the
*contents* of an allowed mod while keeping its filename went undetected for the
whole session. Hashing every mod every 5 s would be unacceptable; size is a free
pre-filter, and mtime gating means untouched files cost nothing.

### 3.5 Ed25519-signed whitelist, fail-closed

**Decision.** The exemption list is signed server-side; the launcher verifies
against an embedded public key. Any failure — bad signature, expiry, network
error — yields an **empty** whitelist with full enforcement.

**Rationale.** The whitelist is an anti-cheat **bypass channel**. Unsigned, any
player could redirect it via hosts file or local proxy and disable anti-cheat for
themselves; TLS does not help because the redirect happens on the player's own
machine. Expiry blocks rollback attacks (replaying an older list where a since-
removed nickname was still exempt).

### 3.6 Per-file user-owned split, server-overridable

**Decision.** `USER_OWNED_FALLBACK` lists specific client-preference **files**;
the server index can extend it via `user_owned[]`. Gameplay/balance configs stay
server-managed.

**Rationale.** Satisfies the user's constraint that mod configs must remain
pushable. Per-file rather than per-directory because mods colocate client and
server files. The built-in list is a safety net for a stale/empty server index.

### 3.7 NSIS target — removal attempted then reverted

**Decision (reverted).** `nsis` was removed from `bundle.targets` as an AV
measure, then **restored**.

**Rationale for reverting.** `app`/`dmg` are macOS and `appimage` is Linux —
`nsis` was the **only** Windows target. Without it `tauri-action` aborts with
`Error: No artifacts were found` before any later step runs. The installer was
never shipped anyway: CI deletes `setup|msi` assets from the release and
publishes only the portable exe. Removal therefore bought nothing and broke the
Windows pipeline entirely. The constraint is now documented inline in
`release.yml`.

### 3.8 Desktop shortcut as `.url`, created once

**Decision.** Write a `.url` INI file to the desktop at startup, only when absent.

**Rationale.** A real `.lnk` needs the `IShellLink` COM interface — meaning
`unsafe` blocks in a crate that currently has **zero** — or a PowerShell call.
Spawning an interpreter to place a desktop file is precisely the pattern that
marks unwanted software, and it was deliberately removed from the updater. Once-
only because a player who deleted the shortcut deliberately should not get it
back every launch.

> **Caveat recorded:** auto-creating a desktop shortcut is itself a mild PUP
> heuristic signal, working against the rest of this session's AV effort. The
> user requested it explicitly.

### 3.9 Telemetry transport — port left unchanged

**Decision.** Keep `https://handler.milkycloud.online:8443/api/payload`. Improve
only the envelope, User-Agent, TLS floor and `https_only`.

**Rationale.** The port was initially changed to 443 and **reverted after the
user corrected that nothing listens there** — the change would have silently
killed all telemetry. The remaining AV signal (opaque body on a nonstandard high
port) is fixable only server-side with nginx on 443 proxying to the current
handler, then a client switch.

The envelope is self-describing (named fields, explicit algorithm identifiers) so
inspectors see structure; only the payload is opaque, JWE-style. Added fields are
backward-compatible — `encrypted_key`, `iv`, `data` remain at top level.

### 3.10 Version as a single source of truth

**Decision.** `package.json` is authoritative; Vite injects `__APP_VERSION__` and
`__BUILD_DATE__` at build time.

**Rationale.** The sidebar hardcoded `v4.4.0` and a build date, so the shipped
5.0.0 build reported itself as 4.4.0. `run.bat` duplicated the version in four
places including the exe filename. `release.yml` hardcoded it in `releaseBody`.

**Gotcha:** `define` values are read when the **Vite config loads**, i.e. once at
dev-server start. HMR will not pick up a version bump — the dev server must be
restarted.

### 3.11 Changelog served from the public repo at runtime

**Decision.** `changelog.json` lives in `melody-launcher-minecraft`; the modal
fetches it with a cache-busting `?t=`.

**Rationale.** Editable without shipping a build. The Telegram link is a field in
the same file for the same reason. Opened through `openExternalSafely`.

### 3.12 README rewritten for AV analysts

**Decision.** Replace marketing copy with documentation aimed at antivirus
laboratories: every flaggable behaviour, its purpose, and its constraints; plus
explicit "not collected" enumeration. English first, Russian second.

**Rationale.** Vendors require behavioural documentation for false-positive
re-evaluation. The "not collected" list matters more to an analyst than the
"collected" list. GitHub **release notes** stay player-facing — a separate
audience.

---

## 4. Code & Implementation Details

### 4.1 Scoped process termination — `src-tauri/src/main.rs`

```rust
pub fn kill_process_by_pid(root_pid: u32) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    if root_pid == 0 {
        return;
    }
    tracing::info!("[KILL_PROCESS] Завершение дерева процессов PID {}", root_pid);

    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );

    let root = Pid::from_u32(root_pid);
    let mut targets = vec![root];
    let mut scan_index = 0;
    while scan_index < targets.len() {
        let parent = targets[scan_index];
        for (pid, process) in system.processes() {
            if process.parent() == Some(parent) && !targets.contains(pid) {
                targets.push(*pid);
            }
        }
        scan_index += 1;
    }

    // Children before the root, otherwise they get orphaned.
    for pid in targets.iter().rev() {
        if let Some(process) = system.process(*pid) {
            if !process.kill() {
                tracing::warn!("[KILL_PROCESS] Не удалось завершить PID {}", pid);
            }
        }
    }
}
```

### 4.2 Rename-swap updater core — `src-tauri/src/main.rs`

```rust
let install_dir = current_exe
    .parent()
    .ok_or_else(|| "Не удалось определить папку лаунчера".to_string())?
    .to_path_buf();
let update_path = install_dir.join("NoteBuns.update.new");
let backup_path = install_dir.join("NoteBuns.update.old");

// ... download to update_path, verify SHA-256 sidecar ...

#[cfg(target_os = "macos")]
{
    let _ = std::fs::remove_file(&update_path);
    return Err(
        "Автообновление на macOS пока не поддерживается — скачайте новую версию вручную со страницы релизов"
            .to_string(),
    );
}

#[cfg(all(unix, not(target_os = "macos")))]
{
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&update_path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("Ошибка установки прав на обновление: {}", e))?;
}

let _ = std::fs::remove_file(&backup_path);

std::fs::rename(&current_exe, &backup_path)
    .map_err(|e| format!("Не удалось освободить файл лаунчера: {}", e))?;

if let Err(e) = std::fs::rename(&update_path, &current_exe) {
    let _ = std::fs::rename(&backup_path, &current_exe);   // rollback
    return Err(format!("Не удалось установить обновление: {}", e));
}

std::process::Command::new(&current_exe)
    .current_dir(&install_dir)
    .arg(format!("{}{}", UPDATED_FROM_ARG, std::process::id()))
    .spawn()
    .map_err(|e| format!("Не удалось запустить обновлённый лаунчер: {}", e))?;

app.exit(0);
Ok(())
```

### 4.3 Update handover — `src-tauri/src/main.rs`

```rust
const UPDATED_FROM_ARG: &str = "--updated-from=";
const UPDATE_HANDOVER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

fn await_predecessor_exit() {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let Some(pid) = std::env::args().find_map(|arg| {
        arg.strip_prefix(UPDATED_FROM_ARG)
            .and_then(|raw| raw.parse::<u32>().ok())
    }) else {
        return;
    };

    tracing::info!("[Update] Ожидание завершения предыдущего лаунчера (PID {})", pid);

    let target = Pid::from_u32(pid);
    let deadline = std::time::Instant::now() + UPDATE_HANDOVER_TIMEOUT;
    let mut system = System::new();

    while std::time::Instant::now() < deadline {
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[target]),
            true,
            ProcessRefreshKind::nothing(),
        );
        if system.process(target).is_none() {
            tracing::info!("[Update] Предыдущий лаунчер завершился, продолжаем запуск");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    tracing::warn!(
        "[Update] Предыдущий лаунчер (PID {}) не завершился за {} с — запускаемся всё равно",
        pid,
        UPDATE_HANDOVER_TIMEOUT.as_secs()
    );
}

fn cleanup_update_leftovers() {
    let Ok(current_exe) = std::env::current_exe() else { return; };
    let Some(install_dir) = current_exe.parent() else { return; };

    for name in ["NoteBuns.update.old", "NoteBuns.update.new"] {
        let path = install_dir.join(name);
        if path.exists() {
            match std::fs::remove_file(&path) {
                Ok(()) => tracing::info!("[Update] Удалён остаток обновления: {}", name),
                Err(e) => tracing::debug!("[Update] {} пока занят ({})", name, e),
            }
        }
    }
}
```

`await_predecessor_exit()` is called **immediately before**
`tauri::Builder::default()`. `cleanup_update_leftovers()` and
`ensure_desktop_shortcut()` are the first calls inside `.setup()`.

### 4.4 Version comparison — both check sites

```rust
fn parse_version(value: &str) -> (u32, u32, u32) {
    let mut parts = value
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

pub(crate) fn is_newer_version(candidate: &str, current: &str) -> bool {
    parse_version(candidate) > parse_version(current)
}
```

**Both call sites must use it.** Site 1 is `check_launcher_update` (UI button).
Site 2 is the launch pipeline, ~line 809, which runs on "Play":

```rust
if !remote_version.is_empty() && is_newer_version(&remote_version, &app_version) {
```

Fixing only site 1 left the downgrade live — this actually shipped and was
reported by the user.

### 4.5 Desktop shortcut — `src-tauri/src/main.rs`

```rust
#[cfg(target_os = "windows")]
fn ensure_desktop_shortcut() {
    let Some(desktop) = dirs::desktop_dir() else { return; };
    let shortcut = desktop.join("NoteBuns.url");
    if shortcut.exists() {
        return;
    }

    let Ok(exe) = std::env::current_exe() else { return; };
    let exe_path = exe.to_string_lossy().replace('\\', "/");

    let content = format!(
        "[InternetShortcut]\r\nURL=file:///{}\r\nIconFile={}\r\nIconIndex=0\r\n",
        exe_path,
        exe.to_string_lossy()
    );

    match std::fs::write(&shortcut, content) {
        Ok(()) => tracing::info!("[Shortcut] Ярлык создан: {:?}", shortcut),
        Err(e) => tracing::debug!("[Shortcut] Не удалось создать ярлык: {}", e),
    }
}

#[cfg(not(target_os = "windows"))]
fn ensure_desktop_shortcut() {}
```

### 4.6 Anti-cheat index with content verification — `src-tauri/src/minecraft/anticheat.rs`

```rust
#[derive(Debug, Clone)]
pub struct ExpectedFile {
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Default)]
pub struct AllowedIndex {
    pub by_path: std::collections::HashMap<String, ExpectedFile>,
    pub paths: HashSet<String>,
    pub names: HashSet<String>,
}

pub static ALLOWED_RAM_INDEX: RwLock<Option<AllowedIndex>> = RwLock::new(None);

pub fn update_allowed_ram_index(index: &IndexV3) {
    let mut allowed = AllowedIndex::default();

    for (rel_path, meta) in &index.files {
        let norm = normalize_ram_path(rel_path);
        allowed.by_path.insert(
            norm,
            ExpectedFile { sha256: meta.sha256.to_lowercase(), size: meta.size },
        );
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.names.insert(file_name.to_lowercase());
        }
    }

    for rel_path in &index.managed_files {
        allowed.paths.insert(normalize_ram_path(rel_path));
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.names.insert(file_name.to_lowercase());
        }
    }

    let with_hash = allowed.by_path.len();
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        *lock = Some(allowed);
    }
    tracing::info!(
        "[AntiCheat] In-Memory RAM Index обновлён: {} файлов со сверкой содержимого",
        with_hash
    );
}

#[derive(Debug, PartialEq, Eq)]
pub enum ContentVerdict { Match, Unknown, Mismatch }

pub async fn verify_known_content(rel_path: &str, full_path: &Path) -> ContentVerdict {
    let Some(expected) = expected_file(rel_path) else {
        return ContentVerdict::Unknown;
    };
    if expected.sha256.len() != 64 {
        return ContentVerdict::Unknown;
    }

    match std::fs::metadata(full_path) {
        Ok(meta) if meta.len() != expected.size => return ContentVerdict::Mismatch,
        Ok(_) => {}
        Err(_) => return ContentVerdict::Unknown,
    }

    match crate::utils::hash::compute_sha256(full_path).await {
        Ok(digest) if digest.to_lowercase() == expected.sha256 => ContentVerdict::Match,
        Ok(_) => ContentVerdict::Mismatch,
        Err(_) => ContentVerdict::Unknown,
    }
}
```

Guard loop excerpt — mtime-gated verification:

```rust
let mut verified_mtimes: std::collections::HashMap<String, std::time::SystemTime> =
    std::collections::HashMap::new();

// ... inside the per-file loop ...
let allowed = is_allowed_with_whitelist(&rel_path, file_name, &path).await;

let mut tampered = false;
if allowed {
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
    let key = normalize_ram_path(&rel_path);
    if verified_mtimes.get(&key) != mtime.as_ref() {
        match verify_known_content(&rel_path, &path).await {
            ContentVerdict::Mismatch => tampered = true,
            ContentVerdict::Match | ContentVerdict::Unknown => {
                if let Some(m) = mtime { verified_mtimes.insert(key, m); }
            }
        }
    }
}

if !allowed || tampered { /* delete + trigger_anticheat_ban */ }
```

### 4.7 Runtime-check exclusion — name-based bypass closed

```rust
pub(crate) fn is_excluded_from_runtime_check(rel_path: &str) -> bool {
    let norm = normalize_ram_path(rel_path);
    norm.starts_with("config/")
        || norm.starts_with("options")
        || norm.starts_with("logs/")
        || norm.starts_with("saves/")
        || norm.starts_with("screenshots/")
        || norm.starts_with("crash-reports/")
        || norm.starts_with("shaderpacks/")
        // WAS: norm.contains("alltheleaks") — substring match ANYWHERE,
        // so alltheleaks_bypass.jar dropped out of all checks.
        || norm
            .rsplit('/')
            .next()
            .is_some_and(|name| name == "alltheleaks.jar" || name == "alltheleaks")
        || norm.ends_with(".tmp")
        || norm.starts_with(".")
}
```

### 4.8 Atomic config persistence — `src-tauri/src/launcher/config.rs`

```rust
pub(crate) fn write_json_atomic<T: Serialize>(
    path: &std::path::Path,
    value: &T,
) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| e.to_string())?;

    #[cfg(target_os = "windows")]
    let _ = fs::remove_file(path);

    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        e.to_string()
    })
}

pub(crate) fn read_json_or_default<T: serde::de::DeserializeOwned + Default>(
    path: &std::path::Path,
) -> T {
    if !path.exists() { return T::default(); }

    let Ok(data) = fs::read_to_string(path) else {
        tracing::warn!("[Config] Не удалось прочитать {:?}, берутся значения по умолчанию", path);
        return T::default();
    };

    match serde_json::from_str::<T>(&data) {
        Ok(value) => value,
        Err(e) => {
            let backup = path.with_extension("json.corrupt");
            let _ = fs::rename(path, &backup);
            tracing::warn!(
                "[Config] {:?} повреждён ({}). Копия сохранена в {:?}, применены значения по умолчанию",
                path, e, backup
            );
            T::default()
        }
    }
}
```

Used in `get_config`, `save_config`, and the remote-settings cache write.

### 4.9 User-owned client preference files — `src-tauri/src/minecraft/sync.rs`

```rust
pub const USER_OWNED_FALLBACK: &[&str] = &[
    // Vanilla: keybinds, graphics, sound, server list
    "options.txt",
    "optionsof.txt",
    "servers.dat",
    // Voice chat (Simple Voice Chat): microphone, volume, transmission mode
    "config/voicechat/voicechat-client.properties",
    // Emoji
    "config/emojiful-client.toml",
    // Shader selection and its settings
    "config/iris.properties",
    "config/oculus.properties",
    // Renderer settings
    "config/sodium-options.json",
    "config/embeddium-options.json",
    "config/rubidium-options.json",
    // Interface layout and preferences
    "config/jei/jei-client.ini",
];
```

Gameplay/balance configs must **not** be added — they are server-managed by
design. `is_user_owned(rel, &index.user_owned)` checks this list plus the
server-supplied array (exact match, or directory prefix when the entry ends
with `/`).

### 4.10 Native address resolution — `src-tauri/src/utils/crash_log_handler.rs`

```rust
fn resolve_client_ip() -> Option<String> {
    // The destination only selects a route; no connection is established
    // and no traffic flows.
    for probe in ["1.1.1.1:80", "8.8.8.8:80"] {
        if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(probe).is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    let ip = addr.ip();
                    if !ip.is_unspecified() && !ip.is_loopback() {
                        return Some(ip.to_string());
                    }
                }
            }
        }
    }
    None
}
```

Replaced three third-party lookups (`api.ipify.org`, `icanhazip.com`,
`ifconfig.me`). **This yields the interface address, not the public IP** —
obtaining a public address natively behind NAT is impossible. The server already
sees the source IP on every request and should record it there.

### 4.11 Telemetry envelope

```rust
let body = serde_json::json!({
    "schema": "notebuns.telemetry.v1",
    "client": {
        "product": "NoteBuns Launcher",
        "version": LAUNCHER_VERSION,
    },
    "protection": {
        "key_algorithm": "RSA-OAEP-SHA256",
        "content_algorithm": "AES-256-GCM",
    },
    "encrypted_key": encrypted_key,
    "iv": iv,
    "data": data,
});

let client = reqwest::Client::builder()
    .timeout(std::time::Duration::from_secs(5))
    .min_tls_version(reqwest::tls::Version::TLS_1_2)
    .user_agent(TELEMETRY_USER_AGENT)
    .https_only(true)
    .build()
```

```rust
const TELEMETRY_ENDPOINT: &str = "https://handler.milkycloud.online:8443/api/payload";
const TELEMETRY_USER_AGENT: &str =
    concat!("NoteBuns-Launcher/", env!("CARGO_PKG_VERSION"), " (+https://inflexus.world)");
```

### 4.12 Release profile — `src-tauri/Cargo.toml`

```toml
[profile.release]
lto = "fat"
opt-level = 3
codegen-units = 1
panic = "abort"
strip = "debuginfo"     # NOT `true` — see 2.1 for the MSVC caveat
```

`#![windows_subsystem = "windows"]` is a **crate attribute** at `main.rs:15`, not
a profile key. A `windows_subsystem` entry in `[profile.release]` was removed as
a no-op.

### 4.13 Bundle metadata — `src-tauri/tauri.conf.json`

```json
"bundle": {
  "active": true,
  "targets": ["nsis", "app", "dmg", "appimage"],
  "publisher": "MilkyDev",
  "copyright": "Copyright (c) 2026 MilkyDev",
  "category": "Game",
  "shortDescription": "NoteBuns Minecraft Launcher",
  "longDescription": "Official launcher for the NoteBuns Minecraft server: modpack synchronisation, Java runtime management and client integrity checks.",
  "homepage": "https://inflexus.world",
  ...
}
```

`nsis` is **mandatory** — it is the only Windows bundle target.

### 4.14 Build-time version injection — `vite.config.ts`

```ts
import { readFileSync } from "node:fs";

// Read via fs rather than a JSON import: an import would require
// resolveJsonModule in tsconfig.node.json plus import-attribute support in both
// the bundler and Node — extra CI failure points for no benefit.
const pkg = JSON.parse(
  readFileSync(new URL("./package.json", import.meta.url), "utf-8"),
) as { version: string };

export default defineConfig({
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
    __BUILD_DATE__: JSON.stringify(
      new Date().toLocaleDateString("ru-RU", {
        day: "2-digit", month: "2-digit", year: "numeric",
      }),
    ),
  },
  // ...
});
```

`src/vite-env.d.ts`:

```ts
/// <reference types="vite/client" />
declare const __APP_VERSION__: string;
declare const __BUILD_DATE__: string;
```

### 4.15 Changelog schema — `changelog.json` (both repos)

```json
{
  "schema": "notebuns.changelog.v1",
  "maintainer": "MilkyDev",
  "telegram": "https://t.me/milkydev",
  "versions": [
    {
      "version": "5.0.2",
      "date": "2026-07-27",
      "author": "MilkyDev",
      "title": "Список изменений прямо в лаунчере",
      "highlight": false,
      "changes": ["...", "..."]
    }
  ]
}
```

`highlight: true` is set on **5.0.0 only**. Consumed from
`https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/changelog.json`
with `?t=<epoch>` cache busting.

### 4.16 Safe external links — `src/utils/safeOpen.ts`

```ts
const ALLOWED_PROTOCOLS = ["http:", "https:", "mailto:"];

export function isSafeExternalUrl(url: string): boolean {
  if (!url || typeof url !== "string") return false;
  const trimmed = url.trim();
  if (!trimmed || trimmed === "#") return false;
  try {
    const parsed = new URL(trimmed);   // no base: relative URLs rejected
    return ALLOWED_PROTOCOLS.includes(parsed.protocol.toLowerCase());
  } catch {
    return false;
  }
}

export async function openExternalSafely(url: string): Promise<void> {
  if (!isSafeExternalUrl(url)) {
    console.warn("[safeOpen] Заблокирована небезопасная ссылка:", url);
    return;
  }
  try {
    await openUrl(url);
  } catch (err) {
    console.warn("[safeOpen] Tauri opener недоступен, откат на window.open:", err);
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
```

### 4.17 Splash animation — texture guard, no shadow, loop stops

Applied **identically in two files**: `src/components/splash/PlaySplashOverlay.tsx`
and `index.html`.

```js
const img = textures[p.type];

// No fallback fill — untextured blocks are skipped entirely.
if (!img || !img.complete || img.naturalWidth === 0) {
  return;               // `continue;` in the overlay's per-particle loop
}

ctx.save();
ctx.translate(p.x, p.y);
ctx.rotate(p.rotation);
ctx.globalAlpha = p.alpha;

ctx.imageSmoothingEnabled = false;
ctx.drawImage(img, -hs, -hs, s, s);       // no shadowColor / shadowBlur

ctx.strokeStyle = 'rgba(0, 0, 0, 0.4)';
ctx.lineWidth = 1.5;
ctx.strokeRect(-hs, -hs, s, s);
ctx.restore();
```

Overlay loop lifecycle:

```ts
let running = false;

const render = () => {
  if (particles.length === 0) {
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    running = false;
    return;                       // stop scheduling
  }
  /* ... draw ... */
  animId = requestAnimationFrame(render);
};

// inside triggerExplosion(), after pushing particles:
if (!running) {
  running = true;
  animId = requestAnimationFrame(render);
}
```

`render()` is **no longer called at mount** — only from `triggerExplosion`.

### 4.18 SSH helper (scratchpad only, never committed)

Server recon was set up but **not completed** — the session pivoted before any
server work. `paramiko` 5.0.0 is available; `sshpass` is not. The helper reads
credentials from `creds/creds.txt` so passwords never enter argv:

```python
CREDS = pathlib.Path("creds") / "creds.txt"
ALIASES = {
    "connector": "94.26.249.202",   # download.inflexus.world
    "notebuns":  "212.41.30.76",    # /root/mineroot/NoteBuns
}

def load_creds():
    text = CREDS.read_text(encoding="utf-8", errors="replace")
    hosts = re.findall(r'"host"\s*:\s*"([^"]+)"', text)
    users = re.findall(r'"user"\s*:\s*"([^"]+)"', text)
    passwords = re.findall(r'"password"\s*:\s*"([^"]+)"', text)
    return {h: (u, p) for h, u, p in zip(hosts, users, passwords)}
```

Full script lives in the session scratchpad, not the repo.

---

## 5. Current Project State

### 5.1 Commits this session (oldest → newest)

```
a9ecdcf  release(v5.0.0): antivirus false-positive remediation, signed anti-cheat whitelist, settings persistence
50db2c1  fix(tests): stop pinning the telemetry version assertion to a literal
b4e38ab  Update README.md                              (user)
5174e03  fix(version): derive the displayed version from package.json at build time
f0b10ce  docs: add migration guide for v5.0.0
3ee5e4e  fix(update,anticheat): repair macOS self-update, auto-restart handover, and a name-based anti-cheat bypass
6866c75  release(v5.0.1): content-swap detection, downgrade guard, sky theme, binary metadata
f70f9e0  release(v5.0.2): in-app changelog, native address lookup, portable-only bundle
5883794  fix(update,changelog): close the second downgrade path, restore Windows bundling, move changelog to the public repo
b2af323  docs(changelog): expand the 5.0.0 entry and drop the modal footer
c356381  docs(readme): rewrite for security-vendor review
cbbce61  Update README.md                              (user — real publisher details)
1bb8004  feat(ui,shortcut): remove texture fallback squares, stop the idle render loop, add a desktop shortcut
cec8396  feat(changelog): add an author Telegram link driven by the changelog file
1ae587c  fix(splash): remove the texture fallback squares from the startup screen
```

Public repo commits: `82a3a35` (changelog created), `6501084` (expanded),
`3bd9ae3` (telegram), `364cf52` (README).

### 5.2 Implemented and verified

| Area | State |
|---|---|
| Repo size | 26.7 GB reclaimed; `logs-agent/`, `git_history_audit.log`, `tests/diagnostics.log` preserved per user request |
| Process scoping | Native termination, own tree only; name-only 5 s scan on a reused `System` |
| Self-updater | Rename-swap, SHA-256 verified, rollback, `.old` sweep, PID handover |
| Downgrade guard | **Both** check sites use `is_newer_version` |
| macOS update | Explicit "update manually" error instead of destroying the bundle |
| Config persistence | Atomic writes; `.corrupt` preservation; 11-entry client-preference fallback |
| Anti-cheat | Content-swap detection (size + mtime-gated hash); name-bypass closed |
| Whitelist | Ed25519, fail-closed, expiry-protected |
| Theme | emerald → sky everywhere except the Twitch LIVE dot (semantic, deliberate) |
| Versioning | Single source of truth, build-time injection |
| Changelog | In-app modal, served from public repo, editable without rebuild |
| README | Analyst-oriented, EN + RU, published to both repos |
| Release notes | Player-facing with emoji |
| Desktop shortcut | `.url`, created once |
| Splash animation | No fallback squares, no shadow blur, idle loop stops — **both copies** |
| Binary metadata | publisher / copyright / category / descriptions / homepage |

### 5.3 Test coverage added this session

38 tests passing. New ones:

- `user_owned_fallback_covers_client_mod_preferences` — voice chat, emoji, iris,
  sodium survive; gameplay configs and `voicechat-server.properties` do not
- `config_write_is_atomic_and_survives_corruption` — tmp cleanup, roundtrip,
  `.corrupt` preservation
- `runtime_check_exclusions_cannot_be_bypassed_by_name` — `alltheleaks_bypass.jar`
  is checked, `alltheleaks.jar` is excluded
- `anticheat_detects_content_swap_of_allowed_file` — differing size, identical
  size, unknown path
- `update_is_offered_only_for_strictly_newer_versions` — includes `5.0.10 > 5.0.9`
- `neither_update_path_downgrades_a_newer_build` — pins the reported 5.0.2→5.0.1
  scenario

**CI does not run tests.** `release.yml` has no `cargo test` step, so a broken
suite never blocks a release. Run locally.

### 5.4 Build status at session end

Run `30239918472` (tag `v5.0.2`, commit `1ae587c`) **in progress**. The prior run
`30238635344` completed **successfully**, confirming the `nsis` restore fixed the
Windows pipeline.

`v5.0.2` was deleted and recreated **four times** during the session as fixes
landed. `git push origin :refs/tags/v5.0.2` + `gh release delete v5.0.2 --yes
--cleanup-tag`, then re-tag. **Cancel superseded runs** — two runs on one tag
race for the release.

### 5.5 Known-accepted risks

| Item | Decision |
|---|---|
| `open_folder` accepts absolute/UNC paths from frontend | Not fixed; needs `canonicalize` + `starts_with` containment |
| Anti-cheat process blacklist is substring-matched over 16 names | Inherent design limit; renaming an executable defeats it |
| `is_allowed_in_ram` matches bare filenames across directories | Low exploitability; noted, not fixed |
| Crash window between the two updater renames | Two syscalls; rollback covers errors, not `kill -9` |
| Desktop shortcut auto-creation | Mild PUP signal; user requested explicitly |
| Telemetry on `:8443` | Client cannot fix; needs server nginx |

---

## 6. Actionable Next Steps

### Priority 1 — Code signing (blocks everything else)

Nothing else moves the detection rate meaningfully while the binary is unsigned.

1. Choose a path. **Azure Trusted Signing** (~$9/mo, works in GitHub Actions,
   Microsoft holds the key) is the practical recommendation. Alternatives: OV
   cert (reputation accrues slowly) or EV (~$300–600/yr, immediate SmartScreen
   reputation, hardware token).
2. Add `WINDOWS_CERTIFICATE` and `WINDOWS_CERTIFICATE_PASSWORD` repository
   secrets — the workflow scaffold at `release.yml:55-85` already imports a PFX
   and injects `certificateThumbprint` into `tauri.conf.json`.
3. Verify a signed artefact: `signtool verify /pa /v NoteBuns.exe`.
4. **Do not** use `signing/NoteBuns-codesign-public.cer` — it has no private key,
   and a self-signed certificate gives ≈0% benefit (see 2.3).

### Priority 2 — Server-side work (never started)

Server recon was set up but the session pivoted before any server access. The
user granted **full read+write** with the constraint: *do not stop services, kick
players, or break update/launch logic.* Backup before every write.

1. **nginx on 443** for `handler.milkycloud.online`, routing
   `/api/v1/telemetry` to the existing `:8443` handler. Then switch
   `TELEMETRY_ENDPOINT`. Removes the last network heuristic.
2. **Record the public IP server-side** from the connection source — the client
   now sends only the interface address.
3. **Publish `anticheat_whitelist.json`** signed with the Ed25519 key at
   `/etc/notebuns/keys` (chmod 600, root only). The launcher expects
   `https://download.inflexus.world/cloud/anticheat_whitelist.json` in the shape
   `{"v":1,"alg":"ed25519","sig":"<b64 over RAW payload>","payload":"<b64 json>"}`.
   Until it exists, `load_whitelist()` fails closed and anti-cheat stays fully
   strict — correct but means no exemptions work.
4. **Populate `user_owned[]`** in `index_v3.json` so preference protection is not
   relying solely on the built-in fallback.

### Priority 3 — Remaining audit items

1. `open_folder` path containment (`canonicalize` + `starts_with`).
2. Add a `cargo test` step to `release.yml` — the suite currently gates nothing.
3. Decide on `Map.tsx` (BlueMap viewer, fully built, never mounted, placeholder
   URL `https://map.null/`) — wire it up or delete it.
4. Remove unused deps `motion` and `@gsap/react` (zero imports).
5. `App.tsx` header comment still describes an update modal that does not exist;
   `@tauri-apps/plugin-updater` is a dependency with no UI.
6. `tail_of_file` reads whole files into memory before tailing — cap it.

### Priority 4 — Housekeeping

1. Update `logs-agent/HANDOFF_INDEX.md` — it still points at `HANDOFF_V3.0.1.md`
   as primary, three minor versions stale.
2. `logs-agent/CURRENT_TASK.md` asks why Telegram notifications are inconsistent.
   **This is answered:** the old code disabled telemetry permanently after 2
   failed POSTs, so blocking the domain for ~15 s at startup suppressed security
   alerts for the whole session. Already replaced with exponential backoff that
   security events bypass. Close the task.
3. Move `logs-agent/keys/` private keys out of a plaintext repo-adjacent folder
   into an OS keychain or encrypted container.

### Open questions for the user

1. Which signing route — Azure Trusted Signing, OV, or EV?
2. Should the Twitch LIVE indicator stay green (semantic status) or go sky?
3. Is `Map.tsx` wanted, or should it be deleted?
4. Proceed with server-side nginx work, and when (it touches live infrastructure
   serving players)?

---

## 7. Environment & Operational Notes

- **Platform:** Windows 11 Pro. Both PowerShell and Git Bash available.
- **Git Bash `nm`/`strings` cannot read PE/COFF** — use PowerShell byte scanning.
- **`sshpass` unavailable**; `paramiko` 5.0.0 is installed.
- **`gh api ... -f content=...` fails with "Argument list too long"** for large
  files. Use `--input <file>` with a pre-built JSON payload instead.
- **Vite `define` is evaluated once at config load** — restart the dev server
  after a version bump; HMR will not pick it up.
- **`dev-test.bat`** runs the full gate (tsc → cargo test → build) then
  `npx tauri dev`. A failing Rust test **blocks launch**.
- **`.gitignore` trap:** the `changelog*` rule from the newsmaker purge silently
  covered `changelog.json` and `src/components/changelog/`. Negation rules were
  added. Always confirm with `git check-ignore -v <path>` when a new file does
  not appear in `git status`.
- **Cargo.lock trap:** a blanket `sed 's/^version = "5.0.1"/.../'` corrupted the
  `dirs` crate entry. Restore with `git checkout -- src-tauri/Cargo.lock` and let
  `cargo check` update the package version itself. Two `dirs` versions (5.0.1 and
  6.0.0) legitimately coexist in the tree.
- **Never** commit or echo `creds/creds.txt`. Both it and
  `windows-runs/server.local.json` are gitignored — verify before staging.
