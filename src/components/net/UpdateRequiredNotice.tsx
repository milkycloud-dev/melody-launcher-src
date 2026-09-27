import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Portal } from "../Portal";
import { openExternalSafely } from "../../utils/safeOpen";
import { useUiText } from "../../context/UiTextContext";

type Props = { minVersion: string; onClose: () => void };

export default function UpdateRequiredNotice({ minVersion, onClose }: Props) {
  const { t, link } = useUiText();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const update = async () => {
    setBusy(true);
    setError("");
    try {
      await invoke("do_launcher_update");
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Portal>
      <div className="fixed inset-0 z-[2200] flex items-center justify-center bg-black/80 backdrop-blur-md p-6">
        <div
          role="dialog"
          aria-modal="true"
          className="w-[32rem] max-w-full rounded-3xl p-7 flex flex-col gap-4"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: "1px solid rgba(56,189,248,.45)",
            boxShadow: "0 24px 64px rgba(0,0,0,.60), inset 0 1px 0 rgba(255,255,255,.20)",
          }}
        >
          <h2 className="font-bold text-lg text-sky-300">
            {t("update.required.title", "Нужна новая версия лаунчера")}
          </h2>
          <p className="text-sm text-gray-200 leading-relaxed">
            {t(
              "update.required.body",
              "Сервер больше не пускает эту версию. Обновление займёт минуту, лаунчер перезапустится сам.",
            )}
            {minVersion ? ` ${t("update.required.min", "Нужна версия")} ${minVersion} ${t("update.required.orNewer", "или новее")}.` : ""}
          </p>
          {error ? (
            <p className="text-[12px] text-red-300 rounded-xl border border-red-500/30 bg-red-500/10 px-3 py-2">
              {error}
            </p>
          ) : null}
          <div className="flex gap-3">
            <button
              onClick={onClose}
              className="flex-1 py-3 rounded-2xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/5 transition-colors cursor-pointer"
            >
              {t("common.later", "Позже")}
            </button>
            <button
              onClick={() => openExternalSafely(link("download", "https://notebuns.inflexus.world"))}
              className="flex-1 py-3 rounded-2xl text-[13px] text-gray-200 border border-white/15 hover:bg-white/5 transition-colors cursor-pointer"
            >
              {t("update.required.site", "Скачать с сайта")}
            </button>
            <button
              onClick={update}
              disabled={busy}
              className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white bg-sky-600 hover:bg-sky-500 disabled:opacity-60 transition-colors cursor-pointer"
            >
              {busy ? t("update.required.busy", "Обновляем...") : t("update.required.now", "Обновить")}
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
}
