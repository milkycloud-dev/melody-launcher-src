// =============================================================================
// Тексты интерфейса / Interface strings
// =============================================================================
//
// Любую надпись и любой адрес можно поменять файлом с сервера, не пересобирая
// лаунчер. Устроено как подмена поверх встроенных значений, а не как замена их:
// вызов всегда несёт запасной текст рядом с ключом.
//
//     t("dock.play", "Играть")
//
// Так надпись невозможно потерять. Нет файла, нет ключа, битый JSON, нет сети:
// человек видит ровно то же, что видел бы без всей этой машинерии. Обратный
// порядок (ключи в коде, тексты только в файле) означал бы, что одна сетевая
// ошибка превращает интерфейс в список идентификаторов.
//
// Any caption and any address can be changed by a file from the server without
// rebuilding the launcher. It is built as an overlay on top of the built-in
// values rather than a replacement for them: every call carries its fallback
// text next to the key.
//
//     t("dock.play", "Играть")
//
// A caption therefore cannot be lost. No file, no key, broken JSON, no network:
// the person sees exactly what they would have seen without any of this
// machinery. The reverse arrangement (keys in the code, text only in the file)
// would mean one network error turns the interface into a list of identifiers.
// =============================================================================

import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  type ReactNode,
} from "react";
import { useLive } from "./LiveContext";

type UiText = {
  version: number;
  strings: Record<string, string>;
  links: Record<string, string>;
  endpoints: Record<string, string>;
  mirrorSets: Record<string, string[]>;
};

const EMPTY: UiText = {
  version: 0,
  strings: {},
  links: {},
  endpoints: {},
  mirrorSets: {},
};

export type TextVars = Record<string, string | number>;

export function fillText(text: string, vars?: TextVars): string {
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) =>
    Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : whole,
  );
}

let sharedStrings: Record<string, string> = {};

export function uiText(key: string, fallback: string, vars?: TextVars): string {
  const v = sharedStrings[key];
  return fillText(typeof v === "string" && v.trim() ? v : fallback, vars);
}

type UiValue = {
  /// Надпись по ключу; второй аргумент показывается без файла.
  /// A caption by key; the second argument is what to show without the file.
  t: (key: string, fallback: string, vars?: TextVars) => string;
  /// Адрес по ключу. Принимается только http(s): подменённая ссылка уводит
  /// человека из лаунчера, и пускать туда что попало нельзя.
  /// An address by key. Only http(s) is accepted: a swapped link takes the
  /// person out of the launcher, and anything at all must not be allowed there.
  link: (key: string, fallback: string) => string;
  endpoint: (key: string, fallback: string) => string;
  mirrors: (key: string) => string[];
  version: number;
};

const UiCtx = createContext<UiValue>({
  t: (_k, fallback, vars) => fillText(fallback, vars),
  link: (_k, fallback) => fallback,
  endpoint: (_k, fallback) => fallback,
  mirrors: () => [],
  version: 0,
});

function strings(value: unknown): Record<string, string> {
  if (!value || typeof value !== "object" || Array.isArray(value)) return {};
  const out: Record<string, string> = {};
  for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
    if (typeof v === "string") out[k] = v;
  }
  return out;
}

function lists(value: unknown): Record<string, string[]> {
  if (!value || typeof value !== "object" || Array.isArray(value)) return {};
  const out: Record<string, string[]> = {};
  for (const [k, v] of Object.entries(value as Record<string, unknown>)) {
    if (Array.isArray(v)) out[k] = v.filter((u): u is string => typeof u === "string");
  }
  return out;
}

export const UiTextProvider = ({ children }: { children: ReactNode }) => {
  const live = useLive();
  const ui = useMemo<UiText>(() => {
    if (!live) return EMPTY;
    return {
      version: typeof live.revision === "number" ? live.revision : 0,
      strings: strings(live.ui ?? live.strings),
      links: strings(live.links),
      endpoints: strings(live.endpoints),
      mirrorSets: lists(live.mirrors),
    };
  }, [live]);

  sharedStrings = ui.strings;
  const t = useCallback(
    (key: string, fallback: string, vars?: TextVars) => {
      const v = ui.strings[key];
      // Пустая строка в файле значит «оставить как есть», а не «стереть
      // надпись»: пустая кнопка выглядит как поломка.
      // An empty string in the file means "leave as is" rather than "erase the
      // caption": an empty button looks like a fault.
      return fillText(typeof v === "string" && v.trim() ? v : fallback, vars);
    },
    [ui.strings],
  );

  const link = useCallback(
    (key: string, fallback: string) => {
      const v = ui.links[key];
      if (typeof v !== "string") return fallback;
      const trimmed = v.trim();
      return /^https?:\/\//i.test(trimmed) ? trimmed : fallback;
    },
    [ui.links],
  );

  const endpoint = useCallback(
    (key: string, fallback: string) => {
      const v = ui.endpoints[key];
      if (typeof v !== "string") return fallback;
      const trimmed = v.trim().replace(/\/+$/, "");
      return /^https:\/\//i.test(trimmed) ? trimmed : fallback;
    },
    [ui.endpoints],
  );

  const mirrorsFor = useCallback(
    (key: string) => {
      const list = ui.mirrorSets[key];
      return Array.isArray(list)
        ? list.filter((u) => typeof u === "string" && /^https:\/\//i.test(u))
        : [];
    },
    [ui.mirrorSets],
  );

  const value = useMemo(
    () => ({ t, link, endpoint, mirrors: mirrorsFor, version: ui.version }),
    [t, link, endpoint, mirrorsFor, ui.version],
  );

  return <UiCtx.Provider value={value}>{children}</UiCtx.Provider>;
};

export const useUiText = (): UiValue => useContext(UiCtx);
