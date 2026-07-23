import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ShieldAlert, CheckCircle2 } from "lucide-react";
import { Portal } from "../Portal";

interface AntiCheatViolationEvent {
  username: string;
  file: string;
  reason: string;
}

export default function AntiCheatBanModal() {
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
      <div className="fixed z-[9999] inset-0 w-screen h-screen flex items-center justify-center bg-black/95 backdrop-blur-xl p-4">
        <div className="relative w-full max-w-md rounded-2xl bg-gradient-to-b from-red-950 via-[#180505] to-black border-2 border-red-600 shadow-[0_0_60px_rgba(220,38,38,0.7)] overflow-y-auto max-h-[90vh] text-center p-5 border-l-6 border-l-red-500">
          <div className="mx-auto mb-3 flex h-14 w-14 items-center justify-center rounded-full bg-red-600/20 border-2 border-red-500 shadow-[0_0_30px_rgba(239,68,68,0.9)] animate-pulse">
            <ShieldAlert size={32} className="text-red-500 animate-bounce" />
          </div>

          <h2 className="text-lg font-black uppercase tracking-widest text-red-500 mb-1 drop-shadow-[0_0_10px_rgba(239,68,68,0.8)]">
            🚨 ВНИМАНИЕ: НАРУШЕНИЕ БЕЗОПАСНОСТИ!
          </h2>
          <p className="text-[10px] font-bold uppercase text-red-400/90 tracking-wide mb-4">
            ОБНАРУЖЕН ЗАПРЕЩЕННЫЙ СОФТ ИЛИ КАСТОМНЫЙ РЕСУРСПАК
          </p>

          <div className="rounded-2xl border border-red-500/40 bg-black/80 p-4 text-left space-y-2 mb-4 font-mono text-xs shadow-inner">
            <div className="flex justify-between border-b border-red-900/50 pb-1.5">
              <span className="text-gray-400">Игрок:</span>
              <span className="text-white font-bold">{violation.username || "Игрок"}</span>
            </div>
            <div className="flex justify-between border-b border-red-900/50 pb-1.5">
              <span className="text-gray-400">Вредоносный файл:</span>
              <span className="text-red-400 font-bold truncate max-w-[280px]">{violation.file}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-gray-400">Причина:</span>
              <span className="text-amber-400 font-bold">{violation.reason}</span>
            </div>
          </div>

          <div className="rounded-xl border border-emerald-500/30 bg-emerald-950/20 p-3 mb-6 flex items-center gap-3 text-left">
            <CheckCircle2 size={24} className="text-emerald-400 shrink-0" />
            <p className="text-[11px] text-emerald-300 leading-snug">
              <b>Файл удален:</b> Запрещенная модификация автоматически очищена из папки игры. Вы сможете сразу перезапустить чистый клиент.
            </p>
          </div>

          <p className="text-xs text-gray-400 leading-relaxed mb-6">
            Использование X-Ray, чит-инжекторов и кастомных текстурпаков строго запрещено. Повторное нарушение влечет вечный БАН аккаунта и HWID оборудования.
          </p>

          <button
            onClick={() => {
              if (countdown === 0) setViolation(null);
            }}
            disabled={countdown > 0}
            className={`w-full py-4 rounded-xl font-bold text-sm tracking-wider uppercase transition-all shadow-[0_0_30px_rgba(225,29,72,0.5)] ${
              countdown > 0
                ? "bg-red-950/60 border border-red-600/50 text-red-400 cursor-not-allowed opacity-80"
                : "bg-gradient-to-r from-red-600 to-rose-600 hover:from-red-500 hover:to-rose-500 text-white cursor-pointer shadow-[0_0_40px_rgba(239,68,68,0.8)]"
            }`}
          >
            {countdown > 0 ? (
              <span className="flex items-center justify-center gap-2">
                <span>Ознакомление</span>
                <span className="px-2 py-0.5 rounded-md bg-red-600 text-white font-mono text-xs">
                  {countdown}s
                </span>
              </span>
            ) : (
              "Понятно (Закрыть и Перезайти)"
            )}
          </button>
        </div>
      </div>
    </Portal>
  );
}
