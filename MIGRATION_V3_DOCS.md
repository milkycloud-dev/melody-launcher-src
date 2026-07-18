# MIGRATION V3 DOCS — NoteBuns Launcher 3.0.0 (milkycloud)

Внутренняя документация: новая логика, архитектура папок и аварийный откат.
Дата миграции: 2026-07-18. Сервер: `94.26.249.202` (`download.inflexus.world`).

---

## 1. Что изменилось (v2.1 → v3.0)

| Область | v2.1 (старое) | v3.0 (новое) |
|---|---|---|
| Манифест | Статичный `/cloud/manifest.json`, зашифрован AES-256-GCM + подпись Ed25519, пересобирался вручную админ-панелью | **Манифеста нет.** Авто-индексатор на сервере каждые 2 мин генерирует `/cloud/index_v3.json` (дерево путей + SHA-256) из реального содержимого `/cloud` |
| Синхронизация | Архивы по `dir_size`/`items`, файлы по BLAKE3, удаление только `mods/*.jar` | Истинный **delta-sync по SHA-256**: качается только новое/изменённое, устаревшее удаляется во всех управляемых папках (`mods/`, `config/`, `fancymenu_data/`) |
| Загрузка файлов | Запись напрямую в целевой файл | **Атомарно**: `.tmp` → SHA-256 верификация → `rename`. Обрыв сети не повреждает клиент (3 ретрая с backoff) |
| Java | JDK 21.0.9 (zip с сервера) в `{game_dir}/runtime/java`, маркер `.version_hash` | **Portable JRE Temurin 21.0.11+10** в `{game_dir}/runtime/jre-21`. На каждом запуске `java -version` сверяется с точными строками сборки; при несовпадении — чистая переустановка. Старый `runtime/java` удаляется автоматически |
| Конфиги на сервере | `client-config.zip` (архив) | Распакованы: `/cloud/config/` (264 файла), `/cloud/fancymenu_data/` — правятся прямо на сервере, индексатор подхватывает |
| Смена папки игры | Баг: путь менялся, файлы не переносились → «вечная загрузка» | Фоновый перенос: глубокое копирование → SHA-256 верификация каждого файла → переключение конфига → удаление старой папки. Прогресс — события `relocate-status` |
| RAM | 5120–12288 MB | **2048–12288 MB**, дефолт 5120; при ≤ 8 GB системной RAM дефолт безопасно снижается до 3072 |
| Новости | 2 захардкоженные + `news.json` в корне | `/cloud/news/news_v3.json` (динамически, с размерами карточек 1x1/2x1/1x2/2x2). Пусто/оффлайн → 2 fallback-карточки в лаунчере. Управление — `news-redactor/` (Flet GUI) |
| Прогресс-бар | Тонкая полоска в сайдбаре | Крупный чанковый бар в стиле Minecraft: %, MB/s, ETA, текущий файл |
| Диагностика | — | При краше игры: модалка + «Скопировать диагностику» (crash-report, latest.log, launcher.log) |

## 2. Архитектура сервера (после миграции)

```
/var/www/download.inflexus.world/
├── manifest.json            # МОСТ для старых клиентов v2.0 (обновление лаунчера)
├── new/manifest.json        # МОСТ v2.0.x
├── settings.json            # remote-настройки лаунчера (ссылки, фон, java_args)
├── news.json                # legacy-новости для v2.1 (не трогать до вывода v2.1)
└── cloud/
    ├── index_v3.json        # ★ АВТОГЕНЕРИРУЕМОЕ дерево (не редактировать руками!)
    ├── manifest.json        # v2.1 (зашифрован) — оставлен для живых v2.1 клиентов
    ├── mods/                # 97 jar, распакованы (управляемая папка)
    ├── config/              # распаковано из client-config.zip (управляемая)
    ├── fancymenu_data/      # распаковано (управляемая)
    ├── options.txt          # дефолтные настройки (клиент качает только если нет)
    ├── archives/            # сервисные ZIP — остаются архивами
    │   ├── assets.zip  ├── libraries.zip  ├── versions.zip
    │   ├── shaderpacks.zip  └── client-config.zip (нужен v2.1; после вывода v2.1 → old/)
    ├── java/
    │   ├── OpenJDK21U-jre_x64_windows_hotspot_21.0.11_10.zip
    │   └── OpenJDK21U-jre_x64_linux_hotspot_21.0.11_10.tar.gz
    ├── news/
    │   ├── news_v3.json     # публикуется news-redactor'ом
    │   └── images/          # картинки новостей
    ├── exe-mirror/          # зеркала бинарников лаунчера
    └── old/                 # ВСЁ легаси: JDK 21.0.9, .bak/.broken, root-legacy/{client,java}
```

### Авто-индексатор
- Скрипт: `/usr/local/bin/cloud_indexer_v3.py` (копия в репо: `scratch/cloud_indexer_v3.py`).
- systemd: `cloud-indexer.service` + `cloud-indexer.timer` (каждые 2 мин, кэш хэшей
  по (size, mtime) в `/var/cache/cloud_indexer_v3.json` — пересчитываются только изменённые файлы).
- Управление: `systemctl status/restart cloud-indexer.timer`,
  разовый прогон: `python3 /usr/local/bin/cloud_indexer_v3.py`.
- Индексирует: `mods/`, `config/`, `fancymenu_data/`, `options.txt` (files);
  `archives/*.zip` (archives, с extract_to); `java/*` (java-блок). Новости не индексирует.

## 3. Логика лаунчера v3 (пайплайн запуска)

1. Конфиг + валидация ника; блокировка, если идёт перенос папки.
2. `GET /cloud/index_v3.json?t=<ts>` (+ парallel GitHub release check).
   - Недоступен и клиент уже мигрирован (`.v3_migrated` + versions/ + mods/) → **оффлайн-запуск** без sync.
   - Недоступен и клиента нет → понятная ошибка.
3. Самообновление лаунчера через GitHub Releases (как в v2.1).
4. Java: удалить легаси (`runtime/java`, `java.zip*`); `validate_jre(runtime/jre-21)` —
   запуск `java -version`, точные строки:
   - `openjdk version "21.0.11" 2026-04-21 LTS`
   - `Temurin-21.0.11+10`
   Невалидно → снести каталог → скачать архив из индекса (fallback: вшитые имена/SHA-256) → распаковать → повторная валидация.
5. Миграция (если нет `.v3_migrated`, но есть mods/versions/assets):
   - распаковать легаси-архивы (`client-config.zip` и т.п.) → удалить их;
   - удалить мусор v2 (`.tmp_*`, `java.zip*`) и старый JDK;
   - построить локальную таблицу SHA-256 (`.v3_hash_cache.json`);
   - посеять маркеры архивов (`.v3_archives.json`), если assets/libraries/versions уже
     распакованы — **перекачивания нет**;
   - `saves/, screenshots/, resourcepacks/, shaderpacks/, options.txt, logs/, crash-reports/` не трогаются никогда (PROTECTED_PATHS).
6. `sync_v3`: план (что качать/что удалять) → архивы → файлы (8 потоков, атомарно) →
   удаление устаревших → сохранение кэша хэшей.
7. `.v3_migrated` записывается только после первого полностью успешного sync.
8. Ванильные библиотеки Mojang (как раньше) → запуск игры → мониторинг процесса.
9. Закрытие игры: событие `game-closed {crashed, exit_code}`; краш → модалка диагностики.

Служебные файлы в game_dir: `.v3_migrated`, `.v3_hash_cache.json`, `.v3_archives.json`.

## 4. Совместимость со старыми клиентами

- v2.0: мосты `/manifest.json`, `/new/manifest.json` ведут на GitHub Releases → клиент
  самообновится до v3. Их java-ссылки перенаправлены в `cloud/old/root-legacy/java/`.
- v2.1: зашифрованный `/cloud/manifest.json` **пересобран** (ключи в `logs-agent/credentials.log`):
  java-ссылки → `cloud/old/OpenJDK21U-jdk_*_21.0.9_10.*`. Архивы/моды не менялись — v2.1 живёт.
- После публикации релиза v3.0.0 на GitHub все клиенты обновятся при следующем запуске.
- Через ~2 недели после релиза можно: удалить `/cloud/manifest.json`, перенести
  `archives/client-config.zip` в `old/`, удалить `news.json` из корня.

## 5. АВАРИЙНЫЙ ОТКАТ (rollback)

Полный бэкап (222 файла, 3.5 GB) сделан ДО любых изменений и верифицирован diff'ом:
`/root/download_backup` (18.07.2026).

### Полный откат сервера
```bash
systemctl disable --now cloud-indexer.timer
rm -rf /var/www/download.inflexus.world
cp -a /root/download_backup /var/www/download.inflexus.world
chown -R www-data:www-data /var/www/download.inflexus.world
# проверка:
curl -sI https://download.inflexus.world/cloud/manifest.json | head -1
```

### Точечный откат
- Только манифест v2.1: `cp /root/download_backup/cloud/manifest.json /var/www/download.inflexus.world/cloud/manifest.json`
- Только мосты: `cp /root/download_backup/manifest.json /var/www/download.inflexus.world/manifest.json` (аналогично `new/`)
- Убрать v3-индекс (v3-клиенты уйдут в оффлайн-режим): `systemctl disable --now cloud-indexer.timer && rm /var/www/download.inflexus.world/cloud/index_v3.json`

### Откат лаунчера
Опубликовать предыдущий релиз v2.1.0 как latest на GitHub — клиенты v3 самообновятся
вниз (версии сравниваются на неравенство, не на «больше»).

### Откат клиента (локально у игрока)
Удалить `.v3_migrated`, `.v3_hash_cache.json`, `.v3_archives.json`, `runtime/jre-21` в
папке игры — v2.1-лаунчер продолжит работать со старым манифестом; пользовательские
папки миграция не изменяла.

## 6. Тестовая матрица (req 18) — выполнено 18.07.2026

| Сценарий | Как проверено | Результат |
|---|---|---|
| Чистая установка | `cargo test sync_v3_clean_install_then_true_delta` (локальный HTTP-сервер: файлы+архив, распаковка) | OK |
| Миграция v2→v3 без перекачивания | Повторный sync после установки: 0 повторных обращений к серверу; `migration_detects_reorganizes_and_seeds_markers` (легаси-фикстура: старый JDK, .tmp, client-config.zip, saves) | OK |
| Модифицированный файл | Перекачивается ТОЛЬКО он (подсчёт хитов по URL) | OK |
| Устаревшие файлы | `mods/stale.jar` удалён; `saves/` и `options.txt` не тронуты | OK |
| Обрыв сети | Сервер рвёт соединение на середине 2 раза → ретраи, файл цел, `.tmp` очищен, существующий файл не повреждён | OK |
| Атомарность | Неверный SHA-256 → целевой файл не появляется/не портится | OK |
| Перенос папки | copy→verify roundtrip (`relocation_copy_and_verify_roundtrip`), включая saves | OK |
| RAM-лимиты | clamp 1024→2048, 99999→12288, дефолт по системной RAM | OK |
| Java-валидация | Реальный Temurin 21.0.11+10 (Windows) проходит проверку строк; пустая папка — нет | OK |
| Новости онлайн | Публикация через ServerClient редактора → публичный HTTP fetch со спанами | OK |
| Новости оффлайн/пусто | `fetch_news` возвращает ошибку/пусто → NewsGrid показывает 2 fallback-карточки (логика фронта) | OK |

Запуск тестов: `cd src-tauri && cargo test` (17 тестов).

## 7. Ключевые файлы кода

- `src-tauri/src/minecraft/sync.rs` — index_v3, delta-план, атомарные загрузки, sync_v3
- `src-tauri/src/minecraft/migrate.rs` — детект легаси, локальная миграция, лок-файл
- `src-tauri/src/minecraft/relocate.rs` — фоновый перенос папки игры
- `src-tauri/src/java/download.rs` — Portable JRE 21.0.11+10, точные строки версии
- `src-tauri/src/launcher/config.rs` — RAM-лимиты + systeminfo
- `src-tauri/src/main.rs` — пайплайн, fetch_news, get_crash_diagnostics, relocate_game_dir
- `src/components/news/NewsGrid.tsx` — сетка новостей со спанами + fallback
- `src/components/progress/MinecraftProgress.tsx` — крупный MC-прогресс
- `news-redactor/news_redactor.py` — Flet GUI редактор новостей
- `scratch/cloud_indexer_v3.py` — серверный авто-индексатор (копия)
