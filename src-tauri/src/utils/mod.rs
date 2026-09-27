// Модуль утилит (utils)
// Содержит вспомогательные функции: HTTP-клиенты, проверка хэшей файлов.
// V3: криптомодуль манифеста удалён: лаунчер работает с открытым index_v3.json,
// который сервер генерирует автоматически (см. minecraft::sync).
// Utilities module (utils)
// Helper functions: HTTP clients, file hash verification.
// V3: the manifest crypto module is gone: the launcher consumes the plain,
// auto-generated index_v3.json (see minecraft::sync).
pub mod fetchmanifest;
pub mod hash;
pub mod install_key;
pub mod crash_log_handler;
pub mod mirrors;
pub mod signing;
pub mod tray;
