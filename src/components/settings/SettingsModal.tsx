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

import { useState, useEffect, useRef } from "react";

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { homeDir, join } from "@tauri-apps/api/path";
import { X, Monitor, Cpu, FolderOpen } from "lucide-react";
import { IoMdSettings } from "react-icons/io";
import { Portal } from "../Portal";
import { useLaunch } from "../../context/LaunchContext";
import { uiText, useUiText } from "../../context/UiTextContext";
import { toFriendlyError } from "../../utils/friendlyError";
import MaintenanceOverlay from "../maintenance/MaintenanceOverlay";
import { useLive } from "../../context/LiveContext";
import { readHiddenSettings, readMemoryUi } from "../../live/schema";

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
  send_crash_reports?: boolean;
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

// Фиксированные значения RAM (MB): жёсткий пол 4096, ниже нельзя ни
// автоматически, ни вручную; оптимально 6144-8192; авто-дефолт 5120 (< 16 GB
// системной RAM) или 6144 (>= 16 GB)
// Fixed RAM values (MB): hard floor 4096, nothing lower, neither auto nor
// manual; optimal 6144-8192; auto-default 5120 (< 16 GB system RAM) or
// 6144 (>= 16 GB)
const APP_VERSION = __APP_VERSION__;
const RAM_MIN = 1024;
const RAM_MAX = 65536;
const RAM_DEFAULT = 5120;


type WhitelistStatus = {
  state: string;
  reason: string;
  expires: number;
  nicknames: number;
  packs: number;
};

type ResetInfo = { dir: string; root: boolean; entries: string[]; foreign: number };

const PLAYER_DATA: Record<string, [string, string]> = {
  saves: ["reset.data.saves", "одиночные миры"],
  screenshots: ["reset.data.screenshots", "скриншоты"],
  schematics: ["reset.data.schematics", "схемы"],
  xaero: ["reset.data.xaero", "карты Xaero"],
  journeymap: ["reset.data.journeymap", "карты JourneyMap"],
};

function playerDataName(entry: string): string {
  const known = PLAYER_DATA[entry.toLowerCase()];
  return known ? uiText(known[0], known[1]) : "";
}

function whitelistLine(w: WhitelistStatus | null): string {
  if (!w || w.state === "unknown") return uiText("whitelist.unknown", "Вайтлист античита проверяется при запуске игры.");
  const until = w.expires ? new Date(w.expires * 1000).toLocaleDateString("ru-RU") : "";
  if (w.state === "ok") {
    return until
      ? uiText("whitelist.ok_until", "Вайтлист античита принят, действует до {until}.", { until })
      : uiText("whitelist.ok", "Вайтлист античита принят.");
  }
  if (w.state === "cached") {
    return uiText("whitelist.cached", "Вайтлист взят из сохранённой копии: свежий не получен ({reason}).", { reason: w.reason });
  }
  return uiText("whitelist.refused", "Вайтлист не принят, причина: {reason}. Античит работает в строгом режиме.", { reason: w.reason });
}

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
  const { reloadConfig } = useLaunch();
  const { t } = useUiText();
  const liveNow = useLive();
  const hidden = readHiddenSettings(liveNow);
  const memoryUi = readMemoryUi(liveNow);
  const [whitelist, setWhitelist] = useState<WhitelistStatus | null>(null);
  const [resetInfo, setResetInfo] = useState<ResetInfo | null>(null);
  const [cfg, setCfg] = useState<UserConfig>(DEFAULT_CONFIG);
  const [saved, setSaved] = useState(false);
  const [defaultPath, setDefaultPath] = useState<string>(() => uiText("settings.path_loading", "Загрузка пути..."));
  // Текст ошибки для показа пользователю (перевод «сырых» ошибок Rust).
  // Error text to show the user (translation of raw Rust errors).
  const [errorText, setErrorText] = useState<string>("");
  const [memInfo, setMemInfo] = useState<MemoryInfo | null>(null);
  const [showRamConfirmModal, setShowRamConfirmModal] = useState(false);
  const [relocating, setRelocating] = useState<RelocateEvent | null>(null);
  const [showResetModal, setShowResetModal] = useState(false);
  /** Результат создания ярлыка, показывается под кнопкой.
   *  Result of creating the shortcut, shown under the button. */
  const [shortcutDone, setShortcutDone] = useState("");
  const [maintenanceMode, setMaintenanceMode] = useState<"verify" | "reset" | null>(null);
  const [unlocked35GB, setUnlocked35GB] = useState(false);
  const clickCount4GB = useRef(0);

  function handle4GBClick() {
    setField("memory_mb", memoryUi.steps[0]);
    clickCount4GB.current += 1;
    if (memoryUi.secretClicks > 0 && clickCount4GB.current >= memoryUi.secretClicks) {
      setUnlocked35GB(true);
      setField("memory_mb", memoryUi.secretSteps[0]);
    }
  }



  useEffect(() => {
    if (!open) return;
    invoke<WhitelistStatus>("whitelist_status").then(setWhitelist).catch(() => setWhitelist(null));
  }, [open, maintenanceMode]);

  useEffect(() => {
    if (!showResetModal) return;
    setResetInfo(null);
    invoke<ResetInfo>("describe_reset").then(setResetInfo).catch(() => setResetInfo(null));
  }, [showResetModal]);

  useEffect(() => {
    if (open) {
      // Загрузка пользовательских настроек из Rust (UserConfig)
      // Load user settings from Rust (UserConfig)
      invoke<UserConfig>("get_config")
        .then((c) => {
          const validated = validateConfig(c);
          setCfg(validated);
          if (validated.memory_mb < memoryUi.steps[0]) {
            setUnlocked35GB(true);
          }
        })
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
      // Любое изменение RAM слайдером считается явным ручным выбором (в т.ч. 4 GB).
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
        title: t("settings.pick_folder", "Выберите папку для игры"),
        defaultPath: cfg.game_dir || defaultPath,
      });

      if (selectedPath === null || typeof selectedPath !== "string") return;
      const current = cfg.game_dir || defaultPath;
      if (selectedPath === current) return;

      setErrorText("");
      setRelocating({
        phase: "scan",
        progress: 0,
        detail: t("settings.move_preparing", "Подготовка переноса..."),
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
  async function doActualSave() {
    try {
      setErrorText("");
      const validCfg = validateConfig(cfg);
      setCfg(validCfg);

      await invoke("save_config", { config: validCfg });
      reloadConfig();
      setSaved(true);
      setTimeout(() => {
        setSaved(false);
        onClose();
      }, 800);
    } catch (e) {
      console.error(e);
      setErrorText(toFriendlyError(e));
    }
  }

  function handleSave() {
    if (cfg.memory_mb < memoryUi.criticalBelow) {
      setShowRamConfirmModal(true);
      return;
    }
    doActualSave();
  }

  if (!open) return null;

  const isCriticalRAM = cfg.memory_mb < memoryUi.criticalBelow;


  const ramSteps = unlocked35GB ? memoryUi.secretSteps : memoryUi.steps;
  const defaultStep = Math.max(0, ramSteps.indexOf(memoryUi.criticalBelow));

  const currentStepIdx = ramSteps.indexOf(cfg.memory_mb);
  const activeStepIdx = currentStepIdx !== -1 ? currentStepIdx : defaultStep;
  const ramPercent = Math.min(100, Math.max(0, (activeStepIdx / (ramSteps.length - 1)) * 100));

  return (
    <Portal>
      <div
        className="fixed z-999 inset-0 w-screen flex items-center justify-center p-5 bg-black/60 backdrop-blur-2xl"
        onClick={(e) => e.target === e.currentTarget && onClose()}
      >
        <div
          className="relative w-[32.5rem] max-h-full flex flex-col rounded-3xl overflow-hidden"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: "1px solid var(--glass-hairline)",
            boxShadow: "0 24px 64px rgba(0,0,0,.60), inset 0 1px 0 rgba(255,255,255,.20)",
          }}
        >
          <div className="flex items-center justify-between px-6 py-4 border-b border-white/[.06]">
            <span className="text-white font-bold text-[15px] tracking-tight">
              {t("settings.title", "Настройки")}
            </span>
            <button
              onClick={onClose}
              className="w-7 h-7 grid place-items-center rounded-[11px] bg-white/5 border border-white/10 text-gray-300 hover:text-white hover:bg-white/12 transition-colors cursor-pointer"
            >
              <X size={15} />
            </button>
          </div>

          <div className="px-6 py-5 flex flex-col gap-6 flex-1 min-h-0 overflow-y-auto pr-4 custom-scrollbar">

            <section hidden={hidden.has("folder")}>
              <div className="flex items-center gap-2 mb-3 text-gray-200 text-[11px] font-semibold uppercase tracking-[.08em]">
                <FolderOpen size={13} />
                <span>{t("settings.game_dir", "Папка игры")}</span>
              </div>
              <div className="flex gap-2">
                <div
                  className="flex-1 rounded-2xl px-4 py-2.5 bg-black/30 border border-white/[.06] text-gray-300 text-[12px] truncate"
                  title={cfg.game_dir || defaultPath}
                >
                  {cfg.game_dir || defaultPath}
                </div>
                <button
                  onClick={handleSelectDirectory}
                  disabled={!!relocating}
                  className="px-3.5 h-[38px] rounded-2xl bg-white/[.07] border border-white/10 text-white text-[13px] hover:bg-white/[.13] transition-colors whitespace-nowrap cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
                >
                  {relocating ? t("settings.moving", "Перенос...") : t("settings.change", "Изменить")}
                </button>
              </div>

              {/* Прогресс фонового переноса */}
              {relocating && (
                <div className="mt-3 space-y-1.5">
                  <div className="flex justify-between items-center">
                    <p className="text-xs text-gray-300 line-clamp-1 pr-2">
                      {relocating.detail || t("settings.moving_files", "Перенос файлов...")}
                    </p>
                    <span className="text-xs text-[#38bdf8] font-mono shrink-0">
                      {relocating.progress}%
                    </span>
                  </div>
                  <div className="h-1.5 w-full bg-white/10 rounded-full overflow-hidden relative">
                    <div
                      className="absolute inset-y-0 left-0 bg-gradient-to-r from-sky-500/80 to-sky-400 rounded-full transition-all duration-200 ease-out"
                      style={{ width: `${relocating.progress}%` }}
                    />
                  </div>
                  <p className="text-[10px] text-gray-300">
                    {t("settings.moving_hint", "Не закрывайте лаунчер: файлы копируются и проверяются по SHA-256")}
                  </p>
                </div>
              )}
            </section>

            <section hidden={hidden.has("memory")}>
              <div className="flex items-center gap-2 mb-3 text-gray-200 text-[11px] font-semibold uppercase tracking-[.08em]">
                <Cpu size={13} />
                <span>{t("settings.memory", "Оперативная память")}</span>
              </div>

              <div className="flex items-center justify-between mb-3">
                <div className="flex items-center gap-2">
                  <span className={`text-sm font-bold transition-colors ${isCriticalRAM ? "text-red-400 animate-pulse" : "text-white"}`}>
                    {cfg.memory_mb >= 1024
                      ? `${(cfg.memory_mb / 1024).toFixed(cfg.memory_mb % 1024 === 0 ? 0 : 1)} GB`
                      : `${cfg.memory_mb} MB`}
                  </span>
                </div>
                <span className="text-gray-200 text-xs">
                  {memInfo && memInfo.system_total_mb > 0
                    ? t("settings.memory_system", "В системе {total} GB · рекомендуется {recommended} GB", { total: (memInfo.system_total_mb / 1024).toFixed(0), recommended: memoryUi.recommendedGb })
                    : t("settings.memory_recommended", "Рекомендуется {recommended} GB", { recommended: memoryUi.recommendedGb })}
                </span>
              </div>

              <input
                type="range"
                min={0}
                max={ramSteps.length - 1}
                step={1}
                value={activeStepIdx}
                onChange={(e) => {
                  const idx = Number(e.target.value);
                  const selected = ramSteps[idx] || ramSteps[defaultStep];
                  setField("memory_mb", selected);
                }}
                className={`w-full h-1.5 appearance-none rounded-full outline-none cursor-pointer
                [&::-webkit-slider-thumb]:appearance-none
                [&::-webkit-slider-thumb]:w-4
                [&::-webkit-slider-thumb]:h-4
                [&::-webkit-slider-thumb]:rounded-full
                [&::-webkit-slider-thumb]:cursor-pointer
                [&::-webkit-slider-thumb]:border-2
                [&::-webkit-slider-thumb]:border-black ${
                  isCriticalRAM
                    ? "[&::-webkit-slider-thumb]:bg-red-500 [&::-webkit-slider-thumb]:shadow-[0_0_10px_#ef4444]"
                    : "[&::-webkit-slider-thumb]:bg-[#38bdf8]"
                }`}
                style={{
                  background: isCriticalRAM
                    ? `linear-gradient(to right, #ef4444 ${ramPercent}%, #2a2a2a ${ramPercent}%)`
                    : `linear-gradient(to right, #38bdf8 ${ramPercent}%, #2a2a2a ${ramPercent}%)`,
                }}
              />

              <div className="relative w-full h-5 mt-2 select-none">
                {(unlocked35GB ? memoryUi.secretMarks : memoryUi.marks).map((v) => {
                  const stepIdx = ramSteps.indexOf(v);
                  const pct = stepIdx !== -1 ? (stepIdx / (ramSteps.length - 1)) * 100 : 0;
                  const isSelected = cfg.memory_mb === v;
                  const isLow = v < memoryUi.criticalBelow;

                  let transformClass = "-translate-x-1/2";
                  if (pct === 0) transformClass = "translate-x-0";
                  else if (pct === 100) transformClass = "-translate-x-full";

                  return (
                    <span
                      key={v}
                      onClick={() => {
                        if (v === memoryUi.steps[0]) {
                          handle4GBClick();
                        } else {
                          setField("memory_mb", v);
                        }
                      }}
                      style={{ left: `${pct}%` }}
                      className={`absolute text-[10px] cursor-pointer transition-all duration-150 ${transformClass} ${
                        isSelected
                          ? isLow
                            ? "text-red-400 font-bold scale-110"
                            : "text-[#38bdf8] font-bold scale-110"
                          : isLow
                            ? "text-red-400/60 hover:text-red-400"
                            : "text-gray-300 hover:text-white"
                      }`}
                    >
                      {v >= 1024 ? `${v % 1024 === 0 ? v / 1024 : (v / 1024).toFixed(1)}G` : `${v}`}
                    </span>
                  );
                })}
              </div>

              {/* Предупреждение при выделении памяти менее 5 GB (< 5120 МБ) */}
              {isCriticalRAM && (
                <div className="mt-3.5 rounded-xl border border-red-500/60 bg-red-950/40 p-4 shadow-[0_0_20px_rgba(239,68,68,0.2)] animate-pulse">
                  <div className="flex items-center gap-2 mb-1.5 text-red-400 font-bold text-xs uppercase tracking-wide">
                    <span className="text-base">⚠️</span> {t("memory.critical_title", "КРИТИЧЕСКИЙ РЕЖИМ ПАМЯТИ ({amount}): МЕНЕЕ {limit} ГБ", { limit: (memoryUi.criticalBelow / 1024).toFixed(0), amount: cfg.memory_mb >= 1024 ? `${(cfg.memory_mb / 1024).toFixed(cfg.memory_mb % 1024 === 0 ? 0 : 1)} ГБ` : `${cfg.memory_mb} МБ` })}
                  </div>
                  <p className="text-xs text-red-200 leading-relaxed font-medium">
                    {t("memory.critical_reports_before", "Сообщения о проблемах и багах")}{" "}
                    <span className="underline font-bold text-white bg-red-600/60 px-1 rounded">{t("memory.not_accepted", "НЕ ПРИНИМАЮТСЯ")}</span>{" "}
                    {t("memory.critical_reports_after", "при выделении менее {limit} ГБ ОЗУ!", { limit: (memoryUi.criticalBelow / 1024).toFixed(0) })}
                  </p>
                  <p className="text-[11px] text-red-300/80 mt-1.5">
                    {t("memory.critical_risk", "Высокая вероятность вылетов, критических зависаний и ошибок памяти Java. Для стабильной работы сборки настойчиво рекомендуется выделять от 5-6 ГБ.")}
                  </p>
                </div>
              )}
            </section>


            <section hidden={hidden.has("resolution")}>
              <div className="flex items-center gap-2 mb-3 text-gray-200 text-[11px] font-semibold uppercase tracking-[.08em]">
                <Monitor size={13} />
                <span>{t("settings.resolution", "Разрешение окна при запуске")}</span>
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
                        ? "bg-[#38bdf8]/10 border-[#38bdf8]/50 text-[#38bdf8]"
                        : "border-white/10 text-gray-300 hover:border-white/20 hover:text-white"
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
                  <span className="absolute z-999 right-3 top-1/2 -translate-y-1/2 text-gray-200 text-xs pointer-events-none">
                    W
                  </span>
                </div>
                <span className="text-gray-200 text-sm">×</span>
                <div className="flex-1 relative">
                  <input
                    type="number"
                    value={cfg.height}
                    onChange={(e) => setField("height", Number(e.target.value))}
                    className="w-full bg-[#1a1a1a] rounded-xl px-4 py-2.5 text-white text-sm outline-none border border-white/10 focus:border-white/30 transition-colors"
                  />
                  <span className="absolute z-999 right-3 top-1/2 -translate-y-1/2 text-gray-200 text-xs pointer-events-none">
                    H
                  </span>
                </div>
              </div>
            </section>

            {/* Секция: Дополнительно / Section: Additional */}
            <section
              hidden={
                hidden.has("extra")
                || (hidden.has("fullscreen") && hidden.has("crash_reports") && hidden.has("whitelist"))
              }
            >
              <div className="flex items-center gap-2 mb-3 text-gray-200 text-[11px] font-semibold uppercase tracking-[.08em]">
                <IoMdSettings size={13} className="text-gray-300" />
                <span>{t("settings.extra", "Дополнительно")}</span>
              </div>
              <div className="flex flex-col gap-3">
                {hidden.has("fullscreen") ? null : (
                <label className="flex items-center justify-between cursor-pointer">
                  <span className="text-sm text-gray-100">{t("settings.fullscreen", "Полноэкранный режим")}</span>
                  <div className={`w-10 h-5 rounded-full p-0.5 transition-colors ${cfg.fullscreen ? "bg-[#38bdf8]" : "bg-white/10"}`}>
                    <div className={`w-4 h-4 rounded-full bg-white transition-transform ${cfg.fullscreen ? "translate-x-5" : "translate-x-0"}`} />
                  </div>
                  <input
                    type="checkbox"
                    className="hidden"
                    checked={cfg.fullscreen}
                    onChange={(e) => setField("fullscreen", e.target.checked)}
                  />
                </label>
                )}

                {hidden.has("crash_reports") ? null : (
                <label className="flex items-center justify-between cursor-pointer">
                  <span className="text-sm text-gray-100">{t("settings.crash_reports", "Отправка отчётов о крашах")}</span>
                  <div className={`w-10 h-5 rounded-full p-0.5 transition-colors ${cfg.send_crash_reports !== false ? "bg-[#38bdf8]" : "bg-white/10"}`}>
                    <div className={`w-4 h-4 rounded-full bg-white transition-transform ${cfg.send_crash_reports !== false ? "translate-x-5" : "translate-x-0"}`} />
                  </div>
                  <input
                    type="checkbox"
                    className="hidden"
                    checked={cfg.send_crash_reports !== false}
                    onChange={(e) => setField("send_crash_reports", e.target.checked)}
                  />
                </label>
                )}
                {hidden.has("whitelist") ? null : (
                  <p className="text-[12px] text-gray-400 leading-relaxed">{whitelistLine(whitelist)}</p>
                )}
              </div>
            </section>

            {/* Секция: Обслуживание и исправление проблем */}
            <section
              className="pt-2 border-t border-white/5"
              hidden={
                hidden.has("maintenance")
                || (hidden.has("verify") && hidden.has("reset") && hidden.has("shortcut"))
              }
            >
              <div className="flex items-center gap-2 mb-3 text-gray-200 text-[11px] font-semibold uppercase tracking-[.08em]">
                <span>{t("settings.maintenance", "Обслуживание и Исправление")}</span>
              </div>
              <div className="flex flex-col gap-2.5">
                <div className="flex gap-2">
                  {hidden.has("verify") ? null : (
                  <button
                    type="button"
                    onClick={() => setMaintenanceMode("verify")}
                    className="flex-1 py-2.5 px-3 rounded-xl bg-sky-500/10 border border-sky-500/30 hover:bg-sky-500/20 text-sky-300 text-xs font-semibold transition-all cursor-pointer flex items-center justify-center gap-2"
                  >
                    <span>{t("settings.verify", "Проверить целостность")}</span>
                  </button>
                  )}
                  {hidden.has("reset") ? null : (

                  <button
                    type="button"
                    onClick={() => setShowResetModal(true)}
                    className="flex-1 py-2.5 px-3 rounded-xl bg-red-500/10 border border-red-500/30 hover:bg-red-500/20 text-red-300 text-xs font-semibold transition-all cursor-pointer flex items-center justify-center gap-2"
                  >
                    <span>{t("settings.reset", "Сброс и переустановка")}</span>
                  </button>
                  )}
                </div>

                {/* Ярлык создаётся автоматически ровно один раз, при первом
                    запуске. Удаливший его игрок больше не получает ярлык
                    обратно на каждом старте, на это жаловались. Кнопка
                    возвращает его тем, кому он действительно нужен.

                    The shortcut is created automatically exactly once, on first
                    start. A player who deleted it no longer gets it back on
                    every launch, and that was the complaint. This button brings it
                    back for those who actually want it. */}
                {hidden.has("shortcut") ? null : (
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      await invoke<string>("create_desktop_shortcut");
                      setShortcutDone(t("settings.shortcut_done", "Ярлык создан на рабочем столе"));
                    } catch (e) {
                      setShortcutDone(t("settings.shortcut_failed", "Не удалось создать ярлык: {error}", { error: String(e) }));
                    }
                  }}
                  className="w-full py-2.5 px-3 rounded-xl bg-white/[0.04] border border-white/10 hover:bg-white/[0.08] text-gray-300 text-xs font-semibold transition-all cursor-pointer flex items-center justify-center gap-2"
                >
                  <span>{t("settings.shortcut", "Создать ярлык на рабочем столе")}</span>
                </button>
                )}
                {shortcutDone && (
                  <p className="text-[11px] text-gray-300 text-center">{shortcutDone}</p>
                )}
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
          <div className="flex items-center gap-2.5 px-6 py-3.5 border-t border-white/[.06]">
            <span className="text-[12px] text-gray-300 tabular-nums">
              NoteBuns v{APP_VERSION}
            </span>
            <div className="flex-1" />
            <button
              onClick={onClose}
              className="h-[38px] px-4 rounded-2xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/[.07] hover:text-white transition-colors cursor-pointer"
            >
              {t("common.cancel", "Отмена")}
            </button>
            <button
              onClick={handleSave}
              disabled={saved}
              className="h-[38px] px-4 rounded-2xl text-[13px] font-semibold text-white transition-colors cursor-pointer disabled:cursor-default"
              style={{
                background: saved ? "rgba(74,222,128,.24)" : "rgba(74,222,128,.16)",
                border: "1px solid rgba(74,222,128,.45)",
                boxShadow: "inset 0 1px 0 rgba(255,255,255,.20), 0 0 20px rgba(74,222,128,.18)",
              }}
            >
              {saved ? t("settings.saved", "Сохранено ✓") : t("common.save", "Сохранить")}
            </button>
          </div>
        </div>
      </div>

      {/* Всплывающее модальное окно подтверждения при выделении RAM <= 4 GB */}
      {showRamConfirmModal && (
        <Portal>
          <div
            className="fixed z-[1000] inset-0 w-screen flex items-center justify-center bg-black/80 backdrop-blur-md animate-fade-in"
            onClick={(e) => e.target === e.currentTarget && setShowRamConfirmModal(false)}
          >
            <div className="w-[28rem] rounded-2xl bg-[#141417] border border-red-500/50 p-6 shadow-[0_0_30px_rgba(239,68,68,0.3)] text-left">
              <div className="flex items-center gap-2 mb-3 text-red-400 font-bold text-sm tracking-wide uppercase">
                <span className="text-xl">⚠️</span> {t("memory.risk_title", "Режим «НА СВОЙ СТРАХ И РИСК»")}
              </div>
              <p className="text-xs text-gray-200 leading-relaxed mb-3">
                {t("memory.risk_chosen_before", "Вы выбрали")}{" "}
                <span className="font-bold text-red-400">{cfg.memory_mb >= 1024 ? `${(cfg.memory_mb / 1024).toFixed(cfg.memory_mb % 1024 === 0 ? 0 : 1)} ГБ (${cfg.memory_mb} МБ)` : `${cfg.memory_mb} МБ`}</span>{" "}
                {t("memory.risk_chosen_after", "оперативной памяти.")}
              </p>
              <div className="rounded-xl border border-red-500/40 bg-red-950/40 p-3.5 mb-5 text-[11px] text-red-300 leading-relaxed">
                {t("memory.risk_reports_before", "Сообщения об ошибках и багах при таком объёме RAM")}{" "}
                <strong className="underline font-bold text-white">{t("memory.not_accepted", "НЕ ПРИНИМАЮТСЯ")}</strong>.{" "}
                {t("memory.risk_continue", "Вы продолжаете")}{" "}
                <strong className="text-white">{t("memory.risk_own", "НА СВОЙ СТРАХ И РИСК")}</strong>.{" "}
                {t("memory.risk_consequences", "Игра может аварийно вылетать или не грузить чанки.")}
              </div>
              <div className="flex gap-3">
                <button
                  onClick={() => setShowRamConfirmModal(false)}
                  className="flex-1 py-2.5 rounded-xl text-xs text-gray-300 border border-white/10 hover:bg-white/5 transition-colors font-medium"
                >
                  {t("memory.change", "Изменить память")}
                </button>
                <button
                  onClick={() => {
                    setShowRamConfirmModal(false);
                    doActualSave();
                  }}
                  className="flex-1 py-2.5 rounded-xl text-xs font-bold bg-red-600 hover:bg-red-500 text-white transition-all shadow-[0_0_12px_rgba(220,38,38,0.5)] cursor-pointer"
                >
                  {t("memory.accept_risk", "Да, я понимаю риски")}
                </button>
              </div>
            </div>
          </div>
        </Portal>
      )}

      {/* Модалка подтверждения сброса данных */}
      {showResetModal && (
        <Portal>
          <div
            className="fixed z-[1100] inset-0 w-screen flex items-center justify-center bg-black/85 backdrop-blur-md animate-fade-in"
            onClick={(e) => e.target === e.currentTarget && setShowResetModal(false)}
          >
            <div className="w-[28rem] rounded-2xl bg-[#141417] border border-red-500/50 p-6 shadow-[0_0_30px_rgba(239,68,68,0.3)] text-left">
              <div className="flex items-center gap-2 mb-3 text-red-400 font-bold text-sm tracking-wide uppercase">
                <span className="text-xl">⚠️</span> {t("reset.title", "Сброс и переустановка файлов игры")}
              </div>
              <p className="text-xs text-gray-200 leading-relaxed mb-2">
                {t("reset.body", "Файлы игры в этой папке будут удалены и скачаны с сервера заново:")}
              </p>
              <p className="text-[11px] font-mono text-sky-200 bg-black/40 border border-white/10 rounded-lg px-2.5 py-1.5 mb-3 break-all">
                {resetInfo ? resetInfo.dir : "..."}
              </p>
              {resetInfo && resetInfo.entries.some((e) => playerDataName(e)) ? (
                <div className="rounded-xl border border-red-500/40 bg-red-950/40 p-3 mb-3 text-[11px] text-red-200 leading-relaxed">
                  {t("reset.player_data", "Вместе с ними пропадут {list}. Если они нужны, скопируйте их до сброса.", {
                    list: resetInfo.entries.map(playerDataName).filter(Boolean).join(", "),
                  })}
                </div>
              ) : null}
              {resetInfo ? (
                <p className="text-[11px] text-gray-400 leading-relaxed mb-4">
                  {t("reset.count", "Будет удалено записей игры: {count}.", { count: resetInfo.entries.length })}
                  {resetInfo.foreign > 0
                    ? ` ${t("reset.foreign", "Посторонние файлы в папке ({count}) останутся на месте.", { count: resetInfo.foreign })}`
                    : ""}
                </p>
              ) : null}
              {resetInfo?.root ? (
                <p className="text-[11px] text-red-300 mb-4">
                  {t("reset.root", "Папка игры указана как корень диска. Сброс в таком случае запрещён, выберите отдельную папку.")}
                </p>
              ) : null}
              <div className="flex gap-3">
                <button
                  onClick={() => setShowResetModal(false)}
                  className="flex-1 py-2.5 rounded-xl text-xs text-gray-300 border border-white/10 hover:bg-white/5 transition-colors font-medium cursor-pointer"
                >
                  {t("common.cancel", "Отмена")}
                </button>
                <button
                  disabled={!resetInfo || resetInfo.root}
                  onClick={() => {
                    setShowResetModal(false);
                    setMaintenanceMode("reset");
                  }}
                  className="flex-1 py-2.5 rounded-xl text-xs font-bold bg-red-600 hover:bg-red-500 text-white transition-all shadow-[0_0_15px_rgba(239,68,68,0.4)] cursor-pointer"
                >
                  {t("reset.confirm", "Подтвердить сброс")}
                </button>
              </div>
            </div>
          </div>
        </Portal>
      )}

      {/* Полноэкранный оверлей обслуживания на полный экран лаунчера */}
      <MaintenanceOverlay
        mode={maintenanceMode}
        onClose={() => setMaintenanceMode(null)}
      />
    </Portal>
  );
}
