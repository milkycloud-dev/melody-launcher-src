// =============================================================================
// Компактный Minecraft-прогресс возле кнопки "Играть" / Compact Minecraft
// progress bar next to the "Play" button
// =============================================================================
// Небольшая сегментированная («чанковая») полоска в пиксельной эстетике
// Minecraft — статус, процент и текущий файл, без полноэкранного оверлея.
//
// A small chunked, pixel-style bar in the Minecraft aesthetic — status,
// percentage and the current file, without a fullscreen overlay.
// =============================================================================

type LaunchEvent = {
  status: string;
  progress: number;
  current_file?: string;
};

type Props = {
  event: LaunchEvent | null;
};

const SEGMENTS = 14;

export default function SidebarProgress({ event }: Props) {
  if (!event) return null;

  const pct = Math.min(100, Math.max(0, event.progress));
  const filled = Math.round((pct / 100) * SEGMENTS);

  return (
    <div className="px-1 pt-1 animate-fade-in select-none">
      <div className="flex justify-between items-center mb-1.5">
        <p className="text-xs text-gray-400 line-clamp-1 pr-2">
          {event.status}
        </p>
        <span className="text-xs text-green-400 font-mono shrink-0">
          {pct}%
        </span>
      </div>

      {/* Чанковая мини-полоса в стиле Minecraft / Minecraft-style mini chunk bar */}
      <div className="flex gap-[2px] p-[3px] rounded-sm bg-black/40 border border-white/5">
        {Array.from({ length: SEGMENTS }).map((_, i) => {
          const isFilled = i < filled;
          const isEdge = i === filled - 1;
          return (
            <div
              key={i}
              className="h-1.5 flex-1 rounded-[1px] transition-colors duration-150"
              style={
                isFilled
                  ? {
                      background: isEdge
                        ? "linear-gradient(180deg,#a7ff9e 0%,#55dd55 45%,#2f9e2f 100%)"
                        : "linear-gradient(180deg,#7dff6e 0%,#3ecf3e 45%,#1f7a1f 100%)",
                      boxShadow: "inset 0 1px 0 rgba(255,255,255,0.35)",
                    }
                  : { background: "#232323" }
              }
            />
          );
        })}
      </div>

      {event.current_file && (
        <p
          className="text-[10px] text-emerald-300/80 truncate mt-1 font-mono"
          title={event.current_file}
        >
          ⛏ {event.current_file}
        </p>
      )}
    </div>
  );
}
