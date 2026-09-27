import { useMemo, useState } from "react";
import { Portal } from "../Portal";
import { useLive } from "../../context/LiveContext";
import { useUiText } from "../../context/UiTextContext";
import { useLaunch } from "../../context/LaunchContext";
import { readAnnouncements, type Announcement } from "../../live/schema";
import { openExternalSafely } from "../../utils/safeOpen";

const SEEN_KEY = "notebuns.announcements.seen";

const LOOK: Record<Announcement["level"], { border: string; header: string; title: string; button: string }> = {
  info: {
    border: "border-sky-500/40",
    header: "bg-sky-500/[0.10] border-sky-500/20",
    title: "text-sky-200",
    button: "bg-sky-500 hover:bg-sky-400 text-black",
  },
  warning: {
    border: "border-amber-500/40",
    header: "bg-amber-500/[0.10] border-amber-500/20",
    title: "text-amber-200",
    button: "bg-amber-400 hover:bg-amber-300 text-black",
  },
  critical: {
    border: "border-red-500/50",
    header: "bg-red-500/[0.12] border-red-500/25",
    title: "text-red-200",
    button: "bg-red-500 hover:bg-red-400 text-white",
  },
};

function readSeen(): string[] {
  try {
    const raw = JSON.parse(localStorage.getItem(SEEN_KEY) || "[]");
    return Array.isArray(raw) ? raw.filter((v): v is string => typeof v === "string") : [];
  } catch {
    return [];
  }
}

function rememberSeen(id: string) {
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify([...readSeen().filter((v) => v !== id), id].slice(-100)));
  } catch {
    return;
  }
}

export default function AnnouncementModal() {
  const live = useLive();
  const { t } = useUiText();
  const { userConfig } = useLaunch();
  const [closed, setClosed] = useState<string[]>([]);
  const pending = useMemo(() => {
    const seen = readSeen();
    return readAnnouncements(live, userConfig.username).filter(
      (a) => !closed.includes(a.id) && (a.everyStart || !seen.includes(a.id)),
    );
  }, [live, userConfig.username, closed]);

  const current = pending[0];
  if (!current) return null;
  const look = LOOK[current.level];
  const close = () => {
    if (!current.everyStart) rememberSeen(current.id);
    setClosed((was) => [...was, current.id]);
  };

  return (
    <Portal>
      <div className="fixed inset-0 z-[10001] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
        <div
          role="dialog"
          aria-modal="true"
          aria-label={current.title || t("announce.title", "Объявление")}
          className={`w-[32rem] max-w-full max-h-full flex flex-col rounded-2xl bg-[#181A20] border ${look.border} overflow-hidden`}
        >
          <div className={`px-6 py-5 border-b ${look.header}`}>
            <h2 className={`text-base font-bold tracking-wide ${look.title}`}>
              {current.title || t("announce.title", "Объявление")}
            </h2>
          </div>
          <div className="px-6 py-5 overflow-y-auto">
            {current.text.split("\n").map((line, i) => (
              <p key={i} className="text-[13px] leading-[1.7] text-gray-200 min-h-[0.5em]">
                {line}
              </p>
            ))}
          </div>
          <div className="px-6 py-4 border-t border-white/[0.07] flex justify-end gap-3">
            {current.url ? (
              <button
                onClick={() => openExternalSafely(current.url)}
                className="px-5 py-2.5 rounded-xl text-xs font-semibold text-gray-200 border border-white/15 hover:bg-white/5 transition-all cursor-pointer"
              >
                {current.urlLabel || t("announce.more", "Подробнее")}
              </button>
            ) : null}
            <button onClick={close} className={`px-6 py-2.5 rounded-xl text-xs font-bold transition-all cursor-pointer ${look.button}`}>
              {current.button || t("common.ok", "Понятно")}
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
}
