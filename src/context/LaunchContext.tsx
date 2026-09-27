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
import { uiText } from "./UiTextContext";
import { useLive } from "./LiveContext";
import { DEFAULT_NICK_RULES, readLaunch, readTimings, type NickRules } from "../live/schema";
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
export function validateUsername(value: string, rules: NickRules = DEFAULT_NICK_RULES): string {
  const v = value.trim();
  if (!v) return "";
  if (v.length < rules.min) return uiText("nick.too_short", "Минимум {min} символа", { min: rules.min });
  if (v.length > rules.max) return uiText("nick.too_long", "Максимум {max} символов", { max: rules.max });
  if (!new RegExp(`^[${rules.chars}]+$`).test(v)) return uiText("nick.bad_chars", "Допустимы символы {chars}", { chars: rules.chars });
  return "";
}

export type BanInfo = {
  status?: string;
  nicks?: string;
  reason?: string;
  actor?: string;
  /** Метка времени окончания в миллисекундах; пусто — бессрочно. */
  date_end?: string;
  permanent?: number;
};

/// Поддельная блокировка для ручной проверки: как выглядит кнопка и что запуск
/// действительно закрыт.
///
/// Существует только в отладочном запуске и только при VITE_SIM_BAN=1 (или
/// =forever для бессрочной). В релизной сборке `import.meta.env.DEV` — ложная
/// константа, и весь блок вырезается вместе с данными, поэтому подделать
/// состояние в собранном лаунчере нечем. Поддельный бан может только запретить
/// запуск, разрешить он ничего не может.
const SIM_BAN_MODE = import.meta.env.DEV ? import.meta.env.VITE_SIM_BAN : undefined;

const SIMULATED_BAN: BanInfo | null = SIM_BAN_MODE
  ? {
      status: "hwid_banned",
      nicks: "TestPlayer",
      reason: "Проверка вида и запрета запуска",
      actor: "milkydev",
      date_end:
        SIM_BAN_MODE === "forever"
          ? undefined
          : String(Date.now() + 3 * 24 * 60 * 60 * 1000),
      permanent: SIM_BAN_MODE === "forever" ? 1 : 0,
    }
  : null;


/// Пауза перед проверкой после правки ника. Без неё запрос уходил на каждое
/// нажатие клавиши, и сервер отвечал «слишком много попыток».
const BAN_CHECK_DEBOUNCE_MS = 800;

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
  ban: BanInfo | null;
  banNoticeOpen: boolean;
  openBanNotice: () => void;
  closeBanNotice: () => void;
  setErrorModal: (v: string) => void;
  setCrashModal: (v: boolean) => void;
  setNick: (v: string) => void;
  reloadConfig: () => void;
  play: () => Promise<void>;
  quit: () => Promise<void>;
};

const LaunchCtx = createContext<LaunchValue | null>(null);

export const LaunchProvider = ({ children }: { children: ReactNode }) => {
  // Как часто переспрашивать блокировку: её могут снять, и кнопка должна ожить
  // сама, без перезапуска лаунчера.
  const liveNow = useLive();
  const banRecheckSec = readTimings(liveNow).banRecheckSec;
  const nickRules = readLaunch(liveNow).nick;
  const nickRulesKey = `${nickRules.min}|${nickRules.max}|${nickRules.chars}`;
  const [status, setStatus] = useState<LaunchStatus>("idle");
  const [progress, setProgress] = useState<LaunchEvent | null>(null);
  const [userConfig, setUserConfig] = useState<UserConfig>(DEFAULT_USER_CONFIG);
  const [nickError, setNickError] = useState("");
  const [errorModal, setErrorModal] = useState("");
  const [crashModal, setCrashModal] = useState(false);
  const [ban, setBan] = useState<BanInfo | null>(SIMULATED_BAN);
  const [banNoticeOpen, setBanNoticeOpen] = useState(false);

  const reloadConfig = useCallback(() => {
    invoke<UserConfig>("get_config")
      .then((c) => {
        setUserConfig(c);
        setNickError(validateUsername(c.username, nickRules));
      })
      .catch(() => { });
  }, [nickRulesKey]);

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

    const unBanned = listen<string>("hwid-banned", (e) => {
      let parsed: BanInfo;
      try {
        parsed = JSON.parse(e.payload) as BanInfo;
      } catch {
        parsed = { nicks: e.payload };
      }
      setBan(parsed);
      setBanNoticeOpen(true);
    });

    return () => {
      unProgress.then((f) => f());
      unError.then((f) => f());
      unClosed.then((f) => f());
      unBanned.then((f) => f());
    };
  }, [reloadConfig]);

  // Молчание сервера баном не считается: null означает и «не заблокирован», и
  // «не дозвонились», а объявлять человека забаненным из-за обрыва связи нельзя.
  useEffect(() => {
    if (SIMULATED_BAN) return;
    let alive = true;
    const nick = userConfig.username.trim();
    const ask = () => {
      invoke<BanInfo | null>("check_device_ban", { nick })
        .then((found) => { if (alive) setBan(found ?? null); })
        .catch(() => { });
    };
    const firstAsk = setTimeout(ask, BAN_CHECK_DEBOUNCE_MS);
    const id = setInterval(ask, banRecheckSec * 1000);
    return () => {
      alive = false;
      clearTimeout(firstAsk);
      clearInterval(id);
    };
  }, [userConfig.username, banRecheckSec]);

  const setNick = useCallback(
    (value: string) => {
      setUserConfig((prev) => {
        const updated = { ...prev, username: value };
        const err = validateUsername(value, nickRules);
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
    [nickRulesKey],
  );

  const play = useCallback(async () => {
    if (ban) {
      setBanNoticeOpen(true);
      return;
    }
    // Повторный запуск при уже идущей подготовке или работающей игре пишет в те
    // же файлы сборки, которые держит открытыми JVM. Запись падала с «Отказано в
    // доступе», и игрок получал жалобу на права вместо отказа по существу.
    //
    // A repeated launch while the preparation is running or the game is up
    // writes into the same pack files the JVM holds open. The write failed with
    // "access denied", and the player got a complaint about permissions instead
    // of a refusal on the merits.
    if (status === "loading" || status === "launched") return;
    const err = validateUsername(userConfig.username, nickRules);
    if (err || !userConfig.username.trim()) {
      setErrorModal(err || uiText("nick.empty", "Введите никнейм перед запуском"));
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
  }, [userConfig.username, ban, status, nickRulesKey]);

  const openBanNotice = useCallback(() => setBanNoticeOpen(true), []);
  const closeBanNotice = useCallback(() => setBanNoticeOpen(false), []);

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
      canPlay: !isLoading && !isLaunched && nickValid && !ban,
      errorModal,
      crashModal,
      ban,
      banNoticeOpen,
      openBanNotice,
      closeBanNotice,
      setErrorModal,
      setCrashModal,
      setNick,
      reloadConfig,
      play,
      quit,
    };
  }, [status, progress, userConfig, nickError, errorModal, crashModal, ban,
      banNoticeOpen, openBanNotice, closeBanNotice,
      setNick, reloadConfig, play, quit]);

  return <LaunchCtx.Provider value={value}>{children}</LaunchCtx.Provider>;
};

export const useLaunch = (): LaunchValue => {
  const ctx = useContext(LaunchCtx);
  if (!ctx) throw new Error("useLaunch вне LaunchProvider");
  return ctx;
};
