"""Вайтлист античита: консоль управления.

Подключается к Relay 146 по ключу (реквизиты из melody-server/config/servers.json,
раздел relay_server) и вызывает там /home/milky/services/whitelist_sign.py.
Приватный ключ подписи живёт только на реле, эта утилита его не видит.

Запуск: notebuns-admin.bat
"""

import hashlib
import json
import os
import pathlib
import re
import shlex
import sys
import time

try:
    import paramiko
except ImportError:
    print("Не установлена библиотека paramiko: pip install paramiko")
    sys.exit(1)

SERVERS = pathlib.Path(os.environ.get(
    "NOTEBUNS_SERVERS",
    pathlib.Path(__file__).resolve().parents[2] / "melody-server" / "config" / "servers.json"))
REMOTE = "/usr/bin/python3 /home/milky/services/whitelist_sign.py"
NICK = re.compile(r"^[A-Za-z0-9_]{3,16}$")
SHA = re.compile(r"^[0-9a-fA-F]{64}$")


def relay():
    with open(SERVERS, encoding="utf-8") as f:
        cfg = json.load(f)["relay_server"]
    client = paramiko.SSHClient()
    client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    client.connect(cfg["host"], port=int(cfg.get("port", 22)), username=cfg["user"],
                   pkey=paramiko.Ed25519Key.from_private_key_file(cfg["key_path"]),
                   timeout=30, banner_timeout=30, look_for_keys=False, allow_agent=False)
    return client


def remote(client, *args):
    command = REMOTE + " " + " ".join(shlex.quote(a) for a in args)
    _, out, err = client.exec_command(command, timeout=120)
    text = out.read().decode("utf-8", "replace")
    problem = err.read().decode("utf-8", "replace").strip()
    if out.channel.recv_exit_status() != 0:
        raise RuntimeError(problem or text or "команда не выполнена")
    return text


def show(client):
    payload = json.loads(remote(client, "show"))
    nicks = payload.get("bypass_nicknames", [])
    packs = payload.get("allowed_resourcepacks", [])
    print()
    print("Действует до:", time.strftime("%d.%m.%Y", time.gmtime(payload.get("expires", 0))))
    print("Ники без античита (%d):" % len(nicks))
    for n in nicks:
        print("   ", n)
    print("Разрешённые ресурспаки (%d):" % len(packs))
    for i, p in enumerate(packs, 1):
        print("   %2d. %s  %s" % (i, p["sha256"][:16], p.get("name", "")))
    return payload


def pack_hash(value):
    value = value.strip().strip('"')
    if SHA.match(value):
        return value.lower(), ""
    path = pathlib.Path(value)
    if path.is_file():
        return hashlib.sha256(path.read_bytes()).hexdigest(), path.name
    raise ValueError("нужен sha256 или путь к файлу ресурспака")


def main():
    if sys.platform == "win32":
        os.system("")
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    client = relay()
    try:
        payload = show(client)
        while True:
            print()
            print("1 добавить ник   2 убрать ник   3 добавить ресурспак   4 убрать ресурспак")
            print("5 продлить срок  6 обновить список  0 выход")
            choice = input("> ").strip()
            try:
                if choice == "0":
                    return
                if choice == "1":
                    nick = input("Ник: ").strip()
                    if not NICK.match(nick):
                        print("Ник: 3-16 символов, латиница, цифры, _")
                        continue
                    print(remote(client, "add-nick", nick).strip())
                elif choice == "2":
                    print(remote(client, "remove-nick", input("Ник: ").strip()).strip())
                elif choice == "3":
                    sha, name = pack_hash(input("sha256 или путь к .zip: "))
                    name = input("Название [%s]: " % name).strip() or name or "без имени"
                    print(remote(client, "add-pack", sha, name).strip())
                elif choice == "4":
                    index = input("Номер ресурспака из списка: ").strip()
                    packs = payload.get("allowed_resourcepacks", [])
                    if not index.isdigit() or not 1 <= int(index) <= len(packs):
                        print("Нет такого номера")
                        continue
                    print(remote(client, "remove-pack", packs[int(index) - 1]["sha256"]).strip())
                elif choice == "5":
                    days = input("На сколько дней продлить: ").strip()
                    if not days.isdigit():
                        print("Нужно число дней")
                        continue
                    print(remote(client, "extend", days).strip())
                elif choice != "6":
                    continue
                payload = show(client)
            except Exception as exc:
                print("Не получилось:", exc)
    finally:
        client.close()


if __name__ == "__main__":
    main()
