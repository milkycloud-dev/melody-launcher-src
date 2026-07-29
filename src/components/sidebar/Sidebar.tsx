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
import {
  IoExitOutline,
  IoPlayOutline,
  IoDocumentTextOutline,
  IoSparklesOutline,
} from "react-icons/io5";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { exit } from "@tauri-apps/plugin-process";
import { openExternalSafely } from "../../utils/safeOpen";
import SettingsModal from "../settings/SettingsModal";
import ChangelogModal from "../changelog/ChangelogModal";
import Modal from "../modal/Modal";
import SidebarProgress from "../progress/SidebarProgress";
import { FaShop, FaDiscord, FaCopy } from "react-icons/fa6";
import { Portal } from "../Portal";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { toFriendlyError } from "../../utils/friendlyError";

// Статусы кнопки "Играть" / "Play" button states
type Status = "idle" | "loading" | "launched" | "error";

// Пользовательские настройки (из config.json)
// User settings (from config.json)
type UserConfig = {
  username: string;
  memory_mb: number;
  memory_manual: boolean;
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
    "bg-sky-500/30 text-sky-400",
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
  disabled?: boolean;
};

function NavItem({ icon, label, onClick, active, disabled }: NavItemProps) {
  return (
    <button
      onClick={disabled ? undefined : onClick}
      disabled={disabled}
      className={`flex items-center gap-3 w-full px-3 py-2.5 rounded-xl transition-all text-sm select-none ${disabled
          ? "opacity-40 cursor-not-allowed pointer-events-none text-gray-500"
          : active
            ? "bg-white/10 text-white cursor-pointer"
            : "text-gray-400 hover:text-white hover:bg-white/5 cursor-pointer"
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
  memory_manual: false,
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
  const [showMilky, setShowMilky] = useState(false);
  // Окно со списком изменений / Changelog window
  const [changelogOpen, setChangelogOpen] = useState(false);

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
      .catch(() => { });
  }, []);

  useEffect(() => {
    loadConfigs();

    // Подписка на события прогресса загрузки от Rust
    // Subscribe to download progress events from Rust
    const unlistenProgress = listen<LaunchEvent>("launch-status", (e) => {
      if (!e.payload) return;
      setProgress((prev) => {
        const smoothPct = prev ? Math.max(prev.progress, e.payload.progress) : e.payload.progress;
        return {
          ...e.payload,
          progress: smoothPct,
        };
      });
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
        invoke("save_config", { config: updated }).catch(() => { });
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
    window.dispatchEvent(new Event("play-started"));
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
  const openLink = (url: string) => openExternalSafely(url);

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
      <div className="flex items-center h-[4.5rem] gap-3 px-4 border-b border-white/5 shrink-0">
        <img
          src={remoteConfig.launcher_logo || "/images/notebuns_icon.png"}
          alt="logo"
          className="w-9 h-9 rounded-lg object-cover shrink-0"
          onError={(e) => {
            // Битая серверная ссылка -> локальный логотип (без бесконечного цикла).
            // Broken server link -> local logo (without an endless retry loop).
            if (!e.currentTarget.src.endsWith("/images/notebuns_icon.png")) {
              e.currentTarget.src = "/images/notebuns_icon.png";
            } else {
              e.currentTarget.style.display = "none";
            }
          }}
        />
        <div className="flex flex-col leading-tight select-none">
          <span className="text-white font-bold text-base tracking-tight">
            NoteBuns
          </span>
        </div>
      </div>

      <div className="flex-1 flex flex-col gap-2 px-3 py-4 overflow-y-auto scrollbar-thin scrollbar-thumb-white/10">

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
              className={`w-full pl-11 pr-3 py-2 rounded-xl bg-black/30 text-white text-sm outline-none border transition-colors placeholder:text-gray-600 disabled:opacity-50 disabled:cursor-not-allowed ${nickError
                  ? "border-red-500/50 focus:border-red-500/80"
                  : nickValid
                    ? "border-sky-500/30 focus:border-sky-500/60"
                    : "border-white/10 focus:border-white/25"
                }`}
            />
          </div>
          <p
            className={`text-xs px-1 transition-colors ${nickError
                ? "text-red-400"
                : nickValid
                  ? "text-sky-400"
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
          className={`w-full flex items-center justify-center gap-2 py-3.5 rounded-xl text-sm font-semibold transition-all duration-[2800ms] ease-[cubic-bezier(0.22,1,0.36,1)] mt-1 select-none ${isLaunched
              ? "bg-sky-500/20 text-sky-400 border border-sky-500/30 cursor-default"
              : isLoading
                ? "bg-white/5 text-gray-500 cursor-not-allowed border border-white/5"
                : canPlay
                  ? "bg-sky-500/20 hover:bg-sky-500/30 active:scale-[0.98] text-sky-400 border border-sky-500/30 cursor-pointer"
                  : "bg-blue-500/20 text-blue-400 border border-blue-500/30 opacity-70 cursor-not-allowed"
            }`}
        >
          <IoPlayOutline className="text-base shrink-0" />
          <span>
            {isLaunched ? "В игре ✓" : isLoading ? "Загрузка..." : "Играть"}
          </span>
        </button>

        {/* Компактный Minecraft-прогресс возле кнопки "Играть" */}
        {/* Compact Minecraft-styled progress next to the "Play" button */}
        {isLoading && <SidebarProgress event={progress} />}

        <div className="h-px bg-white/5 my-1" />

        {/* Навигация / Navigation */}
        <NavItem
          icon={<FaShop />}
          label="Магазин"
          onClick={() => openLink(remoteConfig.link_shop || "https://notebuns.easydonate.ru/")}
        />
        <NavItem
          icon={<FaDiscord />}
          label="Сообщить о баге"
          onClick={() => openLink("https://discord.gg/ATrVAemPtA")}
        />
        <NavItem
          icon={<IoSparklesOutline />}
          label="Список изменений"
          onClick={() => setChangelogOpen(true)}
        />
        {/* Правила и условия обработки данных. Окно живёт в App, поэтому
            открывается событием, а не пробросом колбэка через компоненты.
            Rules and data terms. The window lives in App, so it is opened with
            an event rather than threading a callback through components. */}
        <NavItem
          icon={<IoDocumentTextOutline />}
          label="Условия использования"
          onClick={() => window.dispatchEvent(new Event("open-terms"))}
        />
      </div>

      {/* Нижняя панель: Настройки и Выход / Bottom panel: Settings and Exit */}
      <div className="px-3 pb-4 space-y-1 border-t border-white/5 pt-3 shrink-0">
        <NavItem
          icon={<IoMdSettings />}
          label="Настройки"
          disabled={isLoading}
          onClick={() => {
            if (!isLoading) setSettingsOpen(true);
          }}
        />
        <button
          onClick={quit}
          className="flex items-center gap-3 w-full px-3 py-2.5 rounded-xl text-red-400/70 hover:text-red-400 hover:bg-red-500/10 active:scale-[0.98] transition-all text-sm select-none"
        >
          <IoExitOutline className="text-lg shrink-0" />
          <span>Выход</span>
        </button>
        {/* Условия и список изменений переехали в навигацию полноценными
            кнопками, здесь остаётся только версия сборки.
            Terms and changelog moved into the navigation as full buttons; only
            the build version stays here. */}
        <div className="flex flex-col items-center gap-0.5 mt-2 select-none">
          <span
            onClick={() => setShowMilky((prev) => !prev)}
            className="text-[10px] text-gray-500/85 font-medium tracking-widest cursor-default select-none"
          >
            {showMilky
              ? `MilkyCloud © 2026 All Rights Reserved (Сборка ${__BUILD_DATE__})`
              : `v${__APP_VERSION__}`}
          </span>
        </div>
      </div>

      {/* Модальные окна / Modals */}
      <ChangelogModal
        open={changelogOpen}
        onClose={() => setChangelogOpen(false)}
        currentVersion={__APP_VERSION__}
      />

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

      {/* Полноэкранный модальный оверлей диагностики после краша игры */}
      {crashModal && (
        <Portal>
          <div className="fixed inset-0 z-[2000] w-screen h-screen flex flex-col items-center justify-center bg-black/90 backdrop-blur-2xl p-8 animate-fade-in select-none">
            <div className="w-[36rem] max-w-full rounded-3xl bg-[#141417] border border-red-500/50 p-8 shadow-[0_0_50px_rgba(239,68,68,0.35)] text-center flex flex-col items-center">

              {/* Красная пульсирующая иконка ошибки */}
              <div className="w-16 h-16 rounded-2xl bg-red-500/10 border border-red-500/30 flex items-center justify-center text-red-500 text-3xl mb-4 shadow-[0_0_20px_rgba(239,68,68,0.4)]">
                🚨
              </div>

              <h2 className="text-white font-extrabold text-2xl tracking-tight mb-2">
                Игра завершилась с ошибкой
              </h2>

              <p className="text-gray-300 text-sm leading-relaxed mb-6 max-w-lg">
                Похоже, Minecraft или Java аварийно закрылись. Скопируйте диагностику (логи и crash-report) и отправьте её в поддержку для устранения проблемы.
              </p>

              {/* Поле предпросмотра информации */}
              <div className="w-full bg-black/60 rounded-xl border border-red-500/20 p-4 mb-6 text-left">
                <div className="flex items-center justify-between text-xs text-gray-400 mb-2 font-mono uppercase">
                  <span>Диагностика и Лог Ошибки</span>
                  <span className="text-red-400 font-bold">Crash Report</span>
                </div>
                <div className="text-[11px] font-mono text-red-300/90 bg-red-950/20 rounded-lg p-3 max-h-32 overflow-y-auto border border-red-500/20 scrollbar-thin">
                  • Автоматически сформирован отчёт отладки JVM & Minecraft.<br />
                  • Нажмите кнопку ниже для скопирования подробных логов.
                </div>
              </div>

              {/* Кнопки действий */}
              <div className="w-full flex flex-col gap-3">
                <div className="flex gap-3 w-full">
                  <button
                    onClick={() => setCrashModal(false)}
                    className="flex-1 py-3 rounded-xl text-xs text-gray-400 border border-white/10 hover:bg-white/5 transition-colors font-medium cursor-pointer"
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
                        setErrorModal(toFriendlyError(e));
                      }
                    }}
                    className={`flex-1 py-3 rounded-xl text-xs font-bold transition-all cursor-pointer flex items-center justify-center gap-2 ${diagCopied
                        ? "bg-sky-600/30 text-sky-300 border border-sky-500/40"
                        : "bg-red-900/40 hover:bg-red-900/60 text-red-200 border border-red-500/40"
                      }`}
                  >
                    <FaCopy />
                    <span>{diagCopied ? "Лог скопирован ✓" : "Скопировать диагностику"}</span>
                  </button>
                </div>

                {/* Кнопка перехода в Discord поддержки */}
                <button
                  onClick={() => openLink(remoteConfig.link_discord || "https://discord.gg/ATrVAemPtA")}
                  className="w-full py-3.5 rounded-xl text-xs font-extrabold bg-gradient-to-r from-indigo-600 to-indigo-500 hover:from-indigo-500 hover:to-indigo-400 text-white shadow-[0_0_20px_rgba(99,102,241,0.5)] transition-all cursor-pointer flex items-center justify-center gap-2 uppercase tracking-wide"
                >
                  <FaDiscord className="text-lg" />
                  <span>Перейти в Discord</span>
                </button>
              </div>

            </div>
          </div>
        </Portal>
      )}
    </aside>
  );
};

export default Sidebar;
