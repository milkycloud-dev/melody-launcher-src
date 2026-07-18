// =============================================================================
// Компонент боковой панели / Sidebar Component
// =============================================================================
// Содержит:
// Contains:
//   - Логотип и название / Logo and name
//   - Ввод никнейма с валидацией и аватаром / Username input with validation and avatar
//   - Кнопку "Играть" с прогресс-баром / "Play" button with progress bar
//   - Навигацию (Магазин, Настройки, Выход) / Navigation (Shop, Settings, Exit)
//   - Обработку событий launch-status, launch-error, game-closed
//     Event handling for launch-status, launch-error, game-closed
// =============================================================================

import { useState, useEffect, useCallback } from "react";
import { IoMdSettings } from "react-icons/io";
import { IoExitOutline, IoPlayOutline } from "react-icons/io5";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { exit } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import SettingsModal from "../settings/SettingsModal";
import Modal from "../modal/Modal";
import { FaShop } from "react-icons/fa6";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { toFriendlyError } from "../../utils/friendlyError";

// Статусы кнопки "Играть" / "Play" button states
type Status = "idle" | "loading" | "launched" | "error";

// Пользовательские настройки (из config.json)
// User settings (from config.json)
type UserConfig = {
  username: string;
  memory_mb: number;
  width: number;
  height: number;
  fullscreen: boolean;
  game_dir: string | null;
};

// Серверные настройки теперь берутся из общего контекста RemoteConfigContext,
// поэтому локальный тип/состояние здесь больше не нужны.
// Server settings now come from the shared RemoteConfigContext, so a local
// type/state is no longer needed here.

// Событие прогресса загрузки от Rust
// Download progress event from Rust
type LaunchEvent = {
  status: string;
  progress: number;
  speed_mb_s?: number;
  eta_seconds?: number;
  downloaded_mb?: number;
  total_mb?: number;
  current_file?: string;
};

// Событие закрытия игры (V3: с информацией о краше)
// Game-closed event (V3: with crash information)
type GameClosedEvent = {
  crashed: boolean;
  exit_code: number | null;
};

/// Валидация никнейма: 3-16 символов, a-z, A-Z, 0-9, _
/// Username validation: 3-16 chars, a-z, A-Z, 0-9, _
function validateUsername(value: string): string {
  if (!value.trim()) return "";
  if (value.length < 3) return "Минимум 3 символа";
  if (value.length > 16) return "Максимум 16 символов";
  if (!/^[a-zA-Z0-9_]+$/.test(value)) return "Только a–z, A–Z, 0–9 и _";
  return "";
}

/// Первая буква ника для аватара-заглушки
/// First letter of username for placeholder avatar
function getAvatarLetter(name: string) {
  return name ? name[0].toUpperCase() : "?";
}

/// Цвет аватара-заглушки на основе первого символа ника
/// Placeholder avatar color based on first character
function getAvatarColor(name: string) {
  const colors = [
    "bg-green-500/30 text-green-400",
    "bg-blue-500/30 text-blue-400",
    "bg-purple-500/30 text-purple-400",
    "bg-orange-500/30 text-orange-400",
    "bg-pink-500/30 text-pink-400",
  ];
  return colors[name ? name.charCodeAt(0) % colors.length : 0];
}

// Элемент навигации в боковой панели / Navigation item in sidebar
type NavItemProps = {
  icon: React.ReactNode;
  label: string;
  onClick?: () => void;
  active?: boolean;
};

function NavItem({ icon, label, onClick, active }: NavItemProps) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center gap-3 w-full px-3 py-2.5 rounded-xl transition-all text-sm ${
        active
          ? "bg-white/10 text-white"
          : "text-gray-400 hover:text-white hover:bg-white/5"
      }`}
    >
      <span className="text-lg">{icon}</span>
      <span>{label}</span>
    </button>
  );
}

// Дефолтные значения (используются до загрузки из Rust)
// Default values (used until loaded from Rust)
const DEFAULT_USER_CONFIG: UserConfig = {
  username: "",
  memory_mb: 5120,
  width: 1280,
  height: 720,
  game_dir: null,
  fullscreen: false,
};

const Sidebar = () => {
  const [status, setStatus] = useState<Status>("idle");
  const [errorModal, setErrorModal] = useState("");
  const [nickError, setNickError] = useState("");
  const [progress, setProgress] = useState<LaunchEvent | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  // Модалка диагностики после краша игры / Crash diagnostics modal
  const [crashModal, setCrashModal] = useState(false);
  const [diagCopied, setDiagCopied] = useState(false);

  // Пользовательский конфиг — локально; серверный — из общего контекста
  // (обновляется на лету, когда провайдер подтянет свежие настройки).
  // User config — local; server config — from the shared context
  // (updates on the fly once the provider fetches fresh settings).
  const [userConfig, setUserConfig] = useState<UserConfig>(DEFAULT_USER_CONFIG);
  const { config: remoteConfig } = useRemoteConfig();

  // Загрузка пользовательского конфига из Rust
  // Load the user config from Rust
  const loadConfigs = useCallback(() => {
    invoke<UserConfig>("get_config")
      .then((c) => {
        setUserConfig(c);
        setNickError(validateUsername(c.username));
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    loadConfigs();

    // Подписка на события прогресса загрузки от Rust
    // Subscribe to download progress events from Rust
    const unlistenProgress = listen<LaunchEvent>("launch-status", (e) => {
      setProgress(e.payload);
      if (e.payload.progress === 100) {
        setStatus("launched");
      }
    });

    // Подписка на ошибки запуска / Subscribe to launch errors
    // Переводим «сырую» ошибку Rust в понятное сообщение перед показом.
    // Translate the raw Rust error into a user-friendly message before showing it.
    const unlistenError = listen<string>("launch-error", (e) => {
      setErrorModal(toFriendlyError(e.payload));
      setStatus("idle");
      setProgress(null);
    });

    // Подписка на событие закрытия игры: показать лаунчер, сбросить статус.
    // При краше (ненулевой код выхода) — предложить диагностику.
    // Subscribe to game-closed: show launcher, reset status.
    // On a crash (non-zero exit code) — offer diagnostics.
    const unlistenGameClosed = listen<GameClosedEvent>("game-closed", (e) => {
      setStatus("idle");
      setProgress(null);
      if (e.payload && e.payload.crashed) {
        setDiagCopied(false);
        setCrashModal(true);
      }
    });

    return () => {
      unlistenProgress.then((f) => f());
      unlistenError.then((f) => f());
      unlistenGameClosed.then((f) => f());
    };
  }, [loadConfigs]);

  // Обработка изменения никнейма: валидация + автосохранение
  // Handle username change: validation + auto-save
  const handleNickChange = useCallback(
    (value: string) => {
      const updated = { ...userConfig, username: value };
      setUserConfig(updated);
      const err = validateUsername(value);
      setNickError(err);
      // Сохраняем только если ник валидный / Save only if nick is valid
      if (!err && value.trim()) {
        invoke("save_config", { config: updated }).catch(() => {});
      }
    },
    [userConfig],
  );

  // Запуск игры / Start game
  const handlePlay = async () => {
    const err = validateUsername(userConfig.username);
    if (err || !userConfig.username.trim()) {
      setErrorModal(err || "Введите никнейм перед запуском");
      return;
    }
    setStatus("loading");
    setProgress(null);
    try {
      await invoke("start_game");
      // Если вернулся без ошибки — игра запущена, статус останется "launched"
      // If returned without error — game is running, status stays "launched"
    } catch (e) {
      setErrorModal(toFriendlyError(e));
      setStatus("idle");
      setProgress(null);
    }
  };

  // Enter в поле ника → запуск / Enter in nick field → launch
  const handleKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") handlePlay();
  };

  // Выход из лаунчера / Exit launcher
  const quit = async () => {
    try {
      await exit(0);
    } catch (e) {
      setErrorModal(toFriendlyError(e));
    }
  };

  // Открыть ссылку в системном браузере / Open link in system browser
  const openLink = async (url: string) => {
    if (!url) return;
    try {
      await openUrl(url);
    } catch {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  };

  const isLoading = status === "loading";
  const isLaunched = status === "launched";
  const nickValid = !nickError && userConfig.username.trim().length >= 3;
  const canPlay =
    !isLoading &&
    !isLaunched &&
    !nickError &&
    userConfig.username.trim().length >= 3;

  return (
    <aside className="w-64 shrink-0 h-screen flex flex-col bg-black/40 backdrop-blur-xl border-r border-white/5">
      {/* Шапка с логотипом / Header with logo */}
      <div className="flex items-center h-16 gap-3 px-4 border-b border-white/5 shrink-0">
        <img
          src={remoteConfig.launcher_logo || "/images/bun.png"}
          alt="logo"
          className="w-8 h-8 rounded-lg object-cover"
          onError={(e) => {
            // Битая серверная ссылка -> локальный логотип (без бесконечного цикла).
            // Broken server link -> local logo (without an endless retry loop).
            if (!e.currentTarget.src.endsWith("/images/bun.png")) {
              e.currentTarget.src = "/images/bun.png";
            } else {
              e.currentTarget.style.display = "none";
            }
          }}
        />
        <span className="text-white font-bold text-base tracking-tight select-none">
          NoteBuns
        </span>
      </div>

      <div className="flex-1 flex flex-col gap-2 px-3 py-4 overflow-y-auto scrollbar-thin scrollbar-thumb-white/10">
        <p className="text-xs text-gray-600 uppercase tracking-wider px-3 mb-1 select-none">
          Профиль
        </p>

        {/* Блок ввода никнейма / Username input block */}
        <div className="bg-white/5 rounded-xl p-3 border border-white/5">
          <div className="relative mb-2">
            {/* Аватар (Minotar API или заглушка) / Avatar (Minotar API or placeholder) */}
            <div className="absolute z-40 left-3 top-1/2 -translate-y-1/2 w-6 h-6 rounded-md overflow-hidden flex items-center justify-center bg-black/50">
              {nickValid ? (
                <img
                  src={`https://minotar.net/helm/${userConfig.username}/24.png`}
                  alt="avatar"
                  className="w-full h-full object-cover"
                  onError={(e) => {
                    e.currentTarget.style.display = "none";
                    if (e.currentTarget.nextElementSibling) {
                      (e.currentTarget.nextElementSibling as HTMLElement).style.display = "flex";
                    }
                  }}
                />
              ) : null}
              <span
                className={`w-full h-full flex items-center justify-center text-xs font-bold select-none ${getAvatarColor(userConfig.username)} ${nickValid ? "hidden" : ""}`}
              >
                {getAvatarLetter(userConfig.username)}
              </span>
            </div>
            <input
              value={userConfig.username}
              onChange={(e) => handleNickChange(e.target.value)}
              onKeyDown={handleKeyDown}
              placeholder="Ваш никнейм..."
              maxLength={16}
              disabled={isLoading || isLaunched}
              autoComplete="off"
              spellCheck={false}
              className={`w-full pl-11 pr-3 py-2 rounded-xl bg-black/30 text-white text-sm outline-none border transition-colors placeholder:text-gray-600 disabled:opacity-50 disabled:cursor-not-allowed ${
                nickError
                  ? "border-red-500/50 focus:border-red-500/80"
                  : nickValid
                    ? "border-green-500/30 focus:border-green-500/60"
                    : "border-white/10 focus:border-white/25"
              }`}
            />
          </div>
          <p
            className={`text-xs px-1 transition-colors ${
              nickError
                ? "text-red-400"
                : nickValid
                  ? "text-green-400"
                  : "text-gray-600"
            }`}
          >
            {nickError ||
              (nickValid ? "✓ Готово к игре" : "3–16 символов, a-z, 0-9, _")}
          </p>
        </div>

        {/* Кнопка "Играть" / "Play" button */}
        <button
          onClick={handlePlay}
          disabled={!canPlay}
          className={`w-full flex items-center justify-center gap-2 py-3.5 rounded-xl text-sm font-semibold transition-all mt-1 select-none ${
            isLaunched
              ? "bg-green-500/20 text-green-400 border border-green-500/30 cursor-default"
              : isLoading
                ? "bg-white/5 text-gray-500 cursor-not-allowed border border-white/5"
                : canPlay
                  ? "bg-green-500/20 hover:bg-green-500/30 active:scale-[0.98] text-green-400 border border-green-500/30 cursor-pointer"
                  : "bg-blue-500/20 text-blue-400 border border-blue-500/30 opacity-70 cursor-not-allowed"
          }`}
        >
          <IoPlayOutline className="text-base shrink-0" />
          <span>
            {isLaunched ? "В игре ✓" : isLoading ? "Загрузка..." : "Играть"}
          </span>
        </button>

        {/* Компактный статус (основной Minecraft-прогресс — оверлей в центре) */}
        {/* Compact status (the main Minecraft progress bar is the center overlay) */}
        {isLoading && progress && (
          <div className="flex justify-between items-center px-1 animate-fade-in">
            <p className="text-xs text-gray-400 line-clamp-1 pr-2">
              {progress.status}
            </p>
            <span className="text-xs text-green-400 font-mono shrink-0">
              {progress.progress}%
            </span>
          </div>
        )}

        <div className="h-px bg-white/5 my-1" />

        {/* Навигация / Navigation */}
        <p className="text-xs text-gray-600 uppercase tracking-wider px-3 mb-1 select-none">
          Разделы
        </p>
        <NavItem
          icon={<FaShop />}
          label="Магазин"
          onClick={() => openLink(remoteConfig.link_shop || "https://notebuns.easydonate.ru/")}
        />
      </div>

      {/* Нижняя панель: Настройки и Выход / Bottom panel: Settings and Exit */}
      <div className="px-3 pb-4 space-y-1 border-t border-white/5 pt-3 shrink-0">
        <NavItem
          icon={<IoMdSettings />}
          label="Настройки"
          onClick={() => setSettingsOpen(true)}
        />
        <button
          onClick={quit}
          className="flex items-center gap-3 w-full px-3 py-2.5 rounded-xl text-red-400/70 hover:text-red-400 hover:bg-red-500/10 active:scale-[0.98] transition-all text-sm select-none"
        >
          <IoExitOutline className="text-lg shrink-0" />
          <span>Выход</span>
        </button>
        <div className="flex items-center justify-center gap-1.5 mt-2 select-none">
          <span className="text-[10px] text-gray-600 font-medium tracking-widest">
            v3.0.0
          </span>
          <span className="text-[9px] text-gray-700 tracking-wide">
            milkycloud
          </span>
        </div>
      </div>

      {/* Модальные окна / Modals */}
      <SettingsModal
        open={settingsOpen}
        onClose={() => {
          setSettingsOpen(false);
          loadConfigs();
        }}
      />
      <Modal
        open={!!errorModal}
        message={errorModal}
        onClose={() => setErrorModal("")}
      />

      {/* Модалка диагностики после краша игры / Post-crash diagnostics modal */}
      {crashModal && (
        <div
          className="fixed inset-0 z-999 flex items-center justify-center bg-black/60 backdrop-blur-sm"
          onClick={(e) => e.target === e.currentTarget && setCrashModal(false)}
        >
          <div className="w-96 rounded-2xl bg-[#111111] border border-red-500/30 shadow-2xl p-6">
            <h3 className="text-white font-semibold text-base mb-2">
              Игра завершилась с ошибкой
            </h3>
            <p className="text-gray-400 text-sm mb-5">
              Похоже, Minecraft или Java аварийно закрылись. Скопируйте
              диагностику (логи и crash-report) и отправьте её в поддержку.
            </p>
            <div className="flex gap-3">
              <button
                onClick={() => setCrashModal(false)}
                className="flex-1 py-2.5 rounded-xl text-sm text-gray-400 border border-white/10 hover:border-white/20 hover:text-white transition-colors"
              >
                Закрыть
              </button>
              <button
                onClick={async () => {
                  try {
                    const report = await invoke<string>("get_crash_diagnostics");
                    await navigator.clipboard.writeText(report);
                    setDiagCopied(true);
                  } catch (e) {
                    setCrashModal(false);
                    setErrorModal(toFriendlyError(e));
                  }
                }}
                className={`flex-1 py-2.5 rounded-xl text-sm font-medium transition-all ${
                  diagCopied
                    ? "bg-green-500/20 text-green-400 border border-green-500/30"
                    : "bg-red-500/20 text-red-300 border border-red-500/30 hover:bg-red-500/30"
                }`}
              >
                {diagCopied ? "Скопировано ✓" : "Скопировать диагностику"}
              </button>
            </div>
          </div>
        </div>
      )}
    </aside>
  );
};

export default Sidebar;
