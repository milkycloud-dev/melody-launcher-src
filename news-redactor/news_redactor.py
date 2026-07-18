"""NoteBuns News Redactor V3.0.1 — desktop GUI (Flet, no Tkinter).

Publishes and manages launcher news in /cloud/news/ on the download server:
  - create / edit / delete news cards;
  - per-card visual size (span): 1x1, 2x1, 1x2, 2x2 — the launcher renders the
    same spans in its 4-column news grid;
  - card type: "card" (a single card) or "carousel" (a horizontal scroller of
    multiple slides — each with its own title/description/image/link);
  - live grid preview mirroring the launcher layout;
  - uploads local images to /cloud/news/images/ over SFTP;
  - publishes news_v3.json atomically (tmp + rename).

The launcher fetches https://download.inflexus.world/cloud/news/news_v3.json.
When the file is missing/empty or the server is offline, the launcher shows its
two built-in fallback cards.

Connection settings are stored in ~/.notebuns_news_redactor.json (the password
is stored only if "remember" is enabled).
"""

from __future__ import annotations

import datetime
import json
import os
import posixpath
import re
import sys
import uuid

try:
    import flet as ft
    import paramiko
except ImportError:
    import subprocess

    subprocess.check_call([sys.executable, "-m", "pip", "install", "flet", "paramiko"])
    import flet as ft
    import paramiko

# Flet >=0.27 compatibility aliases (same approach as admin-panel-minecraft).
if hasattr(ft, "Colors") and not hasattr(ft, "colors"):
    ft.colors = ft.Colors
if hasattr(ft, "Icons") and not hasattr(ft, "icons"):
    ft.icons = ft.Icons
if hasattr(ft, "Button"):
    ft.ElevatedButton = ft.Button

REMOTE_NEWS_DIR = "/var/www/download.inflexus.world/cloud/news"
REMOTE_NEWS_JSON = REMOTE_NEWS_DIR + "/news_v3.json"
REMOTE_IMAGES_DIR = REMOTE_NEWS_DIR + "/images"
PUBLIC_BASE = "https://download.inflexus.world/cloud/news/"
SPANS = ["1x1", "2x1", "1x2", "2x2"]
CONFIG_PATH = os.path.join(os.path.expanduser("~"), ".notebuns_news_redactor.json")


def load_local_config() -> dict:
    try:
        with open(CONFIG_PATH, encoding="utf-8") as f:
            return json.load(f)
    except Exception:
        return {}


def save_local_config(cfg: dict) -> None:
    try:
        with open(CONFIG_PATH, "w", encoding="utf-8") as f:
            json.dump(cfg, f, indent=2)
    except Exception:
        pass


class ServerClient:
    """Thin SFTP wrapper for news publishing."""

    def __init__(self) -> None:
        self.ssh: paramiko.SSHClient | None = None
        self.sftp: paramiko.SFTPClient | None = None

    @property
    def connected(self) -> bool:
        return self.sftp is not None

    def connect(self, host: str, user: str, password: str) -> None:
        self.close()
        ssh = paramiko.SSHClient()
        ssh.set_missing_host_key_policy(paramiko.AutoAddPolicy())
        ssh.connect(host, username=user, password=password, timeout=15)
        self.ssh = ssh
        self.sftp = ssh.open_sftp()
        self._exec(f"mkdir -p {REMOTE_IMAGES_DIR}")

    def close(self) -> None:
        if self.sftp:
            try:
                self.sftp.close()
            except Exception:
                pass
        if self.ssh:
            try:
                self.ssh.close()
            except Exception:
                pass
        self.ssh = None
        self.sftp = None

    def _exec(self, cmd: str) -> str:
        assert self.ssh is not None
        _, out, _ = self.ssh.exec_command(cmd, timeout=60)
        data = out.read().decode(errors="replace")
        out.channel.recv_exit_status()
        return data

    def load_news(self) -> list[dict]:
        assert self.sftp is not None
        try:
            with self.sftp.open(REMOTE_NEWS_JSON) as f:
                data = json.load(f)
            return data if isinstance(data, list) else []
        except FileNotFoundError:
            return []
        except Exception:
            return []

    def publish_news(self, items: list[dict]) -> None:
        assert self.sftp is not None
        payload = json.dumps(items, ensure_ascii=False, indent=1)
        tmp = REMOTE_NEWS_JSON + ".tmp"
        with self.sftp.open(tmp, "w") as f:
            f.write(payload)
        self._exec(f"mv -f {tmp} {REMOTE_NEWS_JSON} && chown -R www-data:www-data {REMOTE_NEWS_DIR}")

    def upload_image(self, local_path: str) -> str:
        """Upload a local image, return its public URL."""
        assert self.sftp is not None
        name = os.path.basename(local_path)
        safe = re.sub(r"[^A-Za-z0-9._-]", "_", name)
        remote_name = f"{uuid.uuid4().hex[:8]}_{safe}"
        remote = posixpath.join(REMOTE_IMAGES_DIR, remote_name)
        self.sftp.put(local_path, remote)
        self._exec(f"chown www-data:www-data {remote}")
        return PUBLIC_BASE + "images/" + remote_name


def main(page: ft.Page) -> None:
    page.title = "NoteBuns News Redactor v3.0.1 · milkycloud"
    page.window.width = 1120
    page.window.height = 760
    page.theme_mode = ft.ThemeMode.DARK
    page.padding = 16

    client = ServerClient()
    news: list[dict] = []
    editing_index: int | None = None
    current_slides: list[dict[str, str]] = []
    local_cfg = load_local_config()

    # ------------------------------------------------------------------ status
    status_text = ft.Text("Не подключено", size=12, color=ft.Colors.GREY)

    def set_status(msg: str, ok: bool | None = None) -> None:
        status_text.value = msg
        status_text.color = (
            ft.Colors.GREEN_400 if ok else ft.Colors.RED_400 if ok is False else ft.Colors.GREY
        )
        page.update()

    # -------------------------------------------------------------- connection
    host_field = ft.TextField(label="Сервер", value=local_cfg.get("host", "94.26.249.202"), width=180, dense=True)
    user_field = ft.TextField(label="Пользователь", value=local_cfg.get("user", "root"), width=140, dense=True)
    pass_field = ft.TextField(
        label="Пароль", value=local_cfg.get("password", ""), password=True,
        can_reveal_password=True, width=200, dense=True,
    )
    remember_cb = ft.Checkbox(label="Запомнить", value=bool(local_cfg.get("password")), scale=0.9)

    def do_connect(_=None) -> None:
        set_status("Подключение...")
        try:
            client.connect(host_field.value.strip(), user_field.value.strip(), pass_field.value)
            cfg = {"host": host_field.value.strip(), "user": user_field.value.strip()}
            if remember_cb.value:
                cfg["password"] = pass_field.value
            save_local_config(cfg)
            nonlocal_news_replace(client.load_news())
            set_status(f"Подключено · {len(news)} новостей на сервере", ok=True)
        except Exception as e:
            set_status(f"Ошибка подключения: {e}", ok=False)

    connect_btn = ft.ElevatedButton("Подключиться", icon=ft.Icons.LINK, on_click=do_connect)

    # ------------------------------------------------------------------ editor
    ed_type = ft.Dropdown(
        label="Тип карточки",
        value="card",
        options=[ft.dropdown.Option("card", "Обычная (card)"), ft.dropdown.Option("carousel", "Прокрут (carousel)")],
        width=200,
        dense=True,
    )
    ed_title = ft.TextField(label="Заголовок", dense=True)
    ed_desc = ft.TextField(label="Описание", multiline=True, min_lines=2, max_lines=4, dense=True)
    ed_image = ft.TextField(
        label="Картинка (URL или путь к локальному файлу)", dense=True,
        hint_text="https://... или C:\\path\\to\\image.jpg",
    )
    ed_link = ft.TextField(label="Ссылка (открывается по клику)", dense=True)
    ed_span = ft.Dropdown(
        label="Размер карточки",
        value="1x1",
        options=[ft.dropdown.Option(s) for s in SPANS],
        width=160,
        dense=True,
    )
    ed_date = ft.TextField(
        label="Дата", value=datetime.date.today().isoformat(), width=160, dense=True,
    )

    # Поля обычной карточки (скрываются при типе "carousel")
    # Regular-card fields (hidden when type is "carousel")
    card_fields = ft.Column([ed_title, ed_desc, ed_image, ed_link], spacing=8)

    # Редактор слайдов для типа "carousel" / Slide editor for "carousel" type
    slides_column = ft.Column(spacing=6)
    slides_editor = ft.Column(
        [
            ft.Row(
                [
                    ft.Text("Слайды прокрута", size=13, weight=ft.FontWeight.BOLD),
                    ft.Container(expand=True),
                    ft.TextButton("+ Добавить слайд", icon=ft.Icons.ADD, on_click=lambda _: add_slide()),
                ]
            ),
            slides_column,
        ],
        spacing=6,
        visible=False,
    )

    def refresh_slides_editor() -> None:
        slides_column.controls.clear()
        for i, sl in enumerate(current_slides):
            t = ft.TextField(label=f"Заголовок #{i + 1}", value=sl.get("title", ""), dense=True,
                              on_change=lambda e, i=i: current_slides[i].__setitem__("title", e.control.value))
            d = ft.TextField(label="Описание", value=sl.get("description", ""), dense=True,
                              on_change=lambda e, i=i: current_slides[i].__setitem__("description", e.control.value))
            im = ft.TextField(label="Картинка (URL/путь)", value=sl.get("image", ""), dense=True,
                               on_change=lambda e, i=i: current_slides[i].__setitem__("image", e.control.value))
            lk = ft.TextField(label="Ссылка", value=sl.get("link", ""), dense=True,
                               on_change=lambda e, i=i: current_slides[i].__setitem__("link", e.control.value))
            slides_column.controls.append(
                ft.Container(
                    bgcolor=ft.Colors.with_opacity(0.05, ft.Colors.WHITE),
                    border_radius=8,
                    padding=8,
                    content=ft.Column(
                        [
                            ft.Row(
                                [
                                    ft.Text(f"Слайд {i + 1}", size=11, color=ft.Colors.GREY),
                                    ft.Container(expand=True),
                                    ft.IconButton(ft.Icons.ARROW_UPWARD, icon_size=14, on_click=lambda _, i=i: move_slide(i, -1)),
                                    ft.IconButton(ft.Icons.ARROW_DOWNWARD, icon_size=14, on_click=lambda _, i=i: move_slide(i, 1)),
                                    ft.IconButton(ft.Icons.DELETE, icon_size=14, icon_color=ft.Colors.RED_400, on_click=lambda _, i=i: remove_slide(i)),
                                ]
                            ),
                            t, d, im, lk,
                        ],
                        spacing=4,
                    ),
                )
            )
        page.update()

    def add_slide(_=None) -> None:
        current_slides.append({"title": "", "description": "", "image": "", "link": ""})
        refresh_slides_editor()

    def remove_slide(i: int) -> None:
        del current_slides[i]
        refresh_slides_editor()

    def move_slide(i: int, delta: int) -> None:
        j = i + delta
        if 0 <= j < len(current_slides):
            current_slides[i], current_slides[j] = current_slides[j], current_slides[i]
            refresh_slides_editor()

    def on_type_change(_=None) -> None:
        is_carousel = ed_type.value == "carousel"
        card_fields.visible = not is_carousel
        slides_editor.visible = is_carousel
        page.update()

    ed_type.on_change = on_type_change

    editor_title = ft.Text("Новая новость", size=16, weight=ft.FontWeight.BOLD)

    def clear_editor(_=None) -> None:
        nonlocal editing_index
        editing_index = None
        editor_title.value = "Новая новость"
        ed_type.value = "card"
        ed_title.value = ""
        ed_desc.value = ""
        ed_image.value = ""
        ed_link.value = ""
        ed_span.value = "1x1"
        ed_date.value = datetime.date.today().isoformat()
        current_slides.clear()
        refresh_slides_editor()
        on_type_change()
        page.update()

    def upload_if_local(image: str) -> str:
        """Upload a local image path to the server, return public URL as-is otherwise."""
        image = (image or "").strip()
        if not image or image.lower().startswith(("http://", "https://", "/")):
            return image
        if not client.connected:
            raise RuntimeError("Для загрузки локальной картинки нужно подключение")
        if not os.path.isfile(image):
            raise RuntimeError(f"Файл не найден: {image}")
        return client.upload_image(image)

    def save_editor(_=None) -> None:
        nonlocal editing_index
        is_carousel = ed_type.value == "carousel"

        if is_carousel:
            if not current_slides:
                set_status("Добавьте хотя бы один слайд", ok=False)
                return
            if not any(sl.get("title", "").strip() for sl in current_slides):
                set_status("У хотя бы одного слайда должен быть заголовок", ok=False)
                return
            try:
                set_status("Загрузка картинок слайдов на сервер...")
                for sl in current_slides:
                    sl["image"] = upload_if_local(sl.get("image", ""))
            except Exception as e:
                set_status(f"Ошибка загрузки картинки слайда: {e}", ok=False)
                return
            refresh_slides_editor()
        else:
            if not ed_title.value.strip():
                set_status("Заголовок обязателен", ok=False)
                return
            needs_upload = ed_image.value.strip() and not ed_image.value.lower().startswith(("http://", "https://", "/"))
            if needs_upload:
                set_status("Загрузка картинки на сервер...")
            try:
                ed_image.value = upload_if_local(ed_image.value)
            except Exception as e:
                set_status(f"Ошибка загрузки картинки: {e}", ok=False)
                return

        item = {
            "id": (news[editing_index]["id"] if editing_index is not None else f"news_{uuid.uuid4().hex[:8]}"),
            "type": ed_type.value or "card",
            "title": ed_title.value.strip(),
            "description": ed_desc.value.strip(),
            "image": ed_image.value.strip(),
            "link": ed_link.value.strip(),
            "span": ed_span.value or "1x1",
            "date": ed_date.value.strip(),
            "slides": [dict(sl) for sl in current_slides] if is_carousel else [],
        }
        if editing_index is None:
            news.append(item)
        else:
            news[editing_index] = item
        clear_editor()
        refresh_list()
        set_status("Сохранено локально. Не забудьте «Опубликовать».", ok=True)

    def edit_item(idx: int) -> None:
        nonlocal editing_index
        editing_index = idx
        it = news[idx]
        is_carousel = it.get("type") == "carousel"
        editor_title.value = f"Редактирование: {(it.get('title') or 'прокрут')[:32]}"
        ed_type.value = "carousel" if is_carousel else "card"
        ed_title.value = it.get("title", "")
        ed_desc.value = it.get("description", "")
        ed_image.value = it.get("image", "")
        ed_link.value = it.get("link", "")
        ed_span.value = it.get("span", "1x1")
        ed_date.value = it.get("date", "")
        current_slides.clear()
        current_slides.extend(dict(sl) for sl in it.get("slides", []))
        refresh_slides_editor()
        on_type_change()
        page.update()

    def delete_item(idx: int) -> None:
        del news[idx]
        clear_editor()
        refresh_list()
        set_status("Удалено локально. Не забудьте «Опубликовать».", ok=True)

    def move_item(idx: int, delta: int) -> None:
        j = idx + delta
        if 0 <= j < len(news):
            news[idx], news[j] = news[j], news[idx]
            refresh_list()

    # ------------------------------------------------------------- список/сетка
    news_list = ft.ListView(expand=True, spacing=6)
    preview_grid = ft.Row(wrap=True, spacing=6, run_spacing=6)

    SPAN_COLORS = {
        "1x1": ft.Colors.BLUE_GREY_700,
        "2x1": ft.Colors.TEAL_700,
        "1x2": ft.Colors.INDIGO_700,
        "2x2": ft.Colors.GREEN_700,
    }

    def list_title(it: dict) -> str:
        if it.get("type") == "carousel":
            slides = it.get("slides", [])
            first = slides[0].get("title", "") if slides else ""
            return f"🎞 {first or '(без заголовка)'} · {len(slides)} слайд(ов)"
        return it.get("title", "")

    def refresh_list() -> None:
        news_list.controls.clear()
        for i, it in enumerate(news):
            is_carousel = it.get("type") == "carousel"
            news_list.controls.append(
                ft.Container(
                    bgcolor=ft.Colors.with_opacity(0.06, ft.Colors.WHITE),
                    border_radius=10,
                    padding=10,
                    content=ft.Row(
                        [
                            ft.Container(
                                content=ft.Text(it.get("span", "1x1"), size=11, color=ft.Colors.WHITE),
                                bgcolor=SPAN_COLORS.get(it.get("span", "1x1"), ft.Colors.BLUE_GREY_700),
                                border_radius=6,
                                padding=ft.Padding(left=8, right=8, top=3, bottom=3),
                            ),
                            ft.Column(
                                [
                                    ft.Text(list_title(it), size=13, weight=ft.FontWeight.BOLD),
                                    ft.Text(
                                        f"{'прокрут' if is_carousel else 'карточка'} · {it.get('date', '')}",
                                        size=10, color=ft.Colors.GREY,
                                    ),
                                ],
                                spacing=2,
                                expand=True,
                            ),
                            ft.IconButton(ft.Icons.ARROW_UPWARD, icon_size=16, on_click=lambda _, i=i: move_item(i, -1)),
                            ft.IconButton(ft.Icons.ARROW_DOWNWARD, icon_size=16, on_click=lambda _, i=i: move_item(i, 1)),
                            ft.IconButton(ft.Icons.EDIT, icon_size=16, on_click=lambda _, i=i: edit_item(i)),
                            ft.IconButton(
                                ft.Icons.DELETE, icon_size=16, icon_color=ft.Colors.RED_400,
                                on_click=lambda _, i=i: delete_item(i),
                            ),
                        ],
                        vertical_alignment=ft.CrossAxisAlignment.CENTER,
                    ),
                )
            )

        # Превью сетки лаунчера (4 колонки, как в NewsGrid.tsx)
        # Launcher grid preview (4 columns, mirrors NewsGrid.tsx)
        preview_grid.controls.clear()
        cell = 92
        gap = 6
        for it in news:
            span = it.get("span", "1x1")
            is_carousel = it.get("type") == "carousel"
            cols = 2 if span.startswith("2") else 1
            rows = 2 if span.endswith("2") else 1
            preview_grid.controls.append(
                ft.Container(
                    width=cell * cols + gap * (cols - 1),
                    height=cell * rows + gap * (rows - 1),
                    border_radius=8,
                    bgcolor=SPAN_COLORS.get(span, ft.Colors.BLUE_GREY_700),
                    padding=8,
                    content=ft.Column(
                        [
                            ft.Text(list_title(it), size=10, weight=ft.FontWeight.BOLD, max_lines=2),
                            ft.Text(
                                f"{span}{' · 🎞' if is_carousel else ''}",
                                size=9, color=ft.Colors.with_opacity(0.7, ft.Colors.WHITE),
                            ),
                        ],
                        alignment=ft.MainAxisAlignment.END,
                        spacing=2,
                    ),
                )
            )
        page.update()

    def nonlocal_news_replace(items: list[dict]) -> None:
        news.clear()
        news.extend(items)
        refresh_list()

    # ----------------------------------------------------------------- publish
    def do_publish(_=None) -> None:
        if not client.connected:
            set_status("Сначала подключитесь к серверу", ok=False)
            return
        try:
            set_status("Публикация...")
            client.publish_news(news)
            set_status(
                f"Опубликовано: {len(news)} новостей → {PUBLIC_BASE}news_v3.json", ok=True
            )
        except Exception as e:
            set_status(f"Ошибка публикации: {e}", ok=False)

    def do_reload(_=None) -> None:
        if not client.connected:
            set_status("Сначала подключитесь к серверу", ok=False)
            return
        nonlocal_news_replace(client.load_news())
        clear_editor()
        set_status(f"Загружено с сервера: {len(news)} новостей", ok=True)

    publish_btn = ft.ElevatedButton(
        "Опубликовать на сервер", icon=ft.Icons.CLOUD_UPLOAD,
        bgcolor=ft.Colors.GREEN_700, color=ft.Colors.WHITE, on_click=do_publish,
    )
    reload_btn = ft.ElevatedButton("Загрузить с сервера", icon=ft.Icons.REFRESH, on_click=do_reload)

    # ------------------------------------------------------------------ layout
    page.add(
        ft.Column(
            [
                ft.Row(
                    [
                        ft.Text("NoteBuns News Redactor", size=18, weight=ft.FontWeight.BOLD),
                        ft.Text("v3.0.1 · milkycloud", size=11, color=ft.Colors.GREY),
                        ft.Container(expand=True),
                        host_field,
                        user_field,
                        pass_field,
                        remember_cb,
                        connect_btn,
                    ],
                    vertical_alignment=ft.CrossAxisAlignment.CENTER,
                ),
                ft.Row([status_text, ft.Container(expand=True), reload_btn, publish_btn]),
                ft.Divider(height=1),
                ft.Row(
                    [
                        # Левая колонка: список + превью / Left: list + preview
                        ft.Column(
                            [
                                ft.Text("Новости (порядок = порядок в лаунчере)", size=12, color=ft.Colors.GREY),
                                ft.Container(news_list, expand=True),
                                ft.Text("Превью сетки лаунчера", size=12, color=ft.Colors.GREY),
                                ft.Container(preview_grid, height=210, padding=4),
                            ],
                            expand=3,
                            spacing=8,
                        ),
                        ft.VerticalDivider(width=1),
                        # Правая колонка: редактор / Right: editor
                        ft.Column(
                            [
                                ft.Row([editor_title, ft.Container(expand=True),
                                        ft.TextButton("Очистить", on_click=clear_editor)]),
                                ft.Row([ed_type, ed_span, ed_date]),
                                ft.Column(
                                    [card_fields, slides_editor],
                                    spacing=10,
                                    expand=True,
                                    scroll=ft.ScrollMode.AUTO,
                                ),
                                ft.Row(
                                    [
                                        ft.ElevatedButton(
                                            "Сохранить карточку", icon=ft.Icons.SAVE, on_click=save_editor,
                                        ),
                                    ]
                                ),
                                ft.Text(
                                    "Пустой список новостей на сервере => лаунчер автоматически "
                                    "покажет две дефолтные fallback-карточки. Тип «carousel» "
                                    "рендерится в лаунчере как горизонтальный прокрут слайдов.",
                                    size=11,
                                    color=ft.Colors.GREY,
                                ),
                            ],
                            expand=2,
                            spacing=10,
                        ),
                    ],
                    expand=True,
                ),
            ],
            expand=True,
            spacing=10,
        )
    )

    refresh_list()


def run() -> None:
    if hasattr(ft, "run"):
        ft.run(main)
    else:
        ft.app(target=main)


if __name__ == "__main__":
    run()
