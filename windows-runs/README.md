# windows-runs — админские утилиты / Admin tools

Служебные скрипты для Windows: управление вайтлистом античита и запуск лаунчера
в режиме тестирования.

Windows helper scripts: anti-cheat whitelist management and launching the
launcher in testing mode.

---

## `notebuns-admin.bat` — вайтлист античита / Anti-cheat whitelist

Интерактивная консоль. При запуске подключается к серверу раздачи
(`94.26.249.202`), показывает текущий список и позволяет его менять.

Interactive console. On startup it connects to the download server
(`94.26.249.202`), shows the current list and lets you edit it.

**Возможности / Features**

| Пункт меню | Действие |
|---|---|
| `1` | Добавить ник — античит полностью отключается для этого игрока |
| `2` | Удалить ник — античит снова включается |
| `3` | Добавить ресурспак по SHA-256 |
| `4` | Удалить ресурспак |
| `5` | Продлить срок действия подписи |
| `6` | Обновить экран |
| `f` | Посчитать SHA-256 локального файла и сразу добавить его |
| `q` | Выход |

**Первый запуск.** Скрипт спросит хост, пользователя и пароль. По желанию
реквизиты сохраняются в `server.local.json` рядом со скриптом — этот файл
внесён в `.gitignore` и **никогда не должен попадать в репозиторий**.

**First run.** The script asks for host, user and password. Credentials can
optionally be saved to `server.local.json` next to the script — that file is
in `.gitignore` and **must never be committed**.

Требуется Python 3 и библиотека `paramiko` (устанавливается автоматически).
Requires Python 3 and `paramiko` (installed automatically).

### Как это защищено / How this is secured

Вайтлист — это канал **обхода** античита, поэтому он подписан:

* Приватный ключ Ed25519 лежит только на сервере:
  `/etc/notebuns/keys/whitelist_ed25519_private.key` (`chmod 600`, только root).
  Утилита не подписывает файл сама — она вызывает серверный скрипт
  `/usr/local/bin/notebuns_whitelist.py`, который и ставит подпись.
* Публичный ключ вшит в лаунчер (`src-tauri/src/minecraft/whitelist.rs`).
* Лаунчер проверяет подпись перед применением. Подменить вайтлист локально
  (через `hosts`, локальный прокси, правку файла на диске) **невозможно** —
  подпись не сойдётся и список будет отвергнут.
* У подписи есть срок действия (по умолчанию 30 дней). Просроченный вайтлист
  отвергается — это защита от повторного проигрывания старой версии, в которой
  ник ещё был разрешён.
* При любой ошибке (нет сети, битая подпись, истёк срок) вайтлист считается
  **пустым**, то есть античит работает в полную силу. Fail-closed.

The whitelist is an anti-cheat **bypass** channel, so it is signed. The Ed25519
private key lives only on the server (`chmod 600`, root only); the launcher
verifies the signature with an embedded public key and rejects any forgery.
The signature expires (30 days by default) to prevent rollback replay. On any
error the whitelist is treated as empty — the anti-cheat stays fully enforced.

### Ротация ключа / Key rotation

1. Сгенерировать новую пару на сервере в `/etc/notebuns/keys/`.
2. Обновить константу `WHITELIST_PUBLIC_KEY_B64` в
   `src-tauri/src/minecraft/whitelist.rs`.
3. Выпустить новую версию лаунчера, затем переподписать вайтлист (`resign`).

Порядок важен: старые клиенты не примут вайтлист, подписанный новым ключом.
Order matters: old clients will not accept a whitelist signed with the new key.

---

## `dev-test.bat` — режим тестирования / Testing mode

Полный прогон проверок, затем запуск лаунчера в dev-режиме.

Full check suite, then the launcher in dev mode.

```
dev-test.bat            полная проверка + запуск / full checks + launch
dev-test.bat --quick    без проверок, сразу запуск / skip checks, launch now
dev-test.bat --no-run   только проверки / checks only
```

**Что проверяется / What is checked**

1. Node.js и Rust/Cargo в `PATH`
2. `node_modules` (при отсутствии — `npm install`)
3. TypeScript: `npx tsc --noEmit`
4. Тесты Rust: `cargo test` — delta-sync, миграция, перенос папки, RAM,
   и проверка подписи вайтлиста античита
5. Сборка фронтенда: `npm run build`
6. Запуск: `npx tauri dev` на `http://localhost:14320`

В режиме запуска выставляются `RUST_LOG=debug,NoteBuns=trace`,
`RUST_BACKTRACE=full` и `NOTEBUNS_TEST_MODE=1`.

Any failing step stops the script before the launcher starts.
