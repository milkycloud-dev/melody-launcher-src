// =============================================================================
// Список изменений / Changelog modal
// =============================================================================
//
// Список версий подтягивается с GitHub на лету, поэтому его можно править без
// выпуска новой сборки лаунчера: достаточно обновить changelog.json в
// репозитории. При недоступности сети показывается понятная ошибка, а не
// пустое окно.
//
// The version list is fetched from GitHub at runtime, so it can be edited
// without shipping a new launcher build: updating changelog.json in the
// repository is enough. When the network is unavailable a clear error is shown
// instead of an empty window.
// =============================================================================

import { useEffect, useState } from "react";
import { IoClose } from "react-icons/io5";
import { CgSpinner } from "react-icons/cg";
import { FaTelegram } from "react-icons/fa6";
import { Portal } from "../Portal";
import { useUiText } from "../../context/UiTextContext";
import { openExternalSafely } from "../../utils/safeOpen";

/** Одна версия в списке изменений / A single version entry */
type ChangelogVersion = {
  version: string;
  date: string;
  author: string;
  /** Короткий заголовок версии / Short version headline */
  title?: string;
  /** Крупный релиз — отмечается в списке / Major release, marked in the list */
  highlight?: boolean;
  changes: string[];
};

type ChangelogFile = {
  maintainer?: string;
  /** Ссылка на Telegram автора — редактируется в changelog.json без пересборки
   *  Author's Telegram link — edited in changelog.json without a rebuild */
  telegram?: string;
  versions: ChangelogVersion[];
};

/**
 * Адрес файла со списком изменений. Кэш обходится параметром `?t=`, иначе
 * GitHub отдаёт устаревшую копию из CDN и игрок не увидит свежие записи.
 *
 * Changelog file URL. The cache is bypassed via `?t=`, otherwise GitHub serves
 * a stale CDN copy and the player never sees fresh entries.
 */
const CHANGELOG_FALLBACK = [
  "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/changelog.json",
  "https://download.inflexus.world/changelog.json",
];

type Props = {
  open: boolean;
  onClose: () => void;
  /** Версия текущей сборки — подсвечивается в списке / Current build version, highlighted in the list */
  currentVersion: string;
};

const ChangelogModal = ({ open, onClose, currentVersion }: Props) => {
  const { mirrors, t } = useUiText();
  const [versions, setVersions] = useState<ChangelogVersion[] | null>(null);
  const [telegram, setTelegram] = useState("");
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!open) return;

    // Флаг защищает от установки состояния после закрытия окна.
    // The flag guards against setting state after the window is closed.
    let active = true;
    setLoading(true);
    setError("");

    const sources = [...mirrors("changelog"), ...CHANGELOG_FALLBACK];

    (async () => {
      for (const source of sources) {
        try {
          const response = await fetch(`${source}?t=${Date.now()}`);
          if (!response.ok) continue;
          const data = (await response.json()) as ChangelogFile;
          if (!active) return;
          setVersions(Array.isArray(data.versions) ? data.versions : []);
          setTelegram(typeof data.telegram === "string" ? data.telegram : "");
          setLoading(false);
          return;
        } catch {
          continue;
        }
      }
      if (!active) return;
      setError(t("changelog.error",
        "Не удалось загрузить список изменений. Проверьте подключение."));
      setLoading(false);
    })();

    return () => {
      active = false;
    };
  }, [open, mirrors, t]);

  // Escape закрывает окно / Escape closes the window
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <Portal>
      <div
        className="fixed inset-0 z-[9999] flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
        onClick={onClose}
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("changelog.title", "Список изменений")}
          className="w-[34rem] max-w-full max-h-[80vh] flex flex-col rounded-2xl bg-[#1B1B1F] border border-sky-500/25 shadow-[0_0_50px_rgba(14,165,233,0.18)] overflow-hidden"
          onClick={(e) => e.stopPropagation()}
        >
          {/* Заголовок / Header */}
          <div className="flex items-center justify-between px-5 py-4 border-b border-white/5 shrink-0">
            <div className="flex flex-col">
              <span className="text-sm font-bold text-white tracking-wide">
                {t("changelog.title", "Список изменений")}
              </span>
              <span className="text-[10px] text-gray-500 tracking-wider mt-0.5">
                NoteBuns Launcher
              </span>
            </div>
            <button
              onClick={onClose}
              aria-label={t("common.close", "Закрыть")}
              className="text-gray-500 hover:text-white transition-colors cursor-pointer p-1 rounded-lg hover:bg-white/5"
            >
              <IoClose className="text-xl" />
            </button>
          </div>

          {/* Содержимое / Body */}
          <div className="overflow-y-auto px-5 py-4 flex-1">
            {loading && (
              <div className="flex items-center justify-center gap-2 py-10 text-gray-500">
                <CgSpinner className="animate-spin text-lg" />
                <span className="text-xs">{t("common.loading", "Загрузка…")}</span>
              </div>
            )}

            {!loading && error && (
              <p className="text-xs text-red-300/90 text-center py-10 leading-relaxed">
                {error}
              </p>
            )}

            {!loading && !error && versions && versions.length === 0 && (
              <p className="text-xs text-gray-500 text-center py-10">
                {t("changelog.empty", "Записей пока нет.")}
              </p>
            )}

            {!loading &&
              !error &&
              versions?.map((entry) => {
                const isCurrent = entry.version === currentVersion;
                return (
                  <div
                    key={entry.version}
                    className={`mb-4 last:mb-1 rounded-xl border p-3.5 transition-colors ${
                      isCurrent
                        ? "bg-sky-500/[0.07] border-sky-500/25"
                        : "bg-white/[0.02] border-white/5"
                    }`}
                  >
                    {/* Строка версии / Version row */}
                    <div className="flex items-baseline gap-2 flex-wrap">
                      <span
                        className={`text-xs font-bold tracking-wide ${
                          isCurrent ? "text-sky-400" : "text-gray-300"
                        }`}
                      >
                        v{entry.version}
                      </span>
                      {isCurrent && (
                        <span className="text-[9px] font-semibold uppercase tracking-wider text-sky-300 bg-sky-500/15 border border-sky-500/30 px-1.5 py-[1px] rounded-full">
                          {t("changelog.installed", "установлена")}
                        </span>
                      )}
                      {entry.highlight && !isCurrent && (
                        <span className="text-[9px] font-semibold uppercase tracking-wider text-gray-400 bg-white/5 border border-white/10 px-1.5 py-[1px] rounded-full">
                          {t("changelog.major", "крупное")}
                        </span>
                      )}
                      <span className="text-[10px] text-gray-600 ml-auto tabular-nums">
                        {entry.date}
                      </span>
                    </div>

                    {/* Заголовок версии / Version headline */}
                    {entry.title && (
                      <p className="text-[11px] text-gray-300 font-medium mt-1.5 mb-2.5">
                        {entry.title}
                      </p>
                    )}

                    {/* Пункты / Entries */}
                    <ul className={`flex flex-col gap-1.5 ${entry.title ? "" : "mt-2.5"}`}>
                      {entry.changes.map((change, i) => (
                        <li
                          key={i}
                          className="flex gap-2 text-[11px] leading-relaxed text-gray-400"
                        >
                          <span className="text-sky-500/70 shrink-0 mt-[1px]">•</span>
                          <span>{change}</span>
                        </li>
                      ))}
                    </ul>

                    {entry.author && (
                      <div className="flex items-center gap-1.5 text-[10px] text-gray-400/90 mt-2.5 pt-2 border-t border-white/5">
                        <span>{t("changelog.author", "Автор: {author}", { author: entry.author })}</span>
                        {telegram && (
                          <button
                            onClick={() => openExternalSafely(telegram)}
                            title={t("changelog.author_telegram", "Telegram автора")}
                            aria-label={t("changelog.author_telegram", "Telegram автора")}
                            className="text-sky-400/70 hover:text-sky-400 transition-colors cursor-pointer bg-transparent border-0 p-0 leading-none"
                          >
                            <FaTelegram className="text-[11px]" />
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
          </div>

        </div>
      </div>
    </Portal>
  );
};

export default ChangelogModal;
