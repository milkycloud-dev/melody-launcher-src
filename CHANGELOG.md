# Changelog

All notable changes to **NoteBuns Launcher** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [7.0.0] - 2026-09-27

### Added
- Ed25519 cryptographic signature verification for launcher self-updates, modpack manifests, and remote `live.json` configuration, with cached verified fallback for offline integrity checks.
- Per-installation Ed25519 client keys for signed login requests.
- Remote configuration via `live.json` controlling labels, launch button styling, navigation pages, announcements, streamers, and polling intervals without requiring a client rebuild.
- Player leaderboard widget in the sidebar (daily top 3, all-time top 5, mob hunters top 3, refreshed every 5 minutes).
- `resourcepacks-quarantine/` handling for unrecognized resource packs instead of permanent deletion, with automatic restoration once whitelisted.
- Low-spec graphics toggle to disable UI animations and blur effects.

### Changed
- Reworked "Verify integrity" to compare every local file against the live server manifest, repair corrupted files, and display a verification summary.
- Hardened directory reset to fetch the server manifest before deleting old files and warn before touching singleplayer worlds or screenshots.
- Updated mirror downloads to auto-sync after each release and removed unused animation libraries to shrink bundle size.
- Linux AppImage packaging fixes and native x86_64 macOS builds in CI.

## [6.0.4] - 2026-08-14

### Fixed
- Prevented duplicate disabled server entries from reappearing in `servers.dat` after disconnect reconnects.
- Consolidated news images and changelog delivery onto the primary modpack distribution server.

## [6.0.3] - 2026-08-13

### Changed
- Hardened client integrity checks with a 30-second startup grace period, multi-check confirmation, exact process name matching, and deferred cleanup of locked files.
- Unified remote launcher settings into a single `live.json` file.
- Automatic Java IPv4/IPv6 network stack selection and clearer human-readable error hints for firewall, antivirus, and GitHub connectivity issues.
- Enforced server status checks before launch and added single-fire post-update confirmation banners.

## [6.0.2] - 2026-08-11

### Fixed
- Prevented launching when the server or login gate is unreachable and separated maintenance notices from connectivity errors.
- Removed duplicate system tray icon and improved full-text news modal rendering.
- Automatic migration of Xaero map data and JEI bookmarks when switching server addresses.

## [6.0.1] - 2026-08-03

### Added
- Default installation of `notebuns_shaders` for new players.

### Fixed
- Resolved file-index hangs on slow mirrors and prevented false positives on the built-in login module.
- Ensured rules dialog is shown once per device rather than after every update.

## [6.0.0] - 2026-08-03

### Changed
- Redesigned launcher interface and seamless server migration workflow.

## [5.0.0 - 5.1.2] - 2026-07-26 to 2026-07-30

### Changed
- Major launcher architecture migration (v5.0), improved multi-platform packaging, and incremental stability fixes.

## [4.0.1 - 4.4.0] - 2026-07-23 to 2026-07-25

### Changed
- Tauri 2 migration (v4.0), automated GitHub Actions cross-platform builds, and portable Windows distribution.

## [3.0.1] - 2026-07-18

### Changed
- Initial v3 release line with automated modpack synchronization and private Java runtime provisioning.

## [1.2.0] - 2026-06-22

### Added
- BLAKE3 file hash validation alongside SHA-1 and SHA-256.
- Automatic launcher reopen after exiting Minecraft.
- Split user configuration (`config.json`) from server-managed remote settings.
- Username validation (minimum 3 characters).
