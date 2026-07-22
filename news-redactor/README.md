# NoteBuns News Redactor v3.0.1

Современное нативное десктопное GUI-приложение (CustomTkinter, тёмная тема) для публикации и управления новостями лаунчера.

## Запуск

```bash
pip install -r requirements.txt
python news_redactor.py
```

## Проверка без запуска GUI (Self-test)

```bash
python news_redactor.py --test
```

## Как это работает

- Новости хранятся на сервере в `/cloud/news/news_v3.json` и раздаются по адресу
  `https://download.inflexus.world/cloud/news/news_v3.json`.
- Лаунчер v3.0.x загружает этот файл при старте. Если файл отсутствует, пуст или
  сервер оффлайн — автоматически активируются две встроенные fallback-карточки.
- Каждая карточка имеет размер (span): `1x1`, `2x1`, `1x2`, `2x2` — лаунчер
  рендерит их в 4-колоночной сетке.
- Каждая карточка имеет тип (`type`):
  - `card` (по умолчанию) — обычная карточка с одним заголовком/описанием/картинкой/ссылкой;
  - `carousel` — горизонтальный прокрут (scroll-snap) из нескольких `slides`,
    занимает тот же `span` в сетке. У каждого слайда свои
    `title`/`description`/`image`/`link`.
- Локальные картинки (как у обычной карточки, так и у каждого слайда прокрута)
  автоматически загружаются в `/cloud/news/images/` по SFTP, в карточку
  подставляется публичный URL.
- Публикация атомарна: `news_v3.json.tmp` → `rename`.

## Формат news_v3.json

Обычная карточка:

```json
{
  "id": "news_ab12cd34",
  "type": "card",
  "title": "Заголовок",
  "description": "Текст новости",
  "image": "https://download.inflexus.world/cloud/news/images/xxx.jpg",
  "link": "https://t.me/notebuns_minecraft",
  "span": "2x2",
  "date": "2026-07-18"
}
```

Карточка-прокрут (карусель):

```json
{
  "id": "news_carousel_1",
  "type": "carousel",
  "span": "2x1",
  "date": "2026-07-18",
  "slides": [
    {
      "title": "Слайд 1",
      "description": "Описание первого слайда",
      "image": "https://download.inflexus.world/cloud/news/images/slide1.jpg",
      "link": "https://t.me/notebuns_minecraft"
    },
    {
      "title": "Слайд 2",
      "description": "Описание второго слайда",
      "image": "https://download.inflexus.world/cloud/news/images/slide2.jpg",
      "link": "https://discord.gg/KZhbk2UeQz"
    }
  ]
}
```

Записи без поля `type` считаются обычными карточками (`card`) — обратная
совместимость с новостями, опубликованными до v3.0.1, сохраняется полностью.
