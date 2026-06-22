import { openUrl } from "@tauri-apps/plugin-opener";

// Открывает внешние ссылки / Opens external links
function openLink(url: string) {
  openUrl(url).catch(console.error);
}

// Компонент плашки (чипа) Twitch-стримера
// Twitch streamer chip component
export function TwitchChip({
  login,
  label,
  avatarUrl,
  isLive,
  isLoading,
}: {
  login: string;
  label: string;
  avatarUrl: string;
  isLive: boolean;
  isLoading: boolean;
}) {
  return (
    <button
      onClick={() => openLink(`https://twitch.tv/${login}`)}
      className={`relative flex items-center gap-1.5 px-2.5 py-1 rounded-full border transition-all duration-300 cursor-pointer ${
        isLive 
          ? "bg-[#6441a5]/90 border-purple-400/50 shadow-[0_0_15px_rgba(100,65,165,0.6)] hover:bg-[#6441a5] hover:shadow-[0_0_20px_rgba(100,65,165,0.8)]" 
          : "bg-black/20 hover:bg-black/30 border-white/10"
      }`}
    >
      <img
        src={avatarUrl}
        alt={label}
        className="w-6 h-6 rounded-full object-cover relative z-10"
        onError={(e) => (e.currentTarget.style.display = "none")}
      />
      <span className="text-sm text-white font-medium relative z-10">{label}</span>
      
      {isLoading ? (
        <span className="text-[10px] text-gray-400 font-bold uppercase tracking-wider ml-1 relative z-10">...</span>
      ) : (
        <div className="relative flex items-center gap-1.5 ml-1 z-10">
          <span className={`text-[10px] mt-[1px] font-bold uppercase tracking-wider ${isLive ? 'text-green-400' : 'text-gray-500'}`}>
            {isLive ? 'Эфир' : 'Оффлайн'}
          </span>
          <div className="relative flex items-center justify-center w-2 h-2">
            {isLive && (
              <span className="absolute w-full h-full bg-green-400 rounded-full animate-ping opacity-75" />
            )}
            <span
              className={`relative w-1.5 h-1.5 rounded-full ${
                isLive ? "bg-green-400" : "bg-gray-500"
              }`}
            />
          </div>
        </div>
      )}
    </button>
  );
}
