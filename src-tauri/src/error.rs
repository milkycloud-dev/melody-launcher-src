// =============================================================================
// Модуль глобальной обработки ошибок / Global Error Handling Module
// =============================================================================
//
// Этот модуль содержит глобальную потокобезопасную переменную для хранения
// последней критической ошибки лаунчера. Она используется для передачи
// текста ошибки из фоновых потоков (например, при загрузке) во фронтенд (React).
// 
// This module contains a global thread-safe variable to store the latest
// critical launcher error. It is used to pass error text from background
// threads (e.g., during download) to the frontend (React).
// =============================================================================

use std::sync::RwLock;

/// Глобальная переменная для хранения последней ошибки.
/// RwLock позволяет безопасно читать и писать из разных потоков асинхронной среды Tokio.
/// 
/// Global variable to store the last error.
/// RwLock allows safe read/write access from different Tokio async threads.
pub static GLOBAL_ERROR: RwLock<Option<String>> = RwLock::new(None);

/// Функция для установки глобальной ошибки.
/// Она выводит ошибку в консоль и сохраняет её в `GLOBAL_ERROR`,
/// откуда её потом может прочитать Tauri-команда `get_last_error`.
/// 
/// Function to set the global error.
/// It prints the error to the console and stores it in `GLOBAL_ERROR`,
/// from where the Tauri command `get_last_error` can read it later.
pub fn set_global_error(msg: String) {
    // Выводим сообщение в стандартный поток ошибок (для лог-файла)
    // Print the message to the standard error stream (for the log file)
    eprintln!("[ERROR] {}", msg);
    
    // Пытаемся получить эксклюзивный доступ к переменной и записать ошибку
    // Attempt to acquire exclusive write access to the variable and store the error
    if let Ok(mut guard) = GLOBAL_ERROR.write() {
        *guard = Some(msg);
    }
}
