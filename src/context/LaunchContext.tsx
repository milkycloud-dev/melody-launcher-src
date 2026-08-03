// =============================================================================
// Состояние запуска игры / Game launch state
// =============================================================================
//
// Раньше всё это жило внутри боковой панели, потому что кнопка «Играть» стояла
// там же. По новому макету ник и кнопка переехали в нижнюю панель, а меню
// осталось слева — и одному состоянию понадобилось два места.
//
// Поэтому оно вынесено в контекст, а не продублировано хуком: подписки на
// события запуска должны существовать в одном экземпляре, иначе прогресс
// приходил бы дважды, а окно краша открывалось бы поверх самого себя.
//
// This used to live inside the sidebar because the "Play" button was there too.
// In the new layout the nickname and the button moved to the bottom dock while
// the menu stayed on the left — and one piece of state ended up needed in two
// places.
//
// So it lives in a context rather than being duplicated by a hook: the launch
// event subscriptions must exist in a single copy, otherwise progress would
// arrive twice and the crash window would open on top of itself.
// =============================================================================

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { exit } from "@tauri-apps/plugin-process";
import { toFriendlyError } from "../utils/friendlyError";

export type LaunchStatus = "idle" | "loading" | "launched" | "error";

export type LaunchEvent = {
  status: string;
  progress: number;
  speed_mb_s?: number;
  eta_seconds?: number;
  downloaded_mb?: number;
  total_mb?: number;
};

export type GameClosedEvent = {
  crashed: boolean;
  code?: number;
};

export type UserConfig = {
  username: string;
  memory_mb: number;
  memory_manual: boolean;
  width: number;
  height: number;
  game_dir: string | null;
  fullscreen: boolean;
};

const DEFAULT_USER_CONFIG: UserConfig = {
  username: "",
  memory_mb: 5120,
  memory_manual: false,
  width: 1280,
  height: 720,
  game_dir: null,
  fullscreen: false,
};

/// Требования к нику совпадают с серверными: сервер всё равно откажет, и лучше
/// сказать об этом до загрузки сборки, а не после.
/// The nickname rules match the server's: it would refuse anyway, and saying so
/// before the pack downloads beats saying it afterwards.
export function validateUsername(value: string): string {
  const v = value.trim();
  if (!v) return "";
  if (v.length < 3) return "Минимум 3 символа";
  if (v.length > 16) return "Максимум 16 символов";
  if (!/^[a-zA-Z0-9_]+$/.test(v)) return "Только a–z, A–Z, 0–9 и _";
  return "";
}

type LaunchValue = {
  status: LaunchStatus;
  progress: LaunchEvent | null;
  userConfig: UserConfig;
  nickError: string;
  nickValid: boolean;
  canPlay: boolean;
  isLoading: boolean;
  isLaunched: boolean;
  errorModal: string;
  crashModal: boolean;
  setErrorModal: (v: string) => void;
  setCrashModal: (v: boolean) => void;
  setNick: (v: string) => void;
  reloadConfig: () => void;
  play: () => Promise<void>;
  quit: () => Promise<void>;
};

const LaunchCtx = createContext<LaunchValue | null>(null);

export const LaunchProvider = ({ children }: { children: ReactNode }) => {
  const [status, setStatus] = useState<LaunchStatus>("idle");
  const [progress, setProgress] = useState<LaunchEvent | null>(null);
  const [userConfig, setUserConfig] = useState<UserConfig>(DEFAULT_USER_CONFIG);
  const [nickError, setNickError] = useState("");
  const [errorModal, setErrorModal] = useState("");
  const [crashModal, setCrashModal] = useState(false);

  const reloadConfig = useCallback(() => {
    invoke<UserConfig>("get_config")
      .then((c) => {
        setUserConfig(c);
        setNickError(validateUsername(c.username));
      })
      .catch(() => { });
  }, []);

  useEffect(() => {
    reloadConfig();

    // Прогресс не откатываем назад: этапы проверки и докачки сообщают свои
    // проценты вразнобой, и полоса дёргалась бы туда-сюда.
    // Progress never goes backwards: the verification and download stages report
    // their percentages out of order, and the bar would jitter.
    const unProgress = listen<LaunchEvent>("launch-status", (e) => {
      if (!e.payload) return;
      setProgress((prev) => ({
        ...e.payload,
        progress: prev
          ? Math.max(prev.progress, e.payload.progress)
          : e.payload.progress,
      }));
      if (e.payload.progress === 100) setStatus("launched");
    });

    const unError = listen<string>("launch-error", (e) => {
      setErrorModal(toFriendlyError(e.payload));
      setStatus("idle");
      setProgress(null);
    });

    const unClosed = listen<GameClosedEvent>("game-closed", (e) => {
      setStatus("idle");
      setProgress(null);
      if (e.payload?.crashed) setCrashModal(true);
    });

    return () => {
      unProgress.then((f) => f());
      unError.then((f) => f());
      unClosed.then((f) => f());
    };
  }, [reloadConfig]);

  const setNick = useCallback(
    (value: string) => {
      setUserConfig((prev) => {
        const updated = { ...prev, username: value };
        const err = validateUsername(value);
        setNickError(err);
        // Сохраняем только годный ник: иначе в конфиг попадал бы огрызок,
        // набранный по пути к правильному.
        // Only a valid nickname is saved: otherwise the config would collect the
        // stump typed on the way to the right one.
        if (!err && value.trim()) {
          invoke("save_config", { config: updated }).catch(() => { });
        }
        return updated;
      });
    },
    [],
  );

  const play = useCallback(async () => {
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
    } catch (e) {
      setErrorModal(toFriendlyError(e));
      setStatus("idle");
      setProgress(null);
    }
  }, [userConfig.username]);

  const quit = useCallback(async () => {
    try {
      await exit(0);
    } catch (e) {
      setErrorModal(toFriendlyError(e));
    }
  }, []);

  const value = useMemo<LaunchValue>(() => {
    const isLoading = status === "loading";
    const isLaunched = status === "launched";
    const nickValid = !nickError && userConfig.username.trim().length >= 3;
    return {
      status,
      progress,
      userConfig,
      nickError,
      nickValid,
      isLoading,
      isLaunched,
      canPlay: !isLoading && !isLaunched && nickValid,
      errorModal,
      crashModal,
      setErrorModal,
      setCrashModal,
      setNick,
      reloadConfig,
      play,
      quit,
    };
  }, [status, progress, userConfig, nickError, errorModal, crashModal,
      setNick, reloadConfig, play, quit]);

  return <LaunchCtx.Provider value={value}>{children}</LaunchCtx.Provider>;
};

export const useLaunch = (): LaunchValue => {
  const ctx = useContext(LaunchCtx);
  if (!ctx) throw new Error("useLaunch вне LaunchProvider");
  return ctx;
};
