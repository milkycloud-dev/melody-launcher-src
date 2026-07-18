// Точка входа для сборочного скрипта Tauri.
// V3: криптоключи манифеста больше не вшиваются — лаунчер работает с открытым
// авто-генерируемым index_v3.json, целостность файлов защищена SHA-256.
// Tauri build script entry point.
// V3: manifest crypto keys are no longer embedded — the launcher consumes the
// plain auto-generated index_v3.json; file integrity is protected by SHA-256.

fn main() {
    tauri_build::build()
}
