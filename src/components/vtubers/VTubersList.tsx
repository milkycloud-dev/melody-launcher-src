import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./VTubers.css";

const openLink = async (url: string) => {
  if (!url || url === "#") return;
  try {
    await invoke("open_url", { url });
  } catch {
    window.open(url, "_blank", "noopener,noreferrer");
  }
};

function TiltCard({ children, className, onClick }: { children: React.ReactNode; className?: string; onClick?: () => void }) {
  const cardRef = useRef<HTMLDivElement>(null);
  const [style, setStyle] = useState<React.CSSProperties>({});
  
  const handleMouseMove = (e: React.MouseEvent<HTMLDivElement>) => {
    if (!cardRef.current) return;
    const rect = cardRef.current.getBoundingClientRect();
    const x = e.clientX - rect.left;
    const y = e.clientY - rect.top;
    
    const centerX = rect.width / 2;
    const centerY = rect.height / 2;
    
    const rotateX = ((y - centerY) / centerY) * -3;
    const rotateY = ((x - centerX) / centerX) * 3;
    
    setStyle({
      transform: `perspective(1000px) rotateX(${rotateX}deg) rotateY(${rotateY}deg) scale3d(1.02, 1.02, 1.02)`,
      transition: "transform 0.15s ease-out",
    });
  };

  const handleMouseLeave = () => {
    setStyle({
      transform: "perspective(1000px) rotateX(0) rotateY(0) scale3d(1, 1, 1)",
      transition: "transform 0.5s cubic-bezier(0.25, 0.8, 0.25, 1)",
    });
  };

  return (
    <div
      ref={cardRef}
      className={`tilt-card ${className || ""}`}
      style={style}
      onMouseMove={handleMouseMove}
      onMouseLeave={handleMouseLeave}
      onClick={onClick}
    >
      {children}
    </div>
  );
}

export default function VTubersList() {
  const containerRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const observer = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("active");
            observer.unobserve(entry.target);
          }
        });
      },
      { threshold: 0.1 }
    );

    const cards = containerRef.current?.querySelectorAll(".reveal") || [];
    cards.forEach((el, i) => {
      (el as HTMLElement).style.transitionDelay = `${i * 0.15}s`;
      observer.observe(el);
    });

    return () => observer.disconnect();
  }, []);

  return (
    <div className="vtuber-grid" ref={containerRef}>
      {/* CinaMinnie Card */}
      <TiltCard
        onClick={() => openLink("https://www.twitch.tv/cinaminnie")}
        className="vtuber-card cinaminnie-theme glass reveal cursor-pointer"
      >
        <div className="card-content">
          <div className="vtuber-backdrop">
            <div className="animated-blob"></div>
          </div>
          <div className="vtuber-avatar">
            <img src="/images/cinaminnie_avatar.png" alt="cinaminnie" />
          </div>
          <h2 className="vtuber-name text-center">cinaminnie</h2>
          <div className="vtuber-role text-center">Пекущая булки</div>
          <div className="vtuber-chat">
            <div className="chat-message delay-1">⊹ ♡ ˖ Прииивеет, я Синамини!!!˖♡ ⊹</div>
            <div className="chat-message delay-2">Я синабоновая кошка!</div>
            <div className="chat-message delay-3">Я ооочень люблю выпечку (особенно с корицей) и бабл чай!</div>
            <div className="chat-message highlight-msg delay-4">
              Я стримлю в основном игры, но очень люблю болтать и вязать!
            </div>
            <div className="chat-message delay-5">Я играю как могу, (как супер профи) и у меня лапки!</div>
          </div>
          <div className="flex justify-center mt-4">
            <button className="twitch-btn">Смотреть на Twitch</button>
          </div>
        </div>
      </TiltCard>

      {/* Meowlody Note Card */}
      <TiltCard
        onClick={() => openLink("https://www.twitch.tv/meowlody_note")}
        className="vtuber-card meowlody-theme glass reveal cursor-pointer"
      >
        <div className="card-content">
          <div className="vtuber-backdrop">
            <div className="animated-blob"></div>
          </div>
          <div className="vtuber-avatar">
            <img src="/images/meowlody_note_avatar.png" alt="Meowlody Note" />
          </div>
          <h2 className="vtuber-name text-center">Meowlody Note</h2>
          <div className="vtuber-role text-center">Музыкальная Фея</div>
          <div className="vtuber-chat">
            <div className="chat-message m-delay-1">Привет! Меня зовут Мелоди Ноут!</div>
            <div className="chat-message m-delay-2">Ещё с детства я мечтала стать айдолом, но ни одна компания меня не приняла.</div>
            <div className="chat-message m-delay-3">Вынеся вердикт, что я никто иной, как самая настоящая посредственность.</div>
            <div className="chat-message highlight-msg m-delay-4">Думаете меня это остановило? Как бы ни так!!!!</div>
          </div>
          <div className="flex justify-center mt-4">
            <button className="twitch-btn">Смотреть на Twitch</button>
          </div>
        </div>
      </TiltCard>
    </div>
  );
}
