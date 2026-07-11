import { useState, useEffect } from "react";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { useRemoteConfig } from "../../context/RemoteConfigContext";

interface NewsItem {
  id: string;
  title: string;
  description: string;
  image_url: string;
  link: string;
}

const FALLBACK_NEWS: NewsItem[] = [
  {
    id: "fb1",
    title: "Добро пожаловать в NoteBuns!",
    description: "Мы рады приветствовать вас на нашем новом сервере. Следите за обновлениями и приятной игры!",
    image_url: "/images/note.jpg",
    link: "https://t.me/inflexus",
  },
  {
    id: "fb2",
    title: "Присоединяйтесь к Discord",
    description: "Общайтесь с другими игроками, находите команду и узнавайте новости первыми!",
    image_url: "/images/note.jpg",
    link: "https://discord.gg/wH4Dz62fFD",
  },
];

export default function Slider() {
  const [news, setNews] = useState<NewsItem[]>(FALLBACK_NEWS);
  const [currentIndex, setCurrentIndex] = useState(0);
  const { config } = useRemoteConfig();

  useEffect(() => {
    fetch("https://notebuns.inflexus.world/news.json")
      .then((res) => res.json())
      .then((data) => {
        if (Array.isArray(data) && data.length > 0) {
          setNews(data);
        }
      })
      .catch((err) => console.error("Failed to load news, using fallback:", err));
  }, []);

  useEffect(() => {
    if (news.length <= 1) return;
    const interval = setInterval(() => {
      setCurrentIndex((prev) => (prev + 1) % news.length);
    }, 6000);
    return () => clearInterval(interval);
  }, [news.length]);

  useEffect(() => {
    // Ссылка для fallback-слайда берётся из общего контекста серверных настроек.
    // Обновляется автоматически, когда провайдер подтянет свежие данные.
    // The fallback slide link comes from the shared remote-config context.
    // It updates automatically once the provider fetches fresh data.
    const discord = config.link_discord;
    if (discord) {
      setNews((prev) => {
        const newNews = [...prev];
        const wIndex = newNews.findIndex((n) => n.id === "fb1");
        if (wIndex !== -1 && newNews[wIndex].link === "https://t.me/inflexus") {
          newNews[wIndex] = { ...newNews[wIndex], link: discord };
        }
        return newNews;
      });
    }
  }, [config.link_discord]);

  const openLink = async (url: string) => {
    if (!url || url === "#") return;
    try {
      const { openUrl } = await import("@tauri-apps/plugin-opener");
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  const nextSlide = () => setCurrentIndex((prev) => (prev + 1) % news.length);
  const prevSlide = () => setCurrentIndex((prev) => (prev - 1 + news.length) % news.length);

  if (news.length === 0) {
    return null;
  }

  const currentItem = news[currentIndex];

  return (
    <div className="relative w-full h-[280px] rounded-3xl overflow-hidden mb-8 group border border-white/10 shadow-2xl">
      {/* Background Image */}
      <div 
        className="absolute inset-0 bg-cover bg-center transition-all duration-700 transform group-hover:scale-105"
        style={{ backgroundImage: `url(${currentItem.image_url})` }}
      />
      
      {/* Gradient Overlay */}
      <div className="absolute inset-0 bg-gradient-to-t from-[#0f1117] via-[#0f1117]/60 to-transparent" />
      <div className="absolute inset-0 bg-gradient-to-r from-[#0f1117]/90 via-[#0f1117]/40 to-transparent" />

      {/* Content */}
      <div className="absolute bottom-0 left-0 w-full p-8 flex flex-col justify-end">
        <h2 className="text-3xl font-bold text-white mb-2 drop-shadow-lg max-w-2xl">
          {currentItem.title}
        </h2>
        <p className="text-gray-300 text-sm mb-5 max-w-xl line-clamp-2 drop-shadow-md">
          {currentItem.description}
        </p>
        <button
          onClick={() => openLink(currentItem.link)}
          className="w-max px-6 py-2.5 bg-white/10 hover:bg-white/20 border border-white/20 backdrop-blur-md rounded-xl text-white text-sm font-medium transition-all"
        >
          Подробнее
        </button>
      </div>

      {/* Arrows */}
      {news.length > 1 && (
        <div className="absolute bottom-3 right-6 flex items-center gap-2 opacity-0 group-hover:opacity-100 transition-opacity z-10">
          <button
            onClick={prevSlide}
            className="p-1.5 rounded-full bg-black/40 hover:bg-black/60 text-white backdrop-blur-sm transition-all"
          >
            <ChevronLeft size={20} />
          </button>
          <button
            onClick={nextSlide}
            className="p-1.5 rounded-full bg-black/40 hover:bg-black/60 text-white backdrop-blur-sm transition-all"
          >
            <ChevronRight size={20} />
          </button>
        </div>
      )}

      {/* Dots */}
      {news.length > 1 && (
        <div className="absolute bottom-4 left-8 flex gap-2 z-10">
          {news.map((_, idx) => (
            <button
              key={idx}
              onClick={() => setCurrentIndex(idx)}
              className={`h-1.5 rounded-full transition-all ${
                idx === currentIndex ? "w-6 bg-white" : "w-1.5 bg-white/40 hover:bg-white/60"
              }`}
            />
          ))}
        </div>
      )}
    </div>
  );
}
