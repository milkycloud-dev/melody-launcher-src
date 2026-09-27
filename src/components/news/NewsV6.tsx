import { useCallback, useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { NewsDeck } from "../../design/ds";
import { openExternalSafely } from "../../utils/safeOpen";
import NewsFullModal, { type NewsFull } from "./NewsFullModal";
import { useUiText } from "../../context/UiTextContext";
import { useLive } from "../../context/LiveContext";
import { readTimings } from "../../live/schema";

export type NewsCard = {
  id: string;
  kind: string;
  title: string;
  text: string;
  image: string;
  link: string;
  date: string;
  tag: string;
};

export type NewsV6Data = {
  version: number;
  updated: string;
  updated_by: string;
  cards: NewsCard[];
};


export const EMPTY_NEWS: NewsV6Data = {
  version: 6,
  updated: "",
  updated_by: "",
  cards: [],
};

export const blankCard = (): NewsCard => ({
  id: `card-${Date.now().toString(36)}`,
  kind: "wide",
  title: "",
  text: "",
  image: "",
  link: "",
  date: new Date().toISOString().slice(0, 10),
  tag: "",
});

type Slide = {
  title: string;
  description: string;
  image: string;
  date: string;
  tag: string;
  link: string;
  shape: "wide" | "square";
};

export const buildPages = (cards: NewsCard[]): (Slide | Slide[])[] => {
  const pages: (Slide | Slide[])[] = [];
  let square: Slide[] = [];

  const toSlide = (c: NewsCard): Slide => ({
    title: c.title,
    description: c.text,
    image: c.image,
    date: c.date,
    tag: c.tag,
    link: c.link,
    shape: c.kind === "square" ? "square" : "wide",
  });

  const flushSquares = () => {
    while (square.length) {
      pages.push(square.splice(0, 2));
    }
  };

  for (const card of cards) {
    if (card.kind === "square") {
      square.push(toSlide(card));
      if (square.length === 2) {
        pages.push(square);
        square = [];
      }
    } else {
      flushSquares();
      pages.push(toSlide(card));
    }
  }
  flushSquares();
  return pages;
};

export const useNewsV6 = () => {
  const { mirrors } = useUiText();
  const timings = readTimings(useLive());
  const [news, setNews] = useState<NewsV6Data>(EMPTY_NEWS);
  const [loading, setLoading] = useState(true);

  const reload = useCallback(() => {
    setLoading(true);
    invoke<NewsV6Data>("fetch_news_v6", { mirrors: mirrors("news") })
      .then((v) => setNews(v && Array.isArray(v.cards) ? v : EMPTY_NEWS))
      .catch(() => setNews(EMPTY_NEWS))
      .finally(() => setLoading(false));
  }, [mirrors]);

  useEffect(() => {
    reload();
    const id = setInterval(reload, timings.newsRefreshSec * 1000);
    const onFocus = () => reload();
    window.addEventListener("focus", onFocus);
    return () => {
      clearInterval(id);
      window.removeEventListener("focus", onFocus);
    };
  }, [reload, timings.newsRefreshSec]);

  return { news, loading, reload };
};

const NewsV6 = () => {
  const { news, loading } = useNewsV6();
  const { t } = useUiText();
  const slideSec = readTimings(useLive()).newsSlideSec;
  const pages = useMemo(() => buildPages(news.cards), [news.cards]);
  const [full, setFull] = useState<NewsFull | null>(null);

  if (!loading && pages.length === 0) {
    return (
      <div className="flex-1 grid place-items-center text-sm text-gray-500">
        {t("news.empty", "Новостей пока нет")}
      </div>
    );
  }

  return (
    <>
      <NewsDeck
        pages={pages}
        height="fill"
        interval={slideSec * 1000}
        onOpen={(item: Slide) => {
          if (!item) return;
          // Ссылка есть — уходим по ней, её и ждут. Ссылки нет — карточка всё
          // равно должна открываться: текст в ней обрезан, и прочитать его
          // целиком иначе негде.
          if (item.link) {
            openExternalSafely(item.link);
            return;
          }
          setFull({
            title: item.title,
            description: item.description,
            image: item.image,
            date: item.date,
            tag: item.tag,
            link: "",
          });
        }}
      />
      <NewsFullModal news={full} onClose={() => setFull(null)} />
    </>
  );
};

export default NewsV6;
