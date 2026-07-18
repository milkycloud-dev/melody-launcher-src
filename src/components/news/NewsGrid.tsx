// =============================================================================
// Сетка новостей V3 / V3 News Grid
// =============================================================================
// Новости загружаются динамически из /cloud/news/ через Rust-команду
// fetch_news (файл news_v3.json публикует Python-редактор новостей).
// Каждая карточка имеет размер (span): 1x1, 2x1 или 2x2 — сетка креативно
// заполняет пустое пространство лаунчера.
// Если папка новостей пуста или сервер оффлайн — автоматически активируются
// две дефолтные fallback-карточки (бывшие захардкоженные новости).
//
// News is fetched dynamically from /cloud/news/ via the fetch_news Rust command
// (news_v3.json is published by the Python news redactor). Each card has a span
// (1x1, 2x1, 2x2) so the grid creatively fills the launcher's empty space.
// When the news folder is empty or the server is offline, the two default
// fallback cards (the previously hardcoded news) activate automatically.
// =============================================================================

import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useRemoteConfig } from "../../context/RemoteConfigContext";

export interface NewsSlide {
  title: string;
  description: string;
  image: string;
  link: string;
}

export interface NewsItem {
  id: string;
  // "card" (по умолчанию) или "carousel" — горизонтальный прокрут из slides.
  // "card" (default) or "carousel" — a horizontal scroll built from slides.
  type?: "card" | "carousel";
  title: string;
  description: string;
  image: string;
  link: string;
  span: string;
  date?: string;
  slides?: NewsSlide[];
}

// Две дефолтные карточки — бывшие захардкоженные новости, теперь fallback.
// The two default cards — the previously hardcoded news, now fallbacks.
const FALLBACK_NEWS: NewsItem[] = [
  {
    id: "fb1",
    title: "Добро пожаловать в NoteBuns!",
    description:
      "Мы рады приветствовать вас на нашем новом сервере. Следите за обновлениями и приятной игры!",
    image: "/images/note.jpg",
    link: "https://t.me/inflexus",
    span: "2x2",
  },
  {
    id: "fb2",
    title: "Присоединяйтесь к Discord",
    description:
      "Общайтесь с другими игроками, находите команду и узнавайте новости первыми!",
    image: "/images/note.jpg",
    link: "https://discord.gg/KZhbk2UeQz",
    span: "2x1",
  },
];

// Карта span -> Tailwind классы сетки / span -> Tailwind grid classes map
function spanClasses(span: string): string {
  switch (span) {
    case "2x2":
      return "col-span-2 row-span-2";
    case "2x1":
      return "col-span-2 row-span-1";
    case "1x2":
      return "col-span-1 row-span-2";
    default:
      return "col-span-1 row-span-1";
  }
}

function NewsCard({ item, onOpen }: { item: NewsItem; onOpen: (url: string) => void }) {
  const big = item.span === "2x2";
  return (
    <button
      onClick={() => onOpen(item.link)}
      className={`relative overflow-hidden rounded-2xl border border-white/10 group text-left shadow-xl transition-transform hover:scale-[1.015] active:scale-[0.99] ${spanClasses(item.span)}`}
    >
      <div
        className="absolute inset-0 bg-cover bg-center transition-transform duration-700 group-hover:scale-105"
        style={{ backgroundImage: `url(${item.image || "/images/note.jpg"})` }}
      />
      <div className="absolute inset-0 bg-gradient-to-t from-[#0f1117]/95 via-[#0f1117]/40 to-transparent" />

      {item.date && (
        <span className="absolute top-3 right-3 px-2 py-0.5 rounded-md bg-black/50 backdrop-blur-sm text-[10px] text-gray-300 select-none">
          {item.date}
        </span>
      )}

      <div className="absolute bottom-0 left-0 w-full p-4 flex flex-col">
        <h3
          className={`font-bold text-white drop-shadow-lg leading-tight ${big ? "text-2xl mb-1.5" : "text-sm mb-1"}`}
        >
          {item.title}
        </h3>
        <p
          className={`text-gray-300 drop-shadow-md ${big ? "text-sm line-clamp-3" : "text-xs line-clamp-2"}`}
        >
          {item.description}
        </p>
      </div>
    </button>
  );
}

// Карточка-прокрут: горизонтальная лента слайдов со scroll-snap, занимает тот
// же span, что и обычная карточка.
// Carousel card: a horizontal scroll-snap strip of slides, occupying the same
// span as a regular card.
function NewsCarousel({
  item,
  onOpen,
}: {
  item: NewsItem;
  onOpen: (url: string) => void;
}) {
  const slides = item.slides && item.slides.length > 0 ? item.slides : [];
  const big = item.span === "2x2" || item.span === "1x2";
  if (slides.length === 0) return null;

  return (
    <div
      className={`relative rounded-2xl border border-white/10 shadow-xl overflow-hidden ${spanClasses(item.span)}`}
    >
      <div className="flex w-full h-full overflow-x-auto snap-x snap-mandatory scroll-smooth [&::-webkit-scrollbar]:h-1 [&::-webkit-scrollbar-thumb]:bg-white/20">
        {slides.map((slide, i) => (
          <button
            key={i}
            onClick={() => onOpen(slide.link)}
            className="relative shrink-0 w-full h-full snap-start text-left group"
          >
            <div
              className="absolute inset-0 bg-cover bg-center transition-transform duration-700 group-hover:scale-105"
              style={{ backgroundImage: `url(${slide.image || "/images/note.jpg"})` }}
            />
            <div className="absolute inset-0 bg-gradient-to-t from-[#0f1117]/95 via-[#0f1117]/40 to-transparent" />

            <div className="absolute bottom-0 left-0 w-full p-4 flex flex-col">
              <h3
                className={`font-bold text-white drop-shadow-lg leading-tight ${big ? "text-2xl mb-1.5" : "text-sm mb-1"}`}
              >
                {slide.title}
              </h3>
              <p
                className={`text-gray-300 drop-shadow-md ${big ? "text-sm line-clamp-3" : "text-xs line-clamp-2"}`}
              >
                {slide.description}
              </p>
            </div>
          </button>
        ))}
      </div>

      {/* Точки-индикаторы прокрута / Scroll indicator dots */}
      {slides.length > 1 && (
        <div className="absolute bottom-2 right-3 flex gap-1 pointer-events-none">
          {slides.map((_, i) => (
            <span key={i} className="w-1.5 h-1.5 rounded-full bg-white/60" />
          ))}
        </div>
      )}
    </div>
  );
}

export default function NewsGrid() {
  const [news, setNews] = useState<NewsItem[]>(FALLBACK_NEWS);
  const [isFallback, setIsFallback] = useState(true);
  const { config } = useRemoteConfig();

  useEffect(() => {
    invoke<NewsItem[]>("fetch_news")
      .then((data) => {
        if (Array.isArray(data) && data.length > 0) {
          setNews(
            data.map((n) => ({
              ...n,
              span: n.span || "1x1",
              image: n.image || "/images/note.jpg",
            })),
          );
          setIsFallback(false);
        }
      })
      .catch((err) => {
        console.warn("Новости недоступны, используем дефолтные карточки:", err);
      });
  }, []);

  // Fallback-карточка Discord подхватывает актуальную ссылку из remote config.
  // The Discord fallback card picks up the live link from the remote config.
  useEffect(() => {
    if (!isFallback) return;
    setNews((prev) =>
      prev.map((n) => {
        if (n.id === "fb2" && config.link_discord) {
          return { ...n, link: config.link_discord };
        }
        if (n.id === "fb1" && config.link_telegram) {
          return { ...n, link: config.link_telegram };
        }
        return n;
      }),
    );
  }, [isFallback, config.link_discord, config.link_telegram]);

  const openLink = async (url: string) => {
    if (!url || url === "#") return;
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  if (news.length === 0) return null;

  return (
    <div className="w-full">
      <div className="flex items-center justify-between mb-3 px-1">
        <p className="text-xs text-gray-500 uppercase tracking-widest select-none">
          Новости
        </p>
        {isFallback && (
          <span className="text-[10px] text-gray-600 select-none" title="Сервер новостей недоступен">
            оффлайн
          </span>
        )}
      </div>
      <div className="grid grid-cols-4 auto-rows-[128px] gap-4 pb-6">
        {news.map((item) =>
          item.type === "carousel" ? (
            <NewsCarousel key={item.id} item={item} onOpen={openLink} />
          ) : (
            <NewsCard key={item.id} item={item} onOpen={openLink} />
          ),
        )}
      </div>
    </div>
  );
}
