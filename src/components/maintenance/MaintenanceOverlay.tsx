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
import { uiText, useUiText } from "../../context/UiTextContext";

function cleanStatusText(raw: string): string {
  if (!raw) return uiText("maintenance.stage.resources", "Загрузка ресурсов...");
  const s = raw.toLowerCase();
  if (s.includes("мод") || s.includes("mods") || s.includes("архив")) return uiText("maintenance.stage.mods", "Загрузка компонентов и модов...");
  if (s.includes("java") || s.includes("temurin") || s.includes("библиот")) return uiText("maintenance.stage.libraries", "Загрузка системных библиотек...");
  if (s.includes("дерев") || s.includes("сверк") || s.includes("проверк")) return uiText("maintenance.stage.verify", "Проверка целостности файлов...");
  if (s.includes("игра") || s.includes("клиент") || s.includes("http") || s.includes("/") || s.includes("\\")) return uiText("maintenance.stage.pack", "Загрузка ресурсов сборки...");
  return uiText("maintenance.stage.config", "Подготовка конфигурации...");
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

type IntegrityReport = {
  checked: number;
  restored: string[];
  removed: string[];
  archives: string[];
  java_reinstall: boolean;
};

function shortList(items: string[]): string {
  const names = items.map((p) => p.split("/").pop() || p);
  return names.length > 6
    ? uiText("maintenance.list_more", "{list} и ещё {more}", { list: names.slice(0, 6).join(", "), more: names.length - 6 })
    : names.join(", ");
}

export function describeReport(r: IntegrityReport): string {
  const parts = [uiText("verify.checked", "Проверено файлов: {count}.", { count: r.checked })];
  if (r.restored.length)
    parts.push(uiText("verify.restored", "Восстановлено {count}: {list}.", { count: r.restored.length, list: shortList(r.restored) }));
  if (r.removed.length)
    parts.push(uiText("verify.removed", "Удалено лишних: {count} ({list}).", { count: r.removed.length, list: shortList(r.removed) }));
  if (r.archives.length)
    parts.push(uiText("verify.archives", "Заново распакованы архивы: {list}.", { list: shortList(r.archives) }));
  if (r.java_reinstall)
    parts.push(uiText("verify.java", "Java повреждена и будет переустановлена при следующем запуске."));
  if (parts.length === 1) parts.push(uiText("verify.clean", "Всё совпадает с сервером, чинить нечего."));
  return parts.join(" ");
}

interface Props {
  mode: "verify" | "reset" | null;
  onClose: () => void;
}

export default function MaintenanceOverlay({ mode, onClose }: Props) {
  const { t } = useUiText();
  const [running, setRunning] = useState(true);
  const [statusText, setStatusText] = useState(() => uiText("maintenance.init", "Инициализация..."));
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
        setStatusText(t("maintenance.verifying", "Сверка целостности файлов с сервером..."));
        try {
          const res = await invoke<IntegrityReport>("force_verify_integrity");
          if (mounted) {
            setResultMsg(describeReport(res));
            setRunning(false);
          }
        } catch (e) {
          if (mounted) {
            setIsError(true);
            setResultMsg(t("maintenance.verify_error", "Ошибка при проверке целостности: {error}", { error: String(e) }));
            setRunning(false);
          }
        }
      } else if (mode === "reset") {
        setStatusText(t("maintenance.resetting", "Удаление файлов игры..."));
        try {
          const res = await invoke<string>("reset_game_data");
          if (mounted) {
            setResultMsg(res);
            setRunning(false);
          }
        } catch (e) {
          if (mounted) {
            setIsError(true);
            setResultMsg(t("maintenance.reset_error", "Ошибка при сбросе данных: {error}", { error: String(e) }));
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
        <div className="w-[36rem] max-w-full rounded-3xl bg-[#141417] border border-sky-500/30 p-8 shadow-[0_0_60px_rgba(14,165,233,0.25)] text-center flex flex-col items-center">
          
          {/* Динамический светящийся индикатор */}
          <div className="w-20 h-20 rounded-2xl bg-sky-500/10 border border-sky-500/30 flex items-center justify-center mb-6 shadow-[0_0_30px_rgba(14,165,233,0.3)] relative overflow-hidden">
            {running ? (
              <CgSpinner className="text-4xl text-sky-400 animate-spin" />
            ) : isError ? (
              <FaExclamationTriangle className="text-4xl text-red-400" />
            ) : (
              <FaCheckCircle className="text-4xl text-sky-400 animate-bounce" />
            )}
          </div>

          <h2 className="text-white font-extrabold text-2xl tracking-tight mb-2">
            {mode === "verify" ? t("maintenance.verify_title", "Проверка целостности") : t("maintenance.reset_title", "Сброс и переустановка")}
          </h2>

          <p className="text-gray-400 text-sm leading-relaxed mb-6 max-w-md">
            {running
              ? mode === "verify"
                ? t("maintenance.verify_running", "Сверяем каждый файл сборки с сервером. Это займёт пару минут.")
                : t("maintenance.reset_running", "Удаляем файлы игры и скачиваем сборку заново.")
              : isError
              ? t("maintenance.failed", "Операция не завершилась.")
              : mode === "verify"
              ? t("maintenance.verify_done", "Проверка закончена.")
              : t("maintenance.reset_done", "Файлы игры скачаны заново.")}
          </p>

          {/* Карточка прогресса с реальным прогресс-баром и метриками */}
          <div className="w-full bg-black/60 rounded-2xl border border-white/10 p-5 mb-8 text-center shadow-inner">
            {running ? (
              <div className="flex flex-col gap-3">
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold text-sky-300 tracking-wide">
                    {statusText}
                  </span>
                  <span className="text-xs font-mono font-bold text-white bg-sky-500/20 px-2 py-0.5 rounded-full border border-sky-500/30">
                    {currentPct}%
                  </span>
                </div>

                {/* Анимированный стабильный прогресс-бар */}
                <div className="w-full h-2.5 rounded-full bg-white/10 overflow-hidden relative p-0.5">
                  <div
                    className="h-full bg-gradient-to-r from-sky-500 via-sky-400 to-sky-300 rounded-full transition-all duration-300 shadow-[0_0_10px_rgba(14,165,233,0.5)]"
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
                      {t("maintenance.progress", "{done} МБ / {total} МБ", { done: dlMb.toFixed(1), total: totalMb.toFixed(1) })}
                    </span>
                    <span>
                      {speed > 0 ? t("maintenance.speed", "{speed} МБ/с", { speed: speed.toFixed(2) }) : t("common.loading", "Загрузка…")}
                      {eta > 0 ? ` · ${t("maintenance.eta", "~{eta} сек", { eta })}` : ""}
                    </span>
                  </div>
                )}
              </div>
            ) : (
              <div className="flex flex-col items-center gap-2">
                <p className={`text-xs font-medium leading-relaxed ${isError ? "text-red-300" : "text-sky-300"}`}>
                  {resultMsg}
                </p>
              </div>
            )}
          </div>

          {/* Кнопка закрытия доступна ПОСЛЕ завершения */}
          {!running && (
            <button
              onClick={onClose}
              className="w-full py-3.5 rounded-xl text-xs font-extrabold bg-sky-500 hover:bg-sky-400 text-black shadow-[0_0_20px_rgba(14,165,233,0.4)] transition-all cursor-pointer uppercase tracking-wider"
            >
              {t("common.ok", "Понятно")}
            </button>
          )}

        </div>
      </div>
    </Portal>
  );
}
