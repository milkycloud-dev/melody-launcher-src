// =============================================================================
// Может ли лаунчер получить свои данные / Can the launcher get its own data
// =============================================================================
//
// Проверка живёт в общем состоянии, потому что её ответ нужен в двух местах
// сразу: окно с объяснением рисует главный экран, а кнопку «Играть» гасит
// нижняя панель.
//
// Правило простое и без середины. Пока ответа нет — играть нельзя, кнопка
// говорит «Проверка». Данные получены, пусть даже с запасного зеркала —
// играть можно, но окно всё равно покажется: человек должен знать, что связь с
// основным сервером потеряна. Данных нет вовсе — играть нельзя, потому что
// лаунчер не знает ни настроек, ни версии, и запуск в такой слепоте кончится
// отказом у двери или сломанной сборкой.
// =============================================================================

import { uiText } from "./UiTextContext";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import type { UpdateAccess } from "../utils/updateAccess";

/// checking — ответа ещё нет, играть рано.
/// ok — GitHub отвечает, данные свежие.
/// fallback — GitHub молчит, но данные пришли с запасного зеркала.
/// blocked — данных нет ниоткуда.
export type AccessState = "checking" | "ok" | "fallback" | "blocked";

/// Сколько раз лаунчер спросит целиком, прежде чем поверить в отказ. Внутри
/// каждой попытки Rust успевает обойти узлы GitHub по четыре раза.
const FULL_ATTEMPTS = 4;

/// Пауза между попытками. Секунды, а не мгновения: сорвавшейся связи нужно
/// время, чтобы подняться.
const ATTEMPT_PAUSE_MS = 3_000;

type Value = {
  access: UpdateAccess | null;
  state: AccessState;
  /// Данные получены — запуск игры разрешён.
  dataReady: boolean;
  checking: boolean;
  attempt: number;
  noticeOpen: boolean;
  recheck: () => void;
  openNotice: () => void;
  closeNotice: () => void;
};

const Ctx = createContext<Value | null>(null);

export function accessStateOf(access: UpdateAccess | null): AccessState {
  if (!access) return "checking";
  if (!access.known) return "blocked";
  return access.github ? "ok" : "fallback";
}

/// Отладочные состояния: посмотреть на окна, не отключая себе сеть. Только в
/// отладочном запуске — в релизе условие ложная константа, и блок вырезается.
const SIM = import.meta.env.DEV ? import.meta.env.VITE_SIM_NO_GITHUB : undefined;

function simulate(found: UpdateAccess): UpdateAccess {
  if (SIM === "fallback") {
    return { ...found, github: false, known: true, detail: uiText("access.github_silent", "проверка окна: github.com молчит") };
  }
  if (SIM === "1" || SIM === "blocked") {
    return {
      ...found,
      github: false,
      known: false,
      latest: "",
      newer: false,
      detail: uiText("access.no_data", "проверка окна: данные не получены ниоткуда"),
    };
  }
  return found;
}

export const UpdateAccessProvider = ({ children }: { children: ReactNode }) => {
  const [access, setAccess] = useState<UpdateAccess | null>(null);
  const [checking, setChecking] = useState(true);
  const [attempt, setAttempt] = useState(0);
  const [noticeOpen, setNoticeOpen] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const alive = useRef(true);

  const ask = useCallback(async (left: number, tried: number) => {
    setChecking(true);
    setAttempt(tried + 1);
    let found: UpdateAccess | null = null;
    try {
      found = simulate(await invoke<UpdateAccess>("check_update_access"));
    } catch {
      found = null;
    }
    if (!alive.current) return;

    // Повторяем только полный провал: данные с запасного зеркала — уже ответ,
    // и тянуть с ним человека нечего.
    const settled = Boolean(found && found.known);
    if (settled || left <= 1) {
      setAccess(
        found ?? {
          github: false,
          known: false,
          latest: "",
          current: "",
          newer: false,
          detail: uiText("access.check_failed", "проверка не выполнилась"),
        },
      );
      setChecking(false);
      return;
    }
    timer.current = setTimeout(() => void ask(left - 1, tried + 1), ATTEMPT_PAUSE_MS);
  }, []);

  const recheck = useCallback(() => {
    if (timer.current) clearTimeout(timer.current);
    setDismissed(false);
    void ask(FULL_ATTEMPTS, 0);
  }, [ask]);

  useEffect(() => {
    alive.current = true;
    void ask(FULL_ATTEMPTS, 0);
    // Связь могла появиться уже после запуска — тогда спрашиваем заново, иначе
    // окно висело бы у того, у кого всё давно наладилось.
    const again = () => recheck();
    window.addEventListener("online", again);
    return () => {
      alive.current = false;
      window.removeEventListener("online", again);
      if (timer.current) clearTimeout(timer.current);
    };
    // recheck и ask стабильны, перезапускать проверку на каждый рендер нельзя.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const state = accessStateOf(checking && !access ? null : access);

  // Окно показывается само, как только выяснилось, что связи с основным
  // сервером нет — и при каждом запуске лаунчера, пока это так.
  useEffect(() => {
    if (checking || dismissed) return;
    setNoticeOpen(state === "blocked" || state === "fallback");
  }, [state, checking, dismissed]);

  const value = useMemo<Value>(
    () => ({
      access,
      state,
      dataReady: state === "ok" || state === "fallback",
      checking,
      attempt,
      noticeOpen,
      recheck,
      openNotice: () => {
        setDismissed(false);
        setNoticeOpen(true);
      },
      closeNotice: () => {
        setDismissed(true);
        setNoticeOpen(false);
      },
    }),
    [access, state, checking, attempt, noticeOpen, recheck],
  );

  return <Ctx.Provider value={value}>{children}</Ctx.Provider>;
};

export const useUpdateAccess = (): Value => {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useUpdateAccess вне UpdateAccessProvider");
  return ctx;
};
