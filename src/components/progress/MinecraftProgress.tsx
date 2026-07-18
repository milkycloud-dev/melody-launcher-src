// =============================================================================
// Крупный прогресс-бар в стиле Minecraft / Large Minecraft-styled progress bar
// =============================================================================
// Полностью переработанный индикатор загрузки:
//   - крупная сегментированная («чанковая») полоса в пиксельной эстетике MC;
//   - чёткий процент, скорость в MB/s, ETA и имя текущего файла;
//   - показывается оверлеем внизу основной области при активной загрузке.
//
// A fully redesigned download indicator: a large chunked pixel-style bar in the
// Minecraft aesthetic with a clear percentage, MB/s speed, ETA and the current
// file name. Shown as an overlay at the bottom of the main area while loading.
// =============================================================================

import { useState, useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

type LaunchEvent = {
  status: string;
  progress: number;
  speed_mb_s?: number;
  eta_seconds?: number;
  downloaded_mb?: number;
  total_mb?: number;
  current_file?: string;
};

const SEGMENTS = 24;

function formatEta(seconds?: number): string {
  if (!seconds || seconds <= 0) return "";
  if (seconds < 60) return `~${seconds} сек`;
  const m = Math.floor(seconds / 60);
  const s = seconds % 60;
  return `~${m} мин ${s} сек`;
}

export default function MinecraftProgress() {
  const [event, setEvent] = useState<LaunchEvent | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const unProgress = listen<LaunchEvent>("launch-status", (e) => {
      setEvent(e.payload);
      setVisible(e.payload.progress < 100);
    });
    const unError = listen("launch-error", () => {
      setVisible(false);
      setEvent(null);
    });
    const unClosed = listen("game-closed", () => {
      setVisible(false);
      setEvent(null);
    });
    return () => {
      unProgress.then((f) => f());
      unError.then((f) => f());
      unClosed.then((f) => f());
    };
  }, []);

  if (!visible || !event) return null;

  const pct = Math.min(100, Math.max(0, event.progress));
  const filled = Math.round((pct / 100) * SEGMENTS);
  const speed = event.speed_mb_s;
  const hasVolume =
    typeof event.downloaded_mb === "number" &&
    typeof event.total_mb === "number" &&
    (event.total_mb ?? 0) > 0;

  return (
    <div className="absolute bottom-6 left-1/2 -translate-x-1/2 w-[min(92%,720px)] z-40 animate-fade-in select-none">
      {/* Панель в стиле инвентаря Minecraft / Minecraft inventory-style panel */}
      <div
        className="rounded-lg p-5 border-4"
        style={{
          background: "#2b2b2b",
          borderColor: "#1a1a1a",
          boxShadow:
            "inset 2px 2px 0 rgba(255,255,255,0.08), inset -2px -2px 0 rgba(0,0,0,0.5), 0 12px 40px rgba(0,0,0,0.6)",
          imageRendering: "pixelated",
        }}
      >
        {/* Статус + процент / Status + percentage */}
        <div className="flex items-end justify-between mb-3 gap-4">
          <div className="min-w-0">
            <p
              className="text-[13px] text-gray-200 truncate font-mono tracking-tight"
              style={{ textShadow: "2px 2px 0 #000" }}
            >
              {event.status}
            </p>
            {event.current_file && (
              <p
                className="text-[11px] text-emerald-300/90 truncate font-mono mt-0.5"
                style={{ textShadow: "1px 1px 0 #000" }}
                title={event.current_file}
              >
                ⛏ {event.current_file}
              </p>
            )}
          </div>
          <span
            className="text-3xl font-bold text-[#55ff55] font-mono shrink-0 leading-none"
            style={{ textShadow: "3px 3px 0 #103d10" }}
          >
            {pct}%
          </span>
        </div>

        {/* Чанковая полоса опыта / Chunked XP-style bar */}
        <div
          className="flex gap-[3px] p-[5px] rounded-sm"
          style={{
            background: "#0d0d0d",
            boxShadow:
              "inset 2px 2px 0 rgba(0,0,0,0.9), inset -1px -1px 0 rgba(255,255,255,0.06)",
          }}
        >
          {Array.from({ length: SEGMENTS }).map((_, i) => {
            const isFilled = i < filled;
            const isEdge = i === filled - 1;
            return (
              <div
                key={i}
                className="h-6 flex-1 transition-colors duration-150"
                style={
                  isFilled
                    ? {
                        background: isEdge
                          ? "linear-gradient(180deg,#a7ff9e 0%,#55dd55 45%,#2f9e2f 100%)"
                          : "linear-gradient(180deg,#7dff6e 0%,#3ecf3e 45%,#1f7a1f 100%)",
                        boxShadow:
                          "inset 1px 1px 0 rgba(255,255,255,0.45), inset -1px -1px 0 rgba(0,0,0,0.45)",
                      }
                    : {
                        background: "#1c1c1c",
                        boxShadow: "inset 1px 1px 0 rgba(0,0,0,0.8)",
                      }
                }
              />
            );
          })}
        </div>

        {/* Телеметрия: скорость / объём / ETA / Telemetry: speed / volume / ETA */}
        <div
          className="flex items-center justify-between mt-3 text-[11px] font-mono text-gray-400"
          style={{ textShadow: "1px 1px 0 #000" }}
        >
          <span className="text-[#ffff55]" style={{ textShadow: "1px 1px 0 #3d3d10" }}>
            {typeof speed === "number" && speed > 0 ? `▼ ${speed.toFixed(1)} MB/s` : "\u00A0"}
          </span>
          <span>
            {hasVolume
              ? `${event.downloaded_mb!.toFixed(0)} / ${event.total_mb!.toFixed(0)} MB`
              : "\u00A0"}
          </span>
          <span>{formatEta(event.eta_seconds)}</span>
        </div>
      </div>
    </div>
  );
}
