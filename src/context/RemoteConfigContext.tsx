// =============================================================================
// Контекст серверных настроек / Remote Config Context
// =============================================================================
//
// ЗАЧЕМ ЭТО НУЖНО (объяснение для новичков):
// Раньше каждая часть интерфейса (боковая панель, шапка, слайдер) сама читала
// НАСТРОЙКИ ИЗ ЛОКАЛЬНОГО КЭША при запуске (`get_remote_config`), а свежие настройки
// с сервера скачивались параллельно (`fetch_remote_settings`), но результат никому
// не передавался. Из-за этого новые ссылки/фоны применялись только при СЛЕДУЮЩЕМ
// запуске лаунчера («отставание на один запуск»).
//
// Теперь один общий контекст:
//   1) МГНОВЕННО отдаёт кэшированные настройки (интерфейс сразу не пустой);
//   2) параллельно скачивает свежие с сервера и, как только они пришли,
//      ОБНОВЛЯЕТ состояние — все подписанные компоненты перерисовываются сразу,
//      без перезапуска.
//
// WHY THIS EXISTS (for beginners):
// Previously each UI part (sidebar, header, slider) read settings FROM THE LOCAL
// CACHE on start (`get_remote_config`), while fresh settings were downloaded in
// parallel (`fetch_remote_settings`) but the result was never shared. As a result
// new links/backgrounds only applied on the NEXT launch ("one-launch delay").
//
// Now a single shared context:
//   1) INSTANTLY returns cached settings (UI isn't empty at start);
//   2) downloads fresh ones in parallel and, once they arrive, UPDATES the state —
//      all subscribed components re-render immediately, no restart needed.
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

// Полный тип серверных настроек (read-only). Компоненты берут нужные им поля.
// Full remote settings type (read-only). Components pick the fields they need.
export type RemoteConfig = {
  link_telegram: string;
  link_discord: string;
  link_shop: string;
  link_news: string;
  enable_news: boolean;
  config_mirrors?: string[];
  backdrops?: { name?: string; image?: string; position?: string }[];
  backdrop_interval?: number;
  ui_mirrors: string[];
  launcher_bg: string;
  launcher_logo: string;
  java_args: string;
};

// Значения по умолчанию (пока не пришли ни кэш, ни сеть).
// Default values (until neither cache nor network has arrived).
export const DEFAULT_REMOTE_CONFIG: RemoteConfig = {
  link_telegram: "https://t.me/inflexus",
  link_discord: "https://discord.gg/KZhbk2UeQz",
  link_shop: "",
  link_news: "",
  enable_news: true,
  ui_mirrors: [],
  launcher_bg: "",
  launcher_logo: "",
  java_args: "",
};

type RemoteConfigContextValue = {
  config: RemoteConfig;
  // true, пока идёт первое скачивание свежих настроек с сервера
  // true while the first fresh download from the server is in progress
  loading: boolean;
  // Принудительно перечитать настройки с сервера / Force a re-fetch from the server
  refresh: () => Promise<void>;
};

const RemoteConfigContext = createContext<RemoteConfigContextValue | undefined>(
  undefined,
);

export function RemoteConfigProvider({ children }: { children: ReactNode }) {
  const [config, setConfig] = useState<RemoteConfig>(DEFAULT_REMOTE_CONFIG);
  const [loading, setLoading] = useState(true);

  // Объединяем частичный ответ с дефолтами, чтобы отсутствующие поля не «схлопывались».
  // Merge a partial response with defaults so missing fields don't collapse.
  const applyConfig = useCallback((incoming: Partial<RemoteConfig> | null) => {
    if (!incoming) return;
    setConfig((prev) => ({ ...prev, ...incoming }));
  }, []);

  // Скачать свежие настройки с сервера (GitHub → сервер, делает Rust).
  // Download fresh settings from the server (GitHub → server, done by Rust).
  const refresh = useCallback(async () => {
    try {
      const fresh = await invoke<RemoteConfig>("fetch_remote_settings");
      applyConfig(fresh);
    } catch (err) {
      console.error("Не удалось обновить настройки с сервера:", err);
    } finally {
      setLoading(false);
    }
  }, [applyConfig]);

  useEffect(() => {
    // Шаг 1: мгновенно показываем кэш (быстрый локальный вызов).
    // Step 1: instantly show the cache (fast local call).
    invoke<RemoteConfig>("get_remote_config")
      .then((cached) => applyConfig(cached))
      .catch(() => {});

    // Шаг 2: параллельно тянем свежие настройки и обновляем интерфейс на лету.
    // Step 2: fetch fresh settings in parallel and update the UI on the fly.
    void refresh();
  }, [applyConfig, refresh]);

  const value = useMemo<RemoteConfigContextValue>(
    () => ({ config, loading, refresh }),
    [config, loading, refresh],
  );

  return (
    <RemoteConfigContext.Provider value={value}>
      {children}
    </RemoteConfigContext.Provider>
  );
}

// Хук доступа к серверным настройкам из любого компонента.
// Hook to access remote settings from any component.
export function useRemoteConfig(): RemoteConfigContextValue {
  const ctx = useContext(RemoteConfigContext);
  if (!ctx) {
    throw new Error("useRemoteConfig должен использоваться внутри RemoteConfigProvider");
  }
  return ctx;
}
