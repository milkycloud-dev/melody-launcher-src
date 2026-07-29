#!/usr/bin/env python3
"""NoteBuns Anti-Cheat Whitelist Admin CLI.

Интерактивная консоль управления вайтлистом античита. При запуске
подключается к серверу, показывает текущий список ников с отключённым
античитом и разрешённых ресурспаков, позволяет добавлять и удалять записи.

Interactive console for managing the anti-cheat whitelist. On startup it
connects to the server, shows the current list of nicknames with the anti-cheat
disabled plus allowed resourcepacks, and lets you add and remove entries.

ВАЖНО О БЕЗОПАСНОСТИ / SECURITY NOTE
------------------------------------
Приватный ключ подписи НИКОГДА не покидает сервер. Эта утилита не подписывает
файл сама — она вызывает серверный скрипт notebuns_whitelist.py, который
подписывает вайтлист ключом из /etc/notebuns/keys (chmod 600, только root).
Лаунчер проверяет подпись вшитым публичным ключом, поэтому подменить вайтлист
на стороне игрока (hosts, локальный прокси) невозможно.

The signing private key NEVER leaves the server. This tool does not sign the
file itself — it invokes the server-side notebuns_whitelist.py script, which
signs the whitelist with the key from /etc/notebuns/keys (chmod 600, root only).
The launcher verifies the signature with an embedded public key, so the
whitelist cannot be spoofed on the player's machine (hosts, local proxy).

Запуск / Run:
    notebuns-admin.bat
"""

import getpass
import json
import os
import re
import sys

try:
    import paramiko
except ImportError:
    print("ОШИБКА: не установлена библиотека paramiko / paramiko is not installed")
    print("Установите её командой / Install it with:")
    print("    pip install paramiko")
    sys.exit(1)

# Сервер раздачи, на котором лежит вайтлист и ключ подписи
# The download server holding the whitelist and the signing key
DEFAULT_HOST = "94.26.249.202"
DEFAULT_USER = "root"
REMOTE_SCRIPT = "/usr/local/bin/notebuns_whitelist.py"

# Конфиг с реквизитами лежит рядом со скриптом и НЕ попадает в git
# The credentials config lives next to the script and is NOT committed to git
CONFIG_PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "server.local.json")

NICK_RE = re.compile(r"^[A-Za-z0-9_]{3,16}$")
SHA256_RE = re.compile(r"^[0-9a-fA-F]{64}$")


# ---------------------------------------------------------------------------
# Вывод / Output helpers
# ---------------------------------------------------------------------------

def _supports_color():
    return sys.stdout.isatty() and os.name != "nt" or os.environ.get("ANSICON")


class C:
    """ANSI-цвета; на несовместимых консолях становятся пустыми строками."""
    _on = True

    @classmethod
    def _c(cls, code):
        return code if cls._on else ""

    @classmethod
    def head(cls, s):
        return cls._c("\033[1;36m") + s + cls._c("\033[0m")

    @classmethod
    def ok(cls, s):
        return cls._c("\033[1;32m") + s + cls._c("\033[0m")

    @classmethod
    def warn(cls, s):
        return cls._c("\033[1;33m") + s + cls._c("\033[0m")

    @classmethod
    def err(cls, s):
        return cls._c("\033[1;31m") + s + cls._c("\033[0m")

    @classmethod
    def dim(cls, s):
        return cls._c("\033[2m") + s + cls._c("\033[0m")


def enable_windows_ansi():
    """Включает ANSI-последовательности в консоли Windows 10+."""
    if os.name != "nt":
        return True
    try:
        import ctypes

        kernel32 = ctypes.windll.kernel32
        # ENABLE_VIRTUAL_TERMINAL_PROCESSING = 0x0004
        kernel32.SetConsoleMode(kernel32.GetStdHandle(-11), 7)
        return True
    except Exception:
        return False


# ---------------------------------------------------------------------------
# Подключение / Connection
# ---------------------------------------------------------------------------

def load_config():
    if os.path.isfile(CONFIG_PATH):
        try:
            with open(CONFIG_PATH, encoding="utf-8") as f:
                return json.load(f)
        except (OSError, json.JSONDecodeError):
            print(C.warn(f"Не удалось прочитать {CONFIG_PATH}, спросим реквизиты"))
    return {}


def save_config(cfg):
    try:
        with open(CONFIG_PATH, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2)
        if os.name != "nt":
            os.chmod(CONFIG_PATH, 0o600)
        print(C.dim(f"Реквизиты сохранены в {CONFIG_PATH} (файл в .gitignore)"))
    except OSError as exc:
        print(C.warn(f"Не удалось сохранить конфиг: {exc}"))


def connect():
    cfg = load_config()
    host = cfg.get("host") or DEFAULT_HOST
    user = cfg.get("user") or DEFAULT_USER
    password = cfg.get("password")

    if not password:
        print(C.head("=== Подключение к серверу NoteBuns ==="))
        entered_host = input(f"Хост [{host}]: ").strip()
        host = entered_host or host
        entered_user = input(f"Пользователь [{user}]: ").strip()
        user = entered_user or user
        password = getpass.getpass("Пароль (не отображается): ")

    print(C.dim(f"Подключение к {user}@{host} ..."))
    client = paramiko.SSHClient()
    client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        client.connect(
            hostname=host,
            username=user,
            password=password,
            timeout=20,
            look_for_keys=False,
            allow_agent=False,
        )
    except Exception as exc:
        print(C.err(f"Не удалось подключиться: {type(exc).__name__}: {exc}"))
        sys.exit(1)

    print(C.ok(f"Подключено к {host}"))

    if not cfg.get("password"):
        answer = input("Сохранить реквизиты локально для следующих запусков? [y/N]: ")
        if answer.strip().lower() in ("y", "yes", "д", "да"):
            save_config({"host": host, "user": user, "password": password})

    return client


def run_remote(client, args, as_json=False):
    """Вызывает серверный скрипт вайтлиста и возвращает (rc, stdout, stderr)."""
    quoted = " ".join(f"'{a}'" if a else "''" for a in args)
    cmd = f"python3 {REMOTE_SCRIPT} {quoted}"
    if as_json:
        cmd += " --json"
    stdin, stdout, stderr = client.exec_command(cmd, timeout=60)
    out = stdout.read().decode("utf-8", "replace")
    err = stderr.read().decode("utf-8", "replace")
    rc = stdout.channel.recv_exit_status()
    return rc, out, err


def fetch_whitelist(client):
    rc, out, err = run_remote(client, ["show"], as_json=True)
    if rc != 0:
        print(C.err(f"Не удалось получить вайтлист: {err.strip() or rc}"))
        return None
    try:
        return json.loads(out.strip())
    except json.JSONDecodeError:
        print(C.err(f"Некорректный ответ сервера: {out[:200]}"))
        return None


# ---------------------------------------------------------------------------
# Экран / Screen
# ---------------------------------------------------------------------------

def show(data):
    import time

    print()
    print(C.head("=" * 62))
    print(C.head("   NoteBuns — Вайтлист античита / Anti-Cheat Whitelist"))
    print(C.head("=" * 62))

    expires = data.get("expires", 0)
    left_days = (expires - time.time()) / 86400
    generated = data.get("generated", 0)
    print(f"  обновлён / updated : {time.strftime('%Y-%m-%d %H:%M', time.localtime(generated))}")
    exp_text = f"{time.strftime('%Y-%m-%d %H:%M', time.localtime(expires))} ({left_days:.1f} дн.)"
    if left_days < 0:
        print(f"  истекает / expires : {C.err(exp_text + '  ИСТЁК!')}")
    elif left_days < 7:
        print(f"  истекает / expires : {C.warn(exp_text)}")
    else:
        print(f"  истекает / expires : {exp_text}")

    nicks = data.get("bypass_nicknames", [])
    print()
    print(C.head(f"  Ники без античита ({len(nicks)})"))
    if nicks:
        for i, n in enumerate(nicks, 1):
            print(f"    {i:>2}. {n}")
    else:
        print(C.dim("    (список пуст)"))

    packs = data.get("allowed_resourcepacks", [])
    print()
    print(C.head(f"  Разрешённые ресурспаки ({len(packs)})"))
    if packs:
        for i, p in enumerate(packs, 1):
            name = p.get("name") or C.dim("(без имени)")
            print(f"    {i:>2}. {p['sha256'][:16]}...  {name}")
    else:
        print(C.dim("    (список пуст)"))
    print()


MENU = """  [1] Добавить ник (отключить античит)      [4] Удалить ресурспак
  [2] Удалить ник (включить античит)        [5] Продлить срок подписи
  [3] Добавить ресурспак (SHA-256)          [6] Обновить / Refresh
  [f] Посчитать SHA-256 локального файла    [g] Раздел NoteBuns Gate
  [q] Выход
"""

# Подключение к игровому серверу открывается лениво, при первом входе в раздел:
# панель античита работает с другой машиной, и требовать оба пароля на старте
# ради раздела, куда могут ни разу не зайти, незачем.
_gate_client = None


def open_gate_section():
    """Раздел управления Gate. Соединение переиспользуется в рамках сеанса."""
    global _gate_client
    try:
        import gate_admin
    except ImportError as exc:
        print(C.err(f"  Модуль gate_admin недоступен: {exc}"))
        return
    if _gate_client is None:
        _gate_client = gate_admin.connect(C)
        if _gate_client is None:
            return
    gate_admin.section(_gate_client, C)


def prompt_action(client, data):
    print(MENU)
    choice = input("Действие: ").strip().lower()

    if choice == "1":
        nick = input("  Ник: ").strip()
        if not NICK_RE.match(nick):
            print(C.err("  Некорректный ник (3-16 символов: A-Z a-z 0-9 _)"))
            return True
        print(C.warn(f"  Античит будет ПОЛНОСТЬЮ отключён для '{nick}'."))
        if input("  Подтвердить? [y/N]: ").strip().lower() not in ("y", "yes", "д", "да"):
            print(C.dim("  Отменено"))
            return True
        rc, out, err = run_remote(client, ["add-nick", nick])
        print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "2":
        nicks = data.get("bypass_nicknames", [])
        if not nicks:
            print(C.dim("  Список пуст"))
            return True
        nick = input("  Ник (или номер из списка): ").strip()
        if nick.isdigit() and 1 <= int(nick) <= len(nicks):
            nick = nicks[int(nick) - 1]
        rc, out, err = run_remote(client, ["remove-nick", nick])
        print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "3":
        digest = input("  SHA-256 ресурспака: ").strip().lower()
        if not SHA256_RE.match(digest):
            print(C.err("  Это не SHA-256 (нужно 64 hex-символа)"))
            return True
        name = input("  Имя файла (необязательно): ").strip()
        rc, out, err = run_remote(client, ["add-hash", digest, name])
        print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "4":
        packs = data.get("allowed_resourcepacks", [])
        if not packs:
            print(C.dim("  Список пуст"))
            return True
        val = input("  SHA-256 (или номер из списка): ").strip()
        if val.isdigit() and 1 <= int(val) <= len(packs):
            val = packs[int(val) - 1]["sha256"]
        rc, out, err = run_remote(client, ["remove-hash", val.lower()])
        print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "5":
        days = input("  Срок действия подписи в днях [30]: ").strip() or "30"
        if not days.isdigit():
            print(C.err("  Нужно число"))
            return True
        rc, out, err = run_remote(client, ["set-expiry", days])
        print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "f":
        path = input("  Путь к файлу ресурспака: ").strip().strip('"')
        if not os.path.isfile(path):
            print(C.err("  Файл не найден"))
            return True
        import hashlib

        h = hashlib.sha256()
        with open(path, "rb") as f:
            for chunk in iter(lambda: f.read(1024 * 1024), b""):
                h.update(chunk)
        digest = h.hexdigest()
        print(C.ok(f"  SHA-256: {digest}"))
        if input("  Добавить в вайтлист? [y/N]: ").strip().lower() in ("y", "yes", "д", "да"):
            rc, out, err = run_remote(
                client, ["add-hash", digest, os.path.basename(path)]
            )
            print(C.ok("  " + out.strip()) if rc == 0 else C.err("  " + (err.strip() or out.strip())))

    elif choice == "6":
        pass

    elif choice == "g":
        open_gate_section()

    elif choice in ("q", "quit", "exit", "выход"):
        return False

    else:
        print(C.dim("  Неизвестная команда"))

    return True


def main():
    C._on = enable_windows_ansi() or os.name != "nt"
    client = connect()
    try:
        while True:
            data = fetch_whitelist(client)
            if data is None:
                return 1
            show(data)
            if not prompt_action(client, data):
                break
        # Финальная проверка подписи перед выходом
        # Final signature check before exiting
        rc, out, err = run_remote(client, ["verify"])
        print()
        if rc == 0:
            print(C.ok(f"Подпись вайтлиста корректна. {out.strip()}"))
        else:
            print(C.warn(f"Внимание: {out.strip() or err.strip()}"))
        print(C.dim("До встречи."))
        return 0
    finally:
        client.close()
        if _gate_client is not None:
            _gate_client.close()


if __name__ == "__main__":
    try:
        sys.exit(main())
    except KeyboardInterrupt:
        print("\nПрервано.")
        sys.exit(130)
