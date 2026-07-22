// =============================================================================
// Полноэкранный модальный оверлей обслуживания и восстановления
// Full-Screen Maintenance & Recovery Overlay Component
// =============================================================================

import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Portal } from "../Portal";
import { FaCheckCircle, FaExclamationTriangle } from "react-icons/fa";
import { CgSpinner } from "react-icons/cg";

function cleanStatusText(raw: string): string {
  if (!raw) return "Загрузка ресурсов...";
  const s = raw.toLowerCase();
  if (s.includes("мод") || s.includes("mods") || s.includes("архив")) return "Загрузка компонентов и модов...";
  if (s.includes("java") || s.includes("temurin") || s.includes("библиот")) return "Загрузка системных библиотек...";
  if (s.includes("дерев") || s.includes("сверк") || s.includes("проверк")) return "Проверка целостности файлов...";
  if (s.includes("игра") || s.includes("клиент") || s.includes("http") || s.includes("/") || s.includes("\\")) return "Загрузка ресурсов сборки...";
  return "Подготовка конфигурации...";
}

type LaunchEvent = {
  status: string;
  progress: number;
  speed_mb_s?: number;
  eta_seconds?: number;
  downloaded_mb?: number;
  total_mb?: number;
  current_file?: string;
};

interface Props {
  mode: "verify" | "reset" | null;
  onClose: () => void;
}

export default function MaintenanceOverlay({ mode, onClose }: Props) {
  const [running, setRunning] = useState(true);
  const [statusText, setStatusText] = useState("Инициализация...");
  const [resultMsg, setResultMsg] = useState<string | null>(null);
  const [isError, setIsError] = useState(false);
  const [progressData, setProgressData] = useState<LaunchEvent | null>(null);

  useEffect(() => {
    if (!mode) return;

    let mounted = true;
    setRunning(true);
    setIsError(false);
    setResultMsg(null);
    setProgressData(null);

    // Подписка на события прогресса загрузки от Rust
    const unlistenPromise = listen<LaunchEvent>("launch-status", (e) => {
      if (!mounted || !e.payload) return;
      const data = e.payload;
      if (data.status) {
        setStatusText(cleanStatusText(data.status));
      }
      setProgressData((prev) => {
        const smoothPct = prev ? Math.max(prev.progress, data.progress) : data.progress;
        return {
          ...data,
          progress: smoothPct,
        };
      });
    });

    const executeAction = async () => {
      if (mode === "verify") {
        setStatusText("Сверка целостности файлов с сервером...");
        try {
          const res = await invoke<string>("force_verify_integrity");
          if (mounted) {
            setResultMsg(res);
            setRunning(false);
          }
        } catch (e) {
          if (mounted) {
            setIsError(true);
            setResultMsg(`Ошибка при проверке целостности: ${e}`);
            setRunning(false);
          }
        }
      } else if (mode === "reset") {
        setStatusText("Очистка папки игры и внутриигровых настроек...");
        try {
          const res = await invoke<string>("reset_game_data");
          if (mounted) {
            setResultMsg(res);
            setRunning(false);
          }
        } catch (e) {
          if (mounted) {
            setIsError(true);
            setResultMsg(`Ошибка при сбросе данных: ${e}`);
            setRunning(false);
          }
        }
      }
    };

    executeAction();

    return () => {
      mounted = false;
      unlistenPromise.then((unlisten) => unlisten());
    };
  }, [mode]);

  if (!mode) return null;

  const currentPct = progressData?.progress ?? (running ? 10 : 100);
  const dlMb = progressData?.downloaded_mb ?? 0;
  const totalMb = progressData?.total_mb ?? 0;
  const speed = progressData?.speed_mb_s ?? 0;
  const eta = progressData?.eta_seconds ?? 0;
  const fileName = progressData?.current_file || "";

  return (
    <Portal>
      <div className="fixed inset-0 z-[3000] w-screen h-screen flex flex-col items-center justify-center bg-black/90 backdrop-blur-2xl p-8 animate-fade-in select-none">
        <div className="w-[36rem] max-w-full rounded-3xl bg-[#141417] border border-emerald-500/30 p-8 shadow-[0_0_60px_rgba(16,185,129,0.25)] text-center flex flex-col items-center">
          
          {/* Динамический светящийся индикатор */}
          <div className="w-20 h-20 rounded-2xl bg-emerald-500/10 border border-emerald-500/30 flex items-center justify-center mb-6 shadow-[0_0_30px_rgba(16,185,129,0.3)] relative overflow-hidden">
            {running ? (
              <CgSpinner className="text-4xl text-emerald-400 animate-spin" />
            ) : isError ? (
              <FaExclamationTriangle className="text-4xl text-red-400" />
            ) : (
              <FaCheckCircle className="text-4xl text-emerald-400 animate-bounce" />
            )}
          </div>

          <h2 className="text-white font-extrabold text-2xl tracking-tight mb-2">
            {mode === "verify" ? "Проверка целостности" : "Сброс и переустановка"}
          </h2>

          <p className="text-gray-400 text-sm leading-relaxed mb-6 max-w-md">
            {running
              ? "Пожалуйста, подождите. Все операции полностью очищаются и загружаются с сервера."
              : isError
              ? "Произошла ошибка при выполнении операции."
              : "Сброс и переустановка файлов полностью завершены."}
          </p>

          {/* Карточка прогресса с реальным прогресс-баром и метриками */}
          <div className="w-full bg-black/60 rounded-2xl border border-white/10 p-5 mb-8 text-center shadow-inner">
            {running ? (
              <div className="flex flex-col gap-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-emerald-300 tracking-wide">
                    {statusText}
                  </span>
                  <span className="text-xs font-mono font-bold text-white bg-emerald-500/20 px-2 py-0.5 rounded-full border border-emerald-500/30">
                    {currentPct}%
                  </span>
                </div>

                {/* Анимированный стабильный прогресс-бар */}
                <div className="w-full h-2.5 rounded-full bg-white/10 overflow-hidden relative p-0.5">
                  <div
                    className="h-full bg-gradient-to-r from-emerald-500 via-green-400 to-emerald-300 rounded-full transition-all duration-300 shadow-[0_0_10px_rgba(16,185,129,0.5)]"
                    style={{ width: `${Math.min(100, Math.max(2, currentPct))}%` }}
                  />
                </div>

                {/* Доп. метрики если идёт скачивание */}
                {fileName && (
                  <div className="text-[11px] text-gray-400 font-mono truncate text-left mt-1">
                    📄 {fileName}
                  </div>
                )}

                {totalMb > 0 && (
                  <div className="flex items-center justify-between text-[11px] text-gray-400 font-mono pt-1 border-t border-white/5">
                    <span>
                      {dlMb.toFixed(1)} МБ / {totalMb.toFixed(1)} МБ
                    </span>
                    <span>
                      {speed > 0 ? `${speed.toFixed(2)} МБ/с` : "Загрузка..."}
                      {eta > 0 ? ` · ~${eta} сек` : ""}
                    </span>
                  </div>
                )}
              </div>
            ) : (
              <div className="flex flex-col items-center gap-2">
                <p className={`text-xs font-medium leading-relaxed ${isError ? "text-red-300" : "text-emerald-300"}`}>
                  {resultMsg}
                </p>
              </div>
            )}
          </div>

          {/* Кнопка закрытия доступна ПОСЛЕ завершения */}
          {!running && (
            <button
              onClick={onClose}
              className="w-full py-3.5 rounded-xl text-xs font-extrabold bg-emerald-500 hover:bg-emerald-400 text-black shadow-[0_0_20px_rgba(16,185,129,0.4)] transition-all cursor-pointer uppercase tracking-wider"
            >
              Понятно
            </button>
          )}

        </div>
      </div>
    </Portal>
  );
}
