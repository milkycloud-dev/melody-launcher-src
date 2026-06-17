# История изменений (Changelog)

Этот документ содержит историю версий лаунчера NoteBuns, отражающую технические изменения и нововведения.

## Версия 1.1.0
- Динамическая конфигурация settings.json: Реализована загрузка конфигурационного файла из удаленных источников, указанных в manifest.json (index_urls или files_base_url), что исключает необходимость жесткого кодирования параметров в исходном коде.
- Извлечение нативных библиотек: Переработан механизм распаковки нативных библиотек для ОС Windows. Осуществляется рекурсивный поиск и извлечение директорий natives-windows из JAR-архивов, предотвращающий ошибки UnsatisfiedLinkError и критические сбои графических драйверов.
- Оптимизация процесса синхронизации: Модифицирован алгоритм проверки целостности архивов. Проверка размера директорий изменена на условие actual < expected, что устраняет проблему циклических повторных загрузок крупных архивов при добавлении в них файлов сторонними процессами.
- Оптимизация пользовательского интерфейса: Индикация прогресса загрузки переработана. Удалены избыточные текстовые метки объема данных, добавлена CSS-анимация индикатора загрузки. Текстовые статусы сокращены для повышения информативности.

## Версия 1.0.9
- Система обновлений: Внедрена динамическая проверка актуальной версии через GitHub API для предотвращения скачивания устаревших сборок с резервных серверов.
- Интеграция системного браузера: Использован модуль @tauri-apps/plugin-opener для корректного открытия внешних ссылок.

## Версия 1.0.8
- Валидация профиля пользователя: Внедрена строгая валидация никнейма (длина от 3 до 16 символов, допустимы только символы a-z, 0-9 и нижнее подчеркивание). Запуск приложения блокируется при несоответствии стандартам.

## Версия 1.0.7
- Интеграция с Twitch API: Реализован механизм фонового опроса статуса трансляций для заданных каналов. Добавлены визуальные индикаторы состояния эфира в интерфейс приложения.

## Версия 1.0.6
- Валидация файлов: Добавлена проверка контрольных сумм SHA-256 для загружаемых архивов на основе данных из manifest.json.
- Асинхронный процесс запуска: Реализован независимый запуск дочернего процесса Minecraft, позволяющий завершить процесс лаунчера для высвобождения системных ресурсов.

## Версия 1.0.5
- Система резервных источников (Fallback API): Внедрена поддержка резервных серверов для скачивания Java Runtime Environment и основных библиотек в случае недоступности основного ресурса.

## Версия 1.0.4
- Телеметрия и логирование: Интегрирована подсистема tracing для создания подробных логов выполнения процесса загрузки и запуска игры в файл launcher.log.

## Версия 1.0.3
- Механизм передачи статуса: Внедрена структура Arc<DownloadProgress> для потокобезопасной передачи статистики загрузки в пользовательский интерфейс.

## Версия 1.0.2
- Динамическая конфигурация интерфейса: Добавлена поддержка файла settings.json для настройки ссылок и визуальных элементов приложения.
- Интеграция 3D-аватаров: Реализован рендеринг аватаров пользователей с использованием внешних веб-сервисов.

## Версия 1.0.1
- Пользовательский интерфейс: Внедрен дизайн на основе технологий React, TypeScript и Tailwind CSS с применением эффекта Glassmorphism.

## Версия 1.0.0
- Первоначальный релиз: Базовый движок загрузки файлов и запуска игры на базе Tauri.
- Генерация параметров: Реализован парсинг аргументов JVM и формирование classpath для целевой версии Minecraft.

---

# Changelog

This document contains the version history of the NoteBuns launcher, reflecting technical changes and innovations.

## Version 1.1.0
- Dynamic settings.json configuration: Implemented configuration file loading from remote sources specified in manifest.json (index_urls or files_base_url), eliminating the need for hardcoded parameters in the source code.
- Native library extraction: Redesigned the native library extraction mechanism for Windows OS. Recursive search and extraction of natives-windows directories from JAR archives is performed, preventing UnsatisfiedLinkError exceptions and critical graphics driver crashes.
- Synchronization process optimization: Modified the archive integrity check algorithm. Directory size validation is changed to the actual < expected condition, resolving the issue of cyclic redownloads of large archives when third-party processes append files to them.
- User interface optimization: Download progress indication has been redesigned. Redundant text labels for data volume were removed, and a CSS animation for the progress indicator was added. Text statuses were shortened to improve clarity.

## Version 1.0.9
- Update system: Introduced dynamic verification of the current version via the GitHub API to prevent downloading outdated builds from backup servers.
- System browser integration: Utilized the @tauri-apps/plugin-opener module for correct opening of external links.

## Version 1.0.8
- User profile validation: Implemented strict nickname validation (length from 3 to 16 characters, only a-z, 0-9, and underscores are allowed). Application launch is blocked if standards are not met.

## Version 1.0.7
- Twitch API integration: Implemented a background polling mechanism for the broadcast status of specified channels. Visual indicators of the broadcast state were added to the application interface.

## Version 1.0.6
- File validation: Added SHA-256 checksum verification for downloaded archives based on data from manifest.json.
- Asynchronous launch process: Implemented an independent launch of the Minecraft child process, allowing the launcher process to terminate to free up system resources.

## Version 1.0.5
- Backup source system (Fallback API): Introduced support for fallback servers for downloading the Java Runtime Environment and core libraries in case the primary resource is unavailable.

## Version 1.0.4
- Telemetry and logging: Integrated the tracing subsystem to create detailed logs of the download and game launch process into the launcher.log file.

## Version 1.0.3
- Status transmission mechanism: Introduced the Arc<DownloadProgress> structure for thread-safe transmission of download statistics to the user interface.

## Version 1.0.2
- Dynamic interface configuration: Added support for the settings.json file to configure links and visual elements of the application.
- 3D avatar integration: Implemented user avatar rendering using external web services.

## Version 1.0.1
- User interface: Introduced a design based on React, TypeScript, and Tailwind CSS technologies applying the Glassmorphism effect.

## Version 1.0.0
- Initial release: Basic file download and game launch engine based on Tauri.
- Parameter generation: Implemented parsing of JVM arguments and classpath formation for the target Minecraft version.
