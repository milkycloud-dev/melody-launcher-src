# Changelog

## [1.2.0] - 2026-06-22

### Добавлено (Added)
- **BLAKE3 Hash Validation**: Реализована поддержка быстрого хеширования BLAKE3 для файлов клиента, наряду с SHA-1 и SHA-256. (BLAKE3 hash validation support).
- **Auto-reopen Launcher**: Лаунчер автоматически переоткрывается после закрытия игры (Launcher automatically reopens after game is closed).
- **Fallback Server Configuration**: Разделена конфигурация: `config.json` (пользовательские настройки) и `remote_settings.json` (серверные настройки ссылок и UI), загружаемые с GitHub/резервного сервера. (Split config to protect server settings from user edits).
- **Username Validation**: Валидация никнеймов на стороне лаунчера (минимум 3 символа) с предотвращением ошибки "MissingName". (Username validation >= 3 chars).

### Изменено (Changed)
- **Settings Rewrite**: Пользователи больше не могут менять серверные настройки из лаунчера.
- **Server Restructuring**: Файлы скачивания реструктуризированы на сервере (`/client` и `/java`). Обновлен `manifest.json`.

### Исправлено (Fixed)
- Исправлено несохранение пользовательских настроек (RAM, разрешение окна).
- Устранена уязвимость локального редактирования серверных настроек (например, ссылок на магазин или Twitch).
- Исправлен запуск с пустым ником.
