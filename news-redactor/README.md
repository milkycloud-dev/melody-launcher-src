# NoteBuns News Redactor v3

Desktop GUI (Flet, без Tkinter) для публикации и управления новостями лаунчера.

## Запуск

```bash
pip install -r requirements.txt
python news_redactor.py
```

## Как это работает

- Новости хранятся на сервере в `/cloud/news/news_v3.json` и раздаются по адресу
  `https://download.inflexus.world/cloud/news/news_v3.json`.
- Лаунчер v3.0.0 загружает этот файл при старте. Если файл отсутствует, пуст или
  сервер оффлайн — автоматически активируются две встроенные fallback-карточки.
- Каждая карточка имеет размер (span): `1x1`, `2x1`, `1x2`, `2x2` — лаунчер
  рендерит их в 4-колоночной сетке.
- Локальные картинки автоматически загружаются в `/cloud/news/images/` по SFTP,
  в карточку подставляется публичный URL.
- Публикация атомарна: `news_v3.json.tmp` → `rename`.

## Формат news_v3.json

```json
[
  {
    "id": "news_ab12cd34",
    "title": "Заголовок",
    "description": "Текст новости",
    "image": "https://download.inflexus.world/cloud/news/images/xxx.jpg",
    "link": "https://t.me/notebuns_minecraft",
    "span": "2x2",
    "date": "2026-07-18"
  }
]
```
