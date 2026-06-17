import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { ChevronLeft, ChevronRight } from "lucide-react";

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
    title: "Наши Втуберы в прямом эфире",
    description: "Обязательно загляните на трансляции к нашим замечательным стримерам, они играют прямо сейчас!",
    image_url: "/images/cinaminnie_background.png",
    link: "https://twitch.tv/meowlody_note",
  },
];

export default function Slider() {
  const [news, setNews] = useState<NewsItem[]>(FALLBACK_NEWS);
  const [currentIndex, setCurrentIndex] = useState(0);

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

  const openLink = async (url: string) => {
    if (!url || url === "#") return;
    try {
      await invoke("open_url", { url });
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
        <>
          <button
            onClick={prevSlide}
            className="absolute left-4 top-1/2 -translate-y-1/2 p-2 rounded-full bg-black/40 hover:bg-black/60 text-white backdrop-blur-sm transition-all opacity-0 group-hover:opacity-100"
          >
            <ChevronLeft size={24} />
          </button>
          <button
            onClick={nextSlide}
            className="absolute right-4 top-1/2 -translate-y-1/2 p-2 rounded-full bg-black/40 hover:bg-black/60 text-white backdrop-blur-sm transition-all opacity-0 group-hover:opacity-100"
          >
            <ChevronRight size={24} />
          </button>
        </>
      )}

      {/* Dots */}
      {news.length > 1 && (
        <div className="absolute bottom-4 right-6 flex gap-2">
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
