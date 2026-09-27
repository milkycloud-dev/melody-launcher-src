// =============================================================================
// Уведомление и соглашения / Notice and agreements
// =============================================================================
//
// Согласие спрашивается РОВНО ОДИН РАЗ. Отметка о принятии хранится в
// config.json (security_notice_accepted) и не привязана к номеру версии:
// иначе каждое обновление снова требовало бы согласия у тех, кто уже дал его.
//
// Второй режим — просмотр: игрок открывает тот же текст из бокового меню,
// когда захочет перечитать. Тогда кнопок согласия нет, только «Закрыть».
//
// Consent is asked EXACTLY ONCE. The acknowledgement flag lives in config.json
// (security_notice_accepted) and is not tied to a version number: otherwise
// every update would ask again from people who had already agreed.
//
// The second mode is review: the player opens the same text from the sidebar
// whenever they want to re-read it. Then there are no consent buttons, only
// "Close".
// =============================================================================

import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { exit } from "@tauri-apps/plugin-process";
import { Portal } from "../Portal";
import { openExternalSafely } from "../../utils/safeOpen";
import { useUiText } from "../../context/UiTextContext";

/** Текст приходит с сервера (GDPR.json), правится без пересборки лаунчера.
 *  The text comes from the server (GDPR.json), editable without a rebuild. */
export type SecurityNotice = {
  enabled: boolean;
  version: number;
  title: string;
  rules: { title: string; subtitle: string; items: string[] };
  privacy: { title: string; paragraphs: string[] };
  support: { text: string; url: string };
  ui: { accept_label: string; decline_label: string };
};

type Props = {
  open: boolean;
  notice: SecurityNotice | null;
  /** "consent" — первый показ с кнопками; "review" — перечитывание из меню.
   *  "consent" is the first showing with buttons; "review" is a re-read. */
  mode: "consent" | "review";
  /** Вызывается после записи отметки или закрытия просмотра.
   *  Called after the flag is stored or the review is closed. */
  onClose: () => void;
};

const SecurityNoticeModal = ({ open, notice, mode, onClose }: Props) => {
  const { t } = useUiText();
  const [busy, setBusy] = useState(false);

  // Пока текст не загружен — не рисуем ничего: показать пустую рамку хуже,
  // чем показать окно на полсекунды позже.
  // Nothing is rendered until the text has loaded: an empty frame is worse
  // than showing the window half a second later.
  if (!open || !notice) return null;

  const accept = async () => {
    if (busy) return;
    setBusy(true);
    try {
      // Читаем текущий конфиг и возвращаем его целиком: сохранение принимает
      // всю структуру, и отправка частичной затёрла бы остальные настройки.
      // Read the current config and send it back whole: saving takes the entire
      // structure, and a partial payload would wipe the other settings.
      const config = await invoke<Record<string, unknown>>("get_config");
      await invoke("save_config", {
        config: { ...config, security_notice_accepted: true },
      });
      await invoke("mark_notice_accepted");
      onClose();
    } catch (err) {
      // Не удалось записать — окно закрывать нельзя, иначе игрок пройдёт
      // дальше, а при следующем запуске увидит его снова.
      // On a write failure the window must stay: otherwise the player proceeds
      // now and sees it again on the next start.
      console.error("[SecurityNotice] Не удалось сохранить отметку:", err);
      setBusy(false);
    }
  };

  const decline = async () => {
    await exit(0);
  };

  return (
    <Portal>
      <div className="fixed inset-0 z-[10000] flex items-center justify-center bg-black/85 backdrop-blur-sm p-4">
        <div
          role="dialog"
          aria-modal="true"
          aria-label={notice.title}
          className="w-[42rem] max-w-full max-h-[90vh] flex flex-col rounded-2xl bg-[#16181D] border border-sky-500/25 shadow-[0_0_70px_rgba(14,165,233,0.18)] overflow-hidden"
        >
          <div className="px-7 py-5 border-b border-white/[0.07] shrink-0">
            <h2 className="text-base font-bold text-white tracking-wide">
              {notice.title}
            </h2>
          </div>

          {/* Прокручивается только текст — заголовок и кнопки остаются на виду.
              Only the text scrolls — the header and buttons stay in sight. */}
          <div className="overflow-y-auto px-7 py-6 flex-1 flex flex-col gap-7">
            {notice.rules?.items?.length > 0 && (
              <section className="flex flex-col gap-3">
                <h3 className="text-[13px] font-bold text-sky-300 tracking-wide">
                  {notice.rules.title}
                </h3>
                {notice.rules.subtitle && (
                  <p className="text-[13px] text-gray-400">
                    {notice.rules.subtitle}
                  </p>
                )}
                <ul className="flex flex-col gap-2.5">
                  {notice.rules.items.map((item, i) => {
                    // Пункты с предупреждением — не запреты, а оговорки о правах
                    // администрации. Разделяем их визуально, иначе список
                    // читается как один сплошной перечень.
                    // Warning items are not prohibitions but caveats about the
                    // administration's rights. They are separated visually,
                    // otherwise the list reads as one undifferentiated block.
                    const isWarning = item.trimStart().startsWith("⚠");
                    return (
                      <li
                        key={i}
                        className={
                          isWarning
                            ? "rounded-lg bg-amber-500/[0.07] border border-amber-500/20 px-3.5 py-2.5 text-[12.5px] leading-[1.65] text-amber-200/90"
                            : "text-[13px] leading-[1.7] text-gray-200"
                        }
                      >
                        {item}
                      </li>
                    );
                  })}
                </ul>
              </section>
            )}

            {notice.privacy?.paragraphs?.length > 0 && (
              <section className="flex flex-col gap-3">
                <h3 className="text-[13px] font-bold text-sky-300 tracking-wide">
                  {notice.privacy.title}
                </h3>
                {notice.privacy.paragraphs.map((text, i) => (
                  <p key={i} className="text-[13px] leading-[1.7] text-gray-300">
                    {text}
                  </p>
                ))}
              </section>
            )}

            {notice.support?.url && (
              <section className="border-t border-white/[0.07]">
                <p className="text-[12.5px] leading-[1.7] text-gray-400 pt-4">
                  {notice.support.text}{" "}
                  <button
                    onClick={() => openExternalSafely(notice.support.url)}
                    className="text-sky-400 hover:text-sky-300 underline underline-offset-2 bg-transparent border-0 p-0 cursor-pointer"
                  >
                    {notice.support.url}
                  </button>
                </p>
              </section>
            )}
          </div>

          <div className="px-7 py-4 border-t border-white/[0.07] shrink-0 flex gap-3 justify-end">
            {mode === "review" ? (
              <button
                onClick={onClose}
                className="px-6 py-2.5 rounded-xl text-xs font-bold bg-sky-500 hover:bg-sky-400 text-black transition-all cursor-pointer"
              >
                {t("common.close", "Закрыть")}
              </button>
            ) : (
              <>
                <button
                  onClick={decline}
                  disabled={busy}
                  className="px-5 py-2.5 rounded-xl text-xs font-semibold text-red-200 border border-red-400/45 bg-red-500/15 hover:bg-red-500/25 transition-all cursor-pointer disabled:opacity-40"
                >
                  {notice.ui?.decline_label || t("notice.decline", "Не принимаю")}
                </button>
                <button
                  onClick={accept}
                  disabled={busy}
                  className="px-5 py-2.5 rounded-xl text-xs font-bold text-white border border-emerald-400/55 bg-emerald-500/25 hover:bg-emerald-500/35 transition-all cursor-pointer disabled:opacity-40"
                >
                  {busy ? t("notice.saving", "Сохранение…") : notice.ui?.accept_label || t("notice.accept", "Принимаю")}
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default SecurityNoticeModal;
