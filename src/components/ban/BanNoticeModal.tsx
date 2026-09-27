// =============================================================================
// Подробности блокировки / Ban details
// =============================================================================
//
// Окно объясняет блокировку, но ничего не запрещает: сам запрет живёт на кнопке
// «Играть», которая при бане становится красной и не запускает игру.
//
// Раньше здесь стояло неубиваемое окно с единственной кнопкой «Закрыть
// лаунчер». Оно решало не ту задачу: заблокирован вход в игру, а не программа,
// человеку по-прежнему нужны новости, настройки и срок окончания бана, за
// которым он вернётся ещё не раз.
//
// Подробности (причина, кто выдал, до когда) приходят из LiteBans через
// сервер. Без них игрок идёт выяснять это в чат, а модератор отвечает то же
// самое вручную.
// =============================================================================

import { Portal } from "../Portal";
import type { BanInfo } from "../../context/LaunchContext";
import { useUiText } from "../../context/UiTextContext";

/** Человеческая дата из метки времени LiteBans. */
export function formatBanEnd(raw?: string): string {
  if (!raw) return "";
  const ms = Number(raw);
  if (!Number.isFinite(ms) || ms <= 0) return "";
  return new Date(ms).toLocaleString("ru-RU", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Короткая дата для надписи на кнопке. */
export function formatBanEndShort(raw?: string): string {
  if (!raw) return "";
  const ms = Number(raw);
  if (!Number.isFinite(ms) || ms <= 0) return "";
  return new Date(ms).toLocaleDateString("ru-RU", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
  });
}

export function isPermanentBan(info: BanInfo | null): boolean {
  if (!info) return false;
  return info.permanent === 1 || !info.date_end;
}

type Props = {
  info: BanInfo;
  onClose: () => void;
};

const BanNoticeModal = ({ info, onClose }: Props) => {
  const { t } = useUiText();
  const permanent = isPermanentBan(info);
  const until = formatBanEnd(info.date_end);
  const byDevice = info.status === "hwid_banned" || info.status === "ip_banned";

  return (
    <Portal>
      <div className="fixed inset-0 z-[10001] flex items-center justify-center bg-black/85 backdrop-blur-md p-4">
        <div
          role="alertdialog"
          aria-modal="true"
          aria-label={t("ban.aria", "Доступ к игре заблокирован")}
          className="w-[34rem] max-w-full rounded-2xl bg-[#1A1214] border-2 border-red-500/60 shadow-[0_0_90px_rgba(239,68,68,0.4)] overflow-hidden"
        >
          <div className="bg-red-500/[0.14] px-7 py-6 border-b border-red-500/25">
            <div className="flex items-center gap-3">
              <span className="text-3xl leading-none">⛔</span>
              <h2 className="text-lg font-black text-red-300 tracking-wide">
                {permanent ? t("ban.title_forever", "ВЫ ЗАБАНЕНЫ НАВСЕГДА!") : t("ban.title", "ВЫ ЗАБАНЕНЫ")}
              </h2>
            </div>
          </div>

          <div className="px-7 py-6 flex flex-col gap-4">
            {byDevice && (
              <p className="text-[13px] leading-[1.7] text-gray-200">
                {t("ban.device", "Блокировка распространяется на это устройство")}
                {info.nicks ? (
                  <>
                    {". "}{t("ban.device_nicks", "С него играл")}{" "}
                    <span className="font-mono text-red-300">{info.nicks}</span>
                  </>
                ) : null}
                . {t("ban.other_nick", "Вход другим ником тоже не сработает.")}
              </p>
            )}

            <div className="rounded-xl bg-white/[0.04] border border-white/[0.07] divide-y divide-white/[0.06]">
              {info.reason ? (
                <div className="px-4 py-3 flex gap-3">
                  <span className="text-[12px] text-gray-500 w-24 shrink-0">{t("ban.reason", "Причина")}</span>
                  <span className="text-[13px] text-gray-100">{info.reason}</span>
                </div>
              ) : null}
              {info.actor ? (
                <div className="px-4 py-3 flex gap-3">
                  <span className="text-[12px] text-gray-500 w-24 shrink-0">{t("ban.actor", "Выдал")}</span>
                  <span className="text-[13px] text-gray-100">{info.actor}</span>
                </div>
              ) : null}
              <div className="px-4 py-3 flex gap-3">
                <span className="text-[12px] text-gray-500 w-24 shrink-0">{t("ban.until", "Истекает")}</span>
                <span
                  className={
                    permanent
                      ? "text-[13px] font-bold text-red-300"
                      : "text-[13px] text-gray-100"
                  }
                >
                  {permanent ? t("ban.until_forever", "никогда, блокировка бессрочная") : until || t("ban.until_unknown", "не указано")}
                </span>
              </div>
            </div>

            <p className="text-[12px] leading-[1.6] text-gray-500">
              {t("ban.launcher_ok", "Лаунчером пользоваться можно, заблокирован только вход в игру. Если блокировку снимут, кнопка «Запустить» станет обычной в течение минуты.")}
            </p>
          </div>

          <div className="px-7 py-4 border-t border-white/[0.07] flex justify-end">
            <button
              onClick={onClose}
              className="px-6 py-2.5 rounded-xl text-xs font-bold bg-red-500/15 hover:bg-red-500/25 border border-red-500/40 text-red-200 transition-all cursor-pointer"
            >
              {t("common.ok", "Понятно")}
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default BanNoticeModal;
