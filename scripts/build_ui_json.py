"""Собирает ui.json по вызовам t() и link() в исходниках.

Файл с надписями составляется не вручную, а вычитывается из кода: иначе он
разойдётся с интерфейсом на первой же правке, и правка на сервере перестанет
что-либо менять — молча, без единой ошибки.

Значения берутся из запасного текста рядом с ключом, то есть опубликованный
файл по умолчанию повторяет то, что уже видит игрок. Меняя его на сервере, вы
меняете надпись; удаляя ключ — возвращаете встроенную.

Запуск: python scripts/build_ui_json.py [--check]
"""
import io
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "src")
OUT = os.path.join(ROOT, "ui.json")

# t("ключ", "текст") и link("ключ", адрес).
#
# Второй аргумент бывает трёх видов: одна строка, склейка через + и выражение
# вида `config.link_discord || "https://..."`. Последний случай важен: у ссылок
# запасное значение часто приходит из серверных настроек, и без его разбора ключ
# не попал бы в файл — то есть менять его на сервере было бы нечем.
CALL = re.compile(r'\b(t|link)\(\s*"([^"]+)"\s*,\s*([^()]*(?:\([^()]*\)[^()]*)*)\)', re.S)
PIECE = re.compile(r'"((?:[^"\\]|\\.)*)"')


def strip_comments(text):
    """Убирает комментарии перед разбором.

    В пояснении к самому механизму стоит пример вызова, и без этого он попадал
    в файл настоящим ключом. Файл с надписями должен описывать интерфейс, а не
    документацию к нему.
    """
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    return re.sub(r"^\s*//.*$", "", text, flags=re.M)


def collect():
    strings, links = {}, {}
    for base, _dirs, files in os.walk(SRC):
        for name in files:
            if not name.endswith((".tsx", ".ts")):
                continue
            path = os.path.join(base, name)
            text = strip_comments(io.open(path, encoding="utf-8").read())
            for kind, key, raw in CALL.findall(text):
                pieces = [
                    p.encode().decode("unicode_escape") if "\\" in p else p
                    for p in PIECE.findall(raw)
                ]
                if not pieces:
                    continue
                # У надписи части склеиваются, у адреса берётся последняя: перед
                # ней стоит источник вроде config.link_discord, а сам адрес —
                # это запасное значение справа от ||.
                value = "".join(pieces) if kind == "t" else pieces[-1]
                target = strings if kind == "t" else links
                if key in target and target[key] != value:
                    print(f"  РАСХОЖДЕНИЕ у ключа {key}:")
                    print(f"    {target[key]!r}")
                    print(f"    {value!r}")
                target[key] = value
    return strings, links


def main():
    strings, links = collect()

    doc = {
        "_comment": (
            "Надписи и адреса лаунчера. Меняются без пересборки: лаунчер берёт "
            "значение отсюда, а при отсутствии ключа — встроенное. Пустая строка "
            "тоже означает «встроенное»: пустая кнопка выглядела бы поломкой. "
            "В links принимаются только адреса на http(s)."
        ),
        "version": 1,
        "strings": dict(sorted(strings.items())),
        "links": dict(sorted(links.items())),
    }
    body = json.dumps(doc, ensure_ascii=False, indent=2) + "\n"

    if "--check" in sys.argv:
        current = io.open(OUT, encoding="utf-8").read() if os.path.exists(OUT) else ""
        same = current == body
        print("ui.json актуален" if same else "ui.json устарел — перегенерируйте")
        return 0 if same else 1

    io.open(OUT, "w", encoding="utf-8", newline="\n").write(body)
    print(f"ui.json: строк {len(strings)}, адресов {len(links)}")
    for k in sorted(links):
        print(f"  адрес {k} = {links[k]}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
