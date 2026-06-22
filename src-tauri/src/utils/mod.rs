// Модуль утилит (utils)
// Содержит вспомогательные функции для скачивания манифестов и проверки хэшей файлов.
pub mod fetchmanifest;
pub mod hash;
pub use fetchmanifest::{fetch_index, fetch_manifest, JavaManifest, Manifest};
