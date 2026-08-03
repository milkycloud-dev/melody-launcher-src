import { useEffect, useState } from "react";
import { useUiText } from "../../context/UiTextContext";

const OfflineNotice = () => {
  const { t } = useUiText();
  const [offline, setOffline] = useState(!navigator.onLine);

  useEffect(() => {
    const up = () => setOffline(false);
    const down = () => setOffline(true);
    window.addEventListener("online", up);
    window.addEventListener("offline", down);
    return () => {
      window.removeEventListener("online", up);
      window.removeEventListener("offline", down);
    };
  }, []);

  if (!offline) return null;

  return (
    <div
      role="status"
      className="absolute top-3 left-1/2 -translate-x-1/2 z-[1500] flex items-center gap-2.5 px-4 py-2 rounded-2xl"
      style={{
        background: "rgba(239,68,68,.16)",
        border: "1px solid rgba(239,68,68,.45)",
        backdropFilter: "var(--glass-blur-thin)",
        WebkitBackdropFilter: "var(--glass-blur-thin)",
        boxShadow: "0 8px 24px rgba(0,0,0,.35)",
      }}
    >
      <span className="text-base">⚠</span>
      <div className="flex flex-col leading-tight">
        <span className="text-[13px] font-semibold text-red-100">
          {t("offline.title", "Нет подключения к интернету")}
        </span>
        <span className="text-[11px] text-red-200/80">
          {t("offline.text",
            "Лаунчеру нужен интернет: без него не проверить обновления сборки "
            + "и не получить разрешение на вход.")}
        </span>
      </div>
    </div>
  );
};

export default OfflineNotice;
