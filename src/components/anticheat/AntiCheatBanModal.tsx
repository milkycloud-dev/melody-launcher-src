import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ShieldAlert } from "lucide-react";
import { Portal } from "../Portal";
import { useUiText } from "../../context/UiTextContext";

interface AntiCheatViolationEvent {
  username: string;
  file: string;
  reason: string;
}

export default function AntiCheatBanModal() {
  const { t } = useUiText();
  const [violation, setViolation] = useState<AntiCheatViolationEvent | null>(null);
  const [countdown, setCountdown] = useState<number>(30);

  useEffect(() => {
    const unlisten = listen<AntiCheatViolationEvent>("anticheat-violation", (e) => {
      setViolation(e.payload);
      setCountdown(30);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!violation) return;
    if (countdown <= 0) return;

    const timer = setInterval(() => {
      setCountdown((prev) => {
        if (prev <= 1) {
          clearInterval(timer);
          return 0;
        }
        return prev - 1;
      });
    }, 1000);

    return () => clearInterval(timer);
  }, [violation, countdown]);

  if (!violation) return null;

  return (
    <Portal>
      <div className="fixed z-[9999] inset-0 w-screen h-screen flex items-center justify-center bg-black/95 backdrop-blur-2xl p-4 overflow-hidden select-none">
        {/* Анимированный элемент красных плавающих частиц на фоне */}
        <div className="absolute inset-0 pointer-events-none overflow-hidden">
          {[...Array(25)].map((_, i) => (
            <div
              key={i}
              className="absolute rounded-full bg-red-600/40 blur-[1px] animate-pulse"
              style={{
                top: `${(i * 17) % 100}%`,
                left: `${(i * 23) % 100}%`,
                width: `${4 + (i % 6)}px`,
                height: `${4 + (i % 6)}px`,
                boxShadow: "0 0 12px rgba(239, 68, 68, 0.8)",
                animationDuration: `${1.5 + (i % 3)}s`,
                animationDelay: `${(i % 5) * 0.4}s`,
              }}
            />
          ))}
        </div>

        {/* Компактный лаконичный модальный контейнер */}
        <div className="relative z-10 w-full max-w-sm rounded-2xl bg-gradient-to-b from-red-950/90 via-[#160505]/95 to-black border-2 border-red-600/70 shadow-[0_0_80px_rgba(220,38,38,0.8)] text-center p-6 border-l-6 border-l-red-500">
          
          {/* Статичная иконка со свечением */}
          <div className="mx-auto mb-3 flex h-16 w-16 items-center justify-center rounded-2xl bg-red-600/20 border-2 border-red-500/80 shadow-[0_0_35px_rgba(239,68,68,0.9)]">
            <ShieldAlert size={36} className="text-red-500" />
          </div>

          {/* Лаконичный заголовок */}
          <h2 className="text-lg font-black uppercase tracking-wider text-red-500 mb-1 drop-shadow-[0_0_10px_rgba(239,68,68,0.8)]">
            {t("anticheat.title", "Модификация клиента запрещена")}
          </h2>

          <p className="text-xs text-red-300/80 font-medium mb-4">
            {t("anticheat.subtitle", "Обнаружен сторонний софт или кастомный файл")}
          </p>

          {/* Краткая карточка файла */}
          <div className="rounded-xl border border-red-500/30 bg-black/80 p-3 text-left mb-5 font-mono text-xs shadow-inner">
            <div className="flex justify-between items-center text-gray-400 text-[11px]">
              <span>{t("anticheat.file", "Файл:")}</span>
              <span className="text-red-400 font-bold truncate max-w-[200px]">{violation.file || t("anticheat.unknown", "сторонний софт")}</span>
            </div>
          </div>

          {/* Кнопка с таймером */}
          <button
            onClick={() => {
              if (countdown === 0) setViolation(null);
            }}
            disabled={countdown > 0}
            className={`w-full py-3 rounded-xl font-bold text-xs tracking-wider uppercase transition-all shadow-[0_0_25px_rgba(225,29,72,0.5)] ${
              countdown > 0
                ? "bg-red-950/60 border border-red-600/50 text-red-400 cursor-not-allowed opacity-80"
                : "bg-gradient-to-r from-red-600 to-rose-600 hover:from-red-500 hover:to-rose-500 text-white cursor-pointer shadow-[0_0_35px_rgba(239,68,68,0.8)] active:scale-[0.98]"
            }`}
          >
            {countdown > 0 ? (
              <span className="flex items-center justify-center gap-2">
                <span>{t("anticheat.wait", "Ознакомление")}</span>
                <span className="px-2 py-0.5 rounded-md bg-red-600 text-white font-mono text-xs">
                  {countdown}s
                </span>
              </span>
            ) : (
              t("anticheat.close", "Понятно (Закрыть)")
            )}
          </button>
        </div>
      </div>
    </Portal>
  );
}
