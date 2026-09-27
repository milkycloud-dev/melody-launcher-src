// =============================================================================
// Уведомление о кике / Kick notice
// =============================================================================
//
// Кик — НЕ бан. Он не запрещает вернуться, поэтому окно намеренно отличается от
// окна блокировки: другой цвет, закрывается, кнопка «Играть» остаётся рабочей.
//
// Игру при этом лаунчер закрывает и поднимает себя на передний план. Без этого
// сообщение висело бы за окном игры, а игрок сидел бы на экране отключения, не
// зная ни кто его кикнул, ни за что.
//
// Если бы кик показывали тем же красным неснимаемым окном, игрок решил бы, что
// его забанили, и не стал бы пробовать зайти снова.
//
// Показывается один раз: сервер отдаёт пометку и сразу помечает доставленной.
//
// A kick is NOT a ban. It does not forbid returning, so this window is
// deliberately unlike the block window: different colour, dismissible, and the
// "Play" button keeps working.
//
// Were a kick shown in the same red, undismissible window, the player would
// conclude they had been banned and would not try to join again.
//
// Shown once: the server hands the notice over and marks it delivered.
// =============================================================================

import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { Portal } from "../Portal";
import { useUiText } from "../../context/UiTextContext";

type KickInfo = {
  reason?: string;
  actor?: string;
  at?: string;
};

const KickNoticeModal = () => {
  const { t } = useUiText();
  const [info, setInfo] = useState<KickInfo | null>(null);

  useEffect(() => {
    const un = listen<string>("player-kicked", (e) => {
      try {
        setInfo(JSON.parse(e.payload) as KickInfo);
      } catch {
        setInfo({});
      }
    });
    return () => {
      un.then((f) => f()).catch(() => { });
    };
  }, []);

  if (!info) return null;

  return (
    <Portal>
      <div className="fixed inset-0 z-[10000] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4">
        <div
          role="dialog"
          aria-modal="true"
          aria-label={t("kick.title", "Вас отключили от сервера")}
          className="w-[30rem] max-w-full rounded-2xl bg-[#181A20] border border-amber-500/40 shadow-[0_0_60px_rgba(245,158,11,0.18)] overflow-hidden"
        >
          <div className="bg-amber-500/[0.10] px-6 py-5 border-b border-amber-500/20">
            <div className="flex items-center gap-3">
              <span className="text-2xl leading-none">👋</span>
              <h2 className="text-base font-bold text-amber-200 tracking-wide">
                {t("kick.title", "Вас отключили от сервера")}
              </h2>
            </div>
          </div>

          <div className="px-6 py-5 flex flex-col gap-3">
            {info.reason ? (
              <p className="text-[13px] leading-[1.7] text-gray-200">
                {t("kick.reason", "Причина:")} <span className="text-amber-200">{info.reason}</span>
              </p>
            ) : (
              <p className="text-[13px] leading-[1.7] text-gray-200">
                {t("kick.no_reason", "Причина не указана.")}
              </p>
            )}
            {info.actor ? (
              <p className="text-[12.5px] text-gray-400">
                {t("kick.actor", "Отключил:")} <span className="text-gray-200">{info.actor}</span>
              </p>
            ) : null}

            <div className="rounded-xl bg-emerald-500/[0.07] border border-emerald-500/20 px-4 py-3">
              <p className="text-[12.5px] leading-[1.7] text-emerald-200/90">
                {t("kick.not_ban", "Это не блокировка. Игра закрыта, но вы можете запустить её снова и зайти на сервер прямо сейчас.")}
              </p>
            </div>
          </div>

          <div className="px-6 py-4 border-t border-white/[0.07] flex justify-end">
            <button
              onClick={() => setInfo(null)}
              className="px-6 py-2.5 rounded-xl text-xs font-bold bg-sky-500 hover:bg-sky-400 text-black transition-all cursor-pointer"
            >
              {t("common.ok", "Понятно")}
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default KickNoticeModal;
