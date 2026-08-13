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
// Так надпись невозможно потерять. Нет файла, нет ключа, битый JSON, нет сети —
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
// A caption therefore cannot be lost. No file, no key, broken JSON, no network —
// the person sees exactly what they would have seen without any of this
// machinery. The reverse arrangement (keys in the code, text only in the file)
// would mean one network error turns the interface into a list of identifiers.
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
import { useRemoteConfig } from "./RemoteConfigContext";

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

type UiValue = {
  /// Надпись по ключу; второй аргумент — то, что показать без файла.
  /// A caption by key; the second argument is what to show without the file.
  t: (key: string, fallback: string) => string;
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
  t: (_k, fallback) => fallback,
  link: (_k, fallback) => fallback,
  endpoint: (_k, fallback) => fallback,
  mirrors: () => [],
  version: 0,
});

export const UiTextProvider = ({ children }: { children: ReactNode }) => {
  const [ui, setUi] = useState<UiText>(EMPTY);
  const { config } = useRemoteConfig();

  // Список зеркал приходит из серверных настроек — тем же способом, что и для
  // новостей: сменить адрес файла можно, не трогая лаунчер.
  // The mirror list comes from the server settings, the same way as for the
  // news: the file address can be changed without touching the launcher.
  // Поле называется ui_mirrors — так его присылает сервер. Раньше здесь читался
  // config_mirrors, которого в серверных настройках нет вовсе, поэтому список
  // всегда оказывался пустым и переезд файла не доезжал до лаунчера.
  const configMirrors = useMemo(() => {
    if (Array.isArray(config.ui_mirrors) && config.ui_mirrors.length) {
      return config.ui_mirrors;
    }
    return Array.isArray(config.config_mirrors) ? config.config_mirrors : [];
  }, [config.ui_mirrors, config.config_mirrors]);

  useEffect(() => {
    let alive = true;
    invoke<UiText & { mirrors?: Record<string, string[]> }>("fetch_ui_text", {
      mirrors: configMirrors,
    })
      .then((v) => {
        if (!alive || !v) return;
        setUi({
          version: v.version || 0,
          strings: v.strings || {},
          links: v.links || {},
          endpoints: v.endpoints || {},
          mirrorSets: v.mirrors || {},
        });
      })
      .catch(() => { });
    return () => { alive = false; };
  }, [configMirrors]);

  const t = useCallback(
    (key: string, fallback: string) => {
      const v = ui.strings[key];
      // Пустая строка в файле — это «оставить как есть», а не «стереть
      // надпись»: пустая кнопка выглядит как поломка.
      // An empty string in the file means "leave as is" rather than "erase the
      // caption": an empty button looks like a fault.
      return typeof v === "string" && v.trim() ? v : fallback;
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
