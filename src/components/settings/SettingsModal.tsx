// =============================================================================
// Модальное окно настроек / Settings Modal Component
// =============================================================================
// Позволяет пользователю изменить:
// Allows the user to change:
//   - Папку игры / Game directory
//   - Объём RAM / RAM amount
//   - Разрешение окна / Window resolution
//   - Полноэкранный режим / Fullscreen mode
//
// Сохраняет ТОЛЬКО UserConfig (6 полей) через save_config.
// Серверные настройки (links, bg, logo) НЕ затрагиваются.
// Saves ONLY UserConfig (6 fields) via save_config.
// Server settings (links, bg, logo) are NOT affected.
// =============================================================================

import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { homeDir, join } from "@tauri-apps/api/path";
import { X, Monitor, Cpu, FolderOpen } from "lucide-react";
import { IoMdSettings } from "react-icons/io";
import { Portal } from "../Portal";
import { toFriendlyError } from "../../utils/friendlyError";

// Тип пользовательского конфига (совпадает с Rust UserConfig)
// User config type (matches Rust UserConfig)
export interface UserConfig {
  username: string;
  memory_mb: number;
  // true = пользователь явно выбрал RAM слайдером (в т.ч. 4 GB)
  // true = user explicitly chose RAM via the slider (including 4 GB)
  memory_manual: boolean;
  width: number;
  height: number;
  game_dir: string | null;
  fullscreen: boolean;
}

interface Props {
  open: boolean;
  onClose: () => void;
}

// Пресеты разрешений / Resolution presets
const PRESETS = [
  { label: "1280×720", w: 1280, h: 720 },
  { label: "1366×768", w: 1366, h: 768 },
  { label: "1600×900", w: 1600, h: 900 },
  { label: "1920×1080", w: 1920, h: 1080 },
];

// Фиксированные значения RAM (MB): жёсткий пол 4096 — ниже нельзя ни
// автоматически, ни вручную; оптимально 6144-8192; авто-дефолт 5120 (< 16 GB
// системной RAM) или 6144 (>= 16 GB)
// Fixed RAM values (MB): hard floor 4096 — nothing lower, neither auto nor
// manual; optimal 6144-8192; auto-default 5120 (< 16 GB system RAM) or
// 6144 (>= 16 GB)
const ALL_RAM_MARKS = [4096, 5120, 6144, 8192, 10240, 12288];
const RAM_MIN = 4096;
const RAM_MAX = 12288;
const RAM_DEFAULT = 5120;
const RAM_OPTIMAL_MIN = 6144;
const RAM_OPTIMAL_MAX = 8192;

// Лимиты памяти от Rust (учитывают реальный объём RAM системы)
// Memory limits from Rust (aware of the actual system RAM)
type MemoryInfo = {
  min_mb: number;
  optimal_min_mb: number;
  optimal_max_mb: number;
  max_mb: number;
  default_mb: number;
  system_total_mb: number;
};

// Событие переноса игровой папки / Game folder relocation event
type RelocateEvent = {
  phase: string;
  progress: number;
  detail: string;
  done: boolean;
  error: string | null;
};

const DEFAULT_CONFIG: UserConfig = {
  username: "",
  memory_mb: RAM_DEFAULT,
  memory_manual: false,
  width: 1280,
  height: 720,
  game_dir: null,
  fullscreen: false,
};

/// Валидация и нормализация конфигурации на стороне клиента.
/// Client-side config validation and normalization.
function validateConfig(c: Partial<UserConfig>): UserConfig {
  return {
    username:
      typeof c.username === "string"
        ? c.username.slice(0, 16)
        : DEFAULT_CONFIG.username,
    memory_mb: Number.isFinite(c.memory_mb)
      ? Math.min(Math.max(Number(c.memory_mb), RAM_MIN), RAM_MAX)
      : DEFAULT_CONFIG.memory_mb,
    memory_manual: Boolean(c.memory_manual),
    width: Number.isFinite(c.width)
      ? Math.min(Math.max(Number(c.width), 800), 1920)
      : DEFAULT_CONFIG.width,
    height: Number.isFinite(c.height)
      ? Math.min(Math.max(Number(c.height), 600), 1080)
      : DEFAULT_CONFIG.height,
    game_dir: c.game_dir || null,
    fullscreen: Boolean(c.fullscreen),
  };
}

export default function SettingsModal({ open, onClose }: Props) {
  const [cfg, setCfg] = useState<UserConfig>(DEFAULT_CONFIG);
  const [saved, setSaved] = useState(false);
  const [defaultPath, setDefaultPath] = useState<string>("Загрузка пути...");
  // Текст ошибки для показа пользователю (перевод «сырых» ошибок Rust).
  // Error text to show the user (translation of raw Rust errors).
  const [errorText, setErrorText] = useState<string>("");
  const [memInfo, setMemInfo] = useState<MemoryInfo | null>(null);
  // Прогресс фонового переноса папки / Background folder relocation progress
  const [relocating, setRelocating] = useState<RelocateEvent | null>(null);

  useEffect(() => {
    if (open) {
      // Загрузка пользовательских настроек из Rust (UserConfig)
      // Load user settings from Rust (UserConfig)
      invoke<UserConfig>("get_config")
        .then((c) => setCfg(validateConfig(c)))
        .catch(() => setCfg(DEFAULT_CONFIG));

      // Лимиты RAM с учётом объёма памяти системы
      // RAM limits based on total system memory
      invoke<MemoryInfo>("get_memory_info")
        .then(setMemInfo)
        .catch(() => setMemInfo(null));

      // Получаем дефолтный путь для отображения / Get default path for display
      homeDir()
        .then((home) => join(home, ".NoteBuns"))
        .then((path) => setDefaultPath(path))
        .catch(() => setDefaultPath("~/.NoteBuns"));
    }
  }, [open]);

  // Подписка на события фонового переноса игровой папки.
  // Subscribe to background game-folder relocation events.
  useEffect(() => {
    const unlisten = listen<RelocateEvent>("relocate-status", (e) => {
      const ev = e.payload;
      if (ev.error) {
        setRelocating(null);
        setErrorText(toFriendlyError(ev.error));
        return;
      }
      if (ev.done) {
        // Перенос завершён: лаунчер уже работает из новой папки
        // Relocation done: the launcher already operates out of the new folder
        setRelocating(null);
        setCfg((prev) => ({ ...prev, game_dir: ev.detail || prev.game_dir }));
        return;
      }
      setRelocating(ev);
    });
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  function setField<K extends keyof UserConfig>(key: K, value: UserConfig[K]) {
    setCfg((prev) => {
      // Любое изменение RAM слайдером — явный ручной выбор (в т.ч. 4 GB).
      // Any RAM slider change is an explicit manual choice (including 4 GB).
      if (key === "memory_mb") {
        return { ...prev, memory_mb: value as number, memory_manual: true };
      }
      return { ...prev, [key]: value };
    });
  }

  // Смена папки игры: выбор через нативный диалог, затем НЕблокирующий
  // фоновый перенос (копирование -> верификация -> удаление старой папки).
  // Change the game folder: native dialog, then a NON-blocking background move
  // (copy -> integrity verification -> old folder deletion).
  async function handleSelectDirectory() {
    try {
      const selectedPath = await openDialog({
        directory: true,
        multiple: false,
        title: "Выберите папку для игры",
        defaultPath: cfg.game_dir || defaultPath,
      });

      if (selectedPath === null || typeof selectedPath !== "string") return;
      const current = cfg.game_dir || defaultPath;
      if (selectedPath === current) return;

      setErrorText("");
      setRelocating({
        phase: "scan",
        progress: 0,
        detail: "Подготовка переноса...",
        done: false,
        error: null,
      });
      // Фоновая команда: прогресс приходит событиями relocate-status
      // Background command: progress arrives via relocate-status events
      invoke("relocate_game_dir", { newDir: selectedPath }).catch((e) => {
        setRelocating(null);
        setErrorText(toFriendlyError(e));
      });
    } catch (e) {
      console.error(e);
      setErrorText(toFriendlyError(e));
    }
  }

  // Сохранение настроек. Отправляет ТОЛЬКО UserConfig (6 полей).
  // Save settings. Sends ONLY UserConfig (6 fields).
  // Серверные настройки в remote_settings.json НЕ затрагиваются.
  // Server settings in remote_settings.json are NOT affected.
  async function handleSave() {
    try {
      setErrorText("");
      const validCfg = validateConfig(cfg);
      setCfg(validCfg);

      await invoke("save_config", { config: validCfg });
      setSaved(true);
      setTimeout(() => {
        setSaved(false);
        onClose();
      }, 800);
    } catch (e) {
      console.error(e);
      // Раньше ошибка сохранения молча уходила в консоль — теперь показываем её пользователю.
      // Previously a save error silently went to the console — now we show it to the user.
      setErrorText(toFriendlyError(e));
    }
  }

  if (!open) return null;

  // Отсекаем отметки RAM, превышающие физическую память системы
  // Filter out RAM marks that exceed the physical system memory
  const ramMarks = ALL_RAM_MARKS.filter(
    (v) =>
      v <= RAM_MAX &&
      (!memInfo || memInfo.system_total_mb === 0 || v <= memInfo.system_total_mb),
  );
  const safeMarks = ramMarks.length > 0 ? ramMarks : ALL_RAM_MARKS;
  const currentIdx = (() => {
    const idx = safeMarks.indexOf(cfg.memory_mb);
    if (idx !== -1) return idx;
    // Ближайшая отметка к текущему значению / Closest mark to the current value
    let best = 0;
    for (let i = 1; i < safeMarks.length; i++) {
      if (
        Math.abs(safeMarks[i] - cfg.memory_mb) <
        Math.abs(safeMarks[best] - cfg.memory_mb)
      ) {
        best = i;
      }
    }
    return best;
  })();
  const ramPercent = (currentIdx / Math.max(1, safeMarks.length - 1)) * 100;
  const recommendedMb = memInfo?.default_mb ?? RAM_DEFAULT;
  const minMb = memInfo?.min_mb ?? RAM_MIN;
  const optimalMinMb = memInfo?.optimal_min_mb ?? RAM_OPTIMAL_MIN;
  const optimalMaxMb = memInfo?.optimal_max_mb ?? RAM_OPTIMAL_MAX;
  // 4096 MB — это абсолютный минимум лаунчера (ниже уйти нельзя), поэтому
  // предупреждение показывается всегда, когда выбран именно этот минимум.
  // 4096 MB is the launcher's absolute minimum (nothing lower is selectable),
  // so the warning is shown whenever exactly this minimum is selected.
  const isAtHardMinimum = cfg.memory_mb <= minMb;

  return (
    <Portal>
      <div
        className="fixed z-999 inset-0 w-screen flex items-center justify-center bg-black/60 backdrop-blur-sm"
        onClick={(e) => e.target === e.currentTarget && onClose()}
      >
        <div className="relative w-120 rounded-2xl bg-[#111111] border border-white/10 shadow-2xl overflow-hidden">
          <div className="flex items-center justify-between px-6 py-4 border-b border-white/10">
            <span className="text-white font-semibold text-base tracking-wide">
              Настройки
            </span>
            <button
              onClick={onClose}
              className="p-1 rounded-lg text-gray-400 hover:text-white hover:bg-white/10 transition-colors"
            >
              <X size={18} />
            </button>
          </div>

          <div className="px-6 py-5 flex flex-col gap-6">
            {/* Секция: Папка игры / Section: Game directory */}
            <section>
              <div className="flex items-center gap-2 mb-3 text-gray-400 text-xs uppercase tracking-widest">
                <FolderOpen size={13} />
                <span>Папка игры</span>
              </div>
              <div className="flex gap-2">
                <div
                  className="flex-1 bg-[#1a1a1a] rounded-xl px-4 py-2.5 border border-white/10 text-gray-400 text-sm truncate"
                  title={cfg.game_dir || defaultPath}
                >
                  {cfg.game_dir || defaultPath}
                </div>
                <button
                  onClick={handleSelectDirectory}
                  disabled={!!relocating}
                  className="px-4 py-2.5 rounded-xl bg-white/5 border border-white/10 text-white text-sm hover:bg-white/10 transition-colors whitespace-nowrap disabled:opacity-40 disabled:cursor-not-allowed"
                >
                  {relocating ? "Перенос..." : "Изменить"}
                </button>
              </div>

              {/* Прогресс фонового переноса: копия -> проверка -> удаление */}
              {/* Background move progress: copy -> verify -> delete */}
              {relocating && (
                <div className="mt-3 space-y-1.5">
                  <div className="flex justify-between items-center">
                    <p className="text-xs text-gray-400 line-clamp-1 pr-2">
                      {relocating.detail || "Перенос файлов..."}
                    </p>
                    <span className="text-xs text-[#4ade80] font-mono shrink-0">
                      {relocating.progress}%
                    </span>
                  </div>
                  <div className="h-1.5 w-full bg-white/10 rounded-full overflow-hidden relative">
                    <div
                      className="absolute inset-y-0 left-0 bg-gradient-to-r from-green-500/80 to-emerald-400 rounded-full transition-all duration-200 ease-out"
                      style={{ width: `${relocating.progress}%` }}
                    />
                  </div>
                  <p className="text-[10px] text-gray-600">
                    Не закрывайте лаунчер: файлы копируются и проверяются по SHA-256
                  </p>
                </div>
              )}
            </section>

            {/* Секция: Оперативная память / Section: RAM */}
            <section>
              <div className="flex items-center gap-2 mb-3 text-gray-400 text-xs uppercase tracking-widest">
                <Cpu size={13} />
                <span>Оперативная память</span>
              </div>

              <div className="flex items-center justify-between mb-2">
                <span className="text-white text-sm font-medium">
                  {cfg.memory_mb >= 1024
                    ? `${(cfg.memory_mb / 1024).toFixed(cfg.memory_mb % 1024 === 0 ? 0 : 1)} GB`
                    : `${cfg.memory_mb} MB`}
                </span>
                <span className="text-gray-500 text-xs">
                  {memInfo && memInfo.system_total_mb > 0
                    ? `В системе ${(memInfo.system_total_mb / 1024).toFixed(0)} GB · рекомендуется ${(recommendedMb / 1024).toFixed(0)} GB`
                    : `Рекомендуется ${(recommendedMb / 1024).toFixed(0)} GB`}
                </span>
              </div>

              <p className="text-[11px] text-gray-500 mb-2">
                Оптимально для модпака: {(optimalMinMb / 1024).toFixed(0)}–{(optimalMaxMb / 1024).toFixed(0)} GB
              </p>

              <input
                type="range"
                min={0}
                max={safeMarks.length - 1}
                step={1}
                value={currentIdx}
                onChange={(e) =>
                  setField("memory_mb", safeMarks[Number(e.target.value)])
                }
                className="w-full h-1.5 appearance-none rounded-full outline-none cursor-pointer
                [&::-webkit-slider-thumb]:appearance-none
                [&::-webkit-slider-thumb]:w-4
                [&::-webkit-slider-thumb]:h-4
                [&::-webkit-slider-thumb]:rounded-full
                [&::-webkit-slider-thumb]:bg-[#4ade80]
                [&::-webkit-slider-thumb]:cursor-pointer
                [&::-webkit-slider-thumb]:border-2
                [&::-webkit-slider-thumb]:border-black"
                style={{
                  background: `linear-gradient(to right, #4ade80 ${ramPercent}%, #2a2a2a ${ramPercent}%)`,
                }}
              />

              <div className="flex justify-between mt-2">
                {safeMarks.map((v) => (
                  <span
                    key={v}
                    onClick={() => setField("memory_mb", v)}
                    className={`text-[10px] cursor-pointer transition-colors ${
                      cfg.memory_mb === v
                        ? "text-[#4ade80]"
                        : "text-gray-600 hover:text-gray-400"
                    }`}
                  >
                    {v >= 1024 ? `${v % 1024 === 0 ? v / 1024 : (v / 1024).toFixed(1)}G` : `${v}`}
                  </span>
                ))}
              </div>

              {/* Жёсткое предупреждение на минимальном значении 4 GB */}
              {/* Hard warning at the 4 GB minimum */}
              {isAtHardMinimum && (
                <div className="mt-3 rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-xs text-red-300">
                  Памяти может быть недостаточно — игра может не загрузиться,
                  зависнуть или вылетать в мире.
                </div>
              )}
            </section>

            {/* Секция: Разрешение / Section: Resolution */}
            <section>
              <div className="flex items-center gap-2 mb-3 text-gray-400 text-xs uppercase tracking-widest">
                <Monitor size={13} />
                <span>Разрешение окна при запуске</span>
              </div>

              <div className="flex gap-2 mb-3 flex-wrap">
                {PRESETS.map((p) => (
                  <button
                    key={p.label}
                    onClick={() => {
                      setField("width", p.w);
                      setField("height", p.h);
                    }}
                    className={`px-3 py-1 rounded-lg text-xs transition-colors border ${
                      cfg.width === p.w && cfg.height === p.h
                        ? "bg-[#4ade80]/10 border-[#4ade80]/50 text-[#4ade80]"
                        : "border-white/10 text-gray-400 hover:border-white/20 hover:text-white"
                    }`}
                  >
                    {p.label}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-3">
                <div className="flex-1 relative">
                  <style>
                    {`
                      input[type="number"]::-webkit-inner-spin-button,
                      input[type="number"]::-webkit-outer-spin-button {
                        -webkit-appearance: none;
                        margin: 0;
                      }
                      input[type="number"] {
                        -moz-appearance: textfield;
                      }
                    `}
                  </style>
                  <input
                    type="number"
                    value={cfg.width}
                    onChange={(e) => setField("width", Number(e.target.value))}
                    className="w-full bg-[#1a1a1a] rounded-xl px-4 py-2.5 text-white text-sm outline-none border border-white/10 focus:border-white/30 transition-colors"
                  />
                  <span className="absolute z-999 right-3 top-1/2 -translate-y-1/2 text-gray-500 text-xs pointer-events-none">
                    W
                  </span>
                </div>
                <span className="text-gray-600 text-sm">×</span>
                <div className="flex-1 relative">
                  <input
                    type="number"
                    value={cfg.height}
                    onChange={(e) => setField("height", Number(e.target.value))}
                    className="w-full bg-[#1a1a1a] rounded-xl px-4 py-2.5 text-white text-sm outline-none border border-white/10 focus:border-white/30 transition-colors"
                  />
                  <span className="absolute z-999 right-3 top-1/2 -translate-y-1/2 text-gray-500 text-xs pointer-events-none">
                    H
                  </span>
                </div>
              </div>
            </section>

            {/* Секция: Дополнительно / Section: Additional */}
            <section>
              <div className="flex items-center gap-2 mb-3 text-gray-400 text-xs uppercase tracking-widest">
                <IoMdSettings size={13} className="text-gray-400" />
                <span>Дополнительно</span>
              </div>
              <div className="flex flex-col gap-3">
                <label className="flex items-center justify-between cursor-pointer">
                  <span className="text-sm text-gray-300">Полноэкранный режим</span>
                  <div className={`w-10 h-5 rounded-full p-0.5 transition-colors ${cfg.fullscreen ? "bg-[#4ade80]" : "bg-white/10"}`}>
                    <div className={`w-4 h-4 rounded-full bg-white transition-transform ${cfg.fullscreen ? "translate-x-5" : "translate-x-0"}`} />
                  </div>
                  <input
                    type="checkbox"
                    className="hidden"
                    checked={cfg.fullscreen}
                    onChange={(e) => setField("fullscreen", e.target.checked)}
                  />
                </label>
              </div>
            </section>
          </div>

          {/* Сообщение об ошибке (если есть) / Error message (if any) */}
          {errorText && (
            <div className="mx-6 mb-1 rounded-xl border border-red-500/30 bg-red-500/10 px-4 py-2.5 text-xs text-red-300 whitespace-pre-line">
              {errorText}
            </div>
          )}

          {/* Кнопки: Отмена / Сохранить / Buttons: Cancel / Save */}
          <div className="flex gap-3 px-6 py-4 border-t border-white/10">
            <button
              onClick={onClose}
              className="flex-1 py-2.5 rounded-xl text-sm text-gray-400 border border-white/10 hover:border-white/20 hover:text-white transition-colors"
            >
              Отмена
            </button>
            <button
              onClick={handleSave}
              disabled={saved}
              className={`flex-1 py-2.5 rounded-xl text-sm font-medium transition-all
              ${
                saved
                  ? "bg-[#4ade80]/20 text-[#4ade80] border border-[#4ade80]/30"
                  : "bg-[#4ade80] text-black hover:bg-[#22c55e] disabled:opacity-40 disabled:cursor-not-allowed"
              }`}
            >
              {saved ? "Сохранено ✓" : "Сохранить"}
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
}
