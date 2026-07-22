// =============================================================================
// Компактный Minecraft-прогресс с анимациями, скоростью и подпрогрессом
// Dynamic Minecraft Progress Bar with Speed, Sub-progress and Particle Finish
// =============================================================================

type LaunchEvent = {
  status: string;
  progress: number;
  speed_mb_s?: number;
  downloaded_mb?: number;
  total_mb?: number;
  current_file?: string;
};

type Props = {
  event: LaunchEvent | null;
};

function simplifyStatus(rawStatus: string): string {
  if (!rawStatus) return "Загрузка...";
  const s = rawStatus.toLowerCase();

  if (s.includes("мод") || s.includes("mods") || s.includes("архив")) {
    return "Скачивание модов...";
  }
  if (s.includes("java") || s.includes("temurin") || s.includes("библиот") || s.includes("library")) {
    return "Скачивание библиотек...";
  }
  if (s.includes("дерев") || s.includes("сверк") || s.includes("проверк") || s.includes("sha")) {
    return "Проверка файлов...";
  }
  if (s.includes("игра") || s.includes("клиент") || s.includes("обновлен") || s.includes("http") || s.includes("/") || s.includes("\\") || s.includes(".jar") || s.includes(".png") || s.includes(".json")) {
    return "Загрузка ресурсов...";
  }
  if (s.includes("запуск") || s.includes("подготовк")) {
    return "Подготовка к запуску...";
  }
  return "Загрузка компонентов...";
}

function formatSpeed(mbps?: number): string | null {
  if (!mbps || mbps <= 0.01) return null;
  if (mbps >= 1.0) {
    return `${mbps.toFixed(1)} MB/s`;
  }
  return `${(mbps * 1024).toFixed(0)} KB/s`;
}

export default function SidebarProgress({ event }: Props) {
  const currentEvent = event || { status: "Подготовка запуска...", progress: 2 };
  const pct = Math.min(100, Math.max(0, currentEvent.progress));
  const cleanStatus = simplifyStatus(currentEvent.status);
  const speedStr = formatSpeed(currentEvent.speed_mb_s);

  // Форматирование прогресса объёма (если есть данные)
  const hasVolumeData =
    currentEvent.downloaded_mb !== undefined &&
    currentEvent.total_mb !== undefined &&
    currentEvent.total_mb > 0;

  const volumeStr = hasVolumeData
    ? `${currentEvent.downloaded_mb!.toFixed(1)} MB / ${currentEvent.total_mb!.toFixed(1)} MB`
    : null;

  return (
    <div className="relative px-0.5 pt-1 animate-fade-in select-none">
      {/* Заголовок с пиксельно-точным выравниванием над треком */}
      <div className="flex justify-between items-center mb-1.5 px-[2px] relative z-10">
        <p className="text-xs text-gray-200 font-semibold truncate tracking-wide leading-none">
          {cleanStatus}
        </p>
        <div className="flex items-center gap-2 shrink-0">
          {speedStr && (
            <span className="text-[10px] text-emerald-400 font-mono font-medium bg-emerald-950/60 px-1.5 py-0.5 rounded border border-emerald-500/30">
              🚀 {speedStr}
            </span>
          )}
          <span className="text-xs text-emerald-400 font-mono font-bold drop-shadow-[0_0_6px_rgba(52,211,153,0.5)]">
            {pct}%
          </span>
        </div>
      </div>

      {/* Основной прогресс-бар */}
      <div className="relative h-2.5 w-full rounded-full bg-black/80 border border-emerald-500/40 p-[2px] shadow-[0_0_15px_rgba(16,185,129,0.25)] overflow-hidden">
        <div
          className="h-full rounded-full bg-gradient-to-r from-emerald-600 via-emerald-400 to-green-300 transition-all duration-300 ease-out relative shadow-[0_0_12px_rgba(52,211,153,0.8)]"
          style={{ width: `${pct}%` }}
        >
          {/* Блик переливания */}
          <div className="absolute inset-0 bg-gradient-to-r from-transparent via-white/50 to-transparent opacity-60 animate-shimmer" />
          {/* Светящаяся точка на переднем фронте */}
          <div className="absolute right-0 top-1/2 -translate-y-1/2 translate-x-1/2 w-2 h-2 rounded-full bg-white shadow-[0_0_8px_#ffffff,0_0_14px_#4ade80]" />
        </div>
      </div>

      {/* Обобщенный безопасный подпрогресс (без разглашения имён файлов) */}
      {volumeStr && (
        <div className="flex justify-between items-center mt-1 px-[2px] text-[10px] text-gray-400 font-mono">
          <span>Загрузка пакета...</span>
          <span>{volumeStr}</span>
        </div>
      )}
    </div>
  );
}
