// =============================================================================
// Блокировка доступа / Access block
// =============================================================================
//
// Показывается, когда сервер отказал из-за блокировки — при открытии лаунчера,
// при запуске игры или прямо во время игры, если бан выдали только что.
//
// Окно НЕ закрывается: пока блокировка действует, лаунчер не должен выглядеть
// работоспособным. Закрываемое окно игрок просто закроет и будет считать, что
// лаунчер сломан, когда «Играть» ничего не делает.
//
// Подробности — причина, кто выдал, до когда — приходят из LiteBans через
// сервер. Без них игрок идёт выяснять это в чат, а модератор отвечает то же
// самое вручную.
//
// Shown when the server refuses because of a block — at launcher start, at game
// launch, or during play if the ban was just issued.
//
// The window does NOT close: while the block is in force the launcher must not
// look operational. A dismissible window simply gets dismissed, and the player
// concludes the launcher is broken when "Play" does nothing.
//
// The details — reason, who issued it, until when — come from LiteBans through
// the server. Without them the player goes to ask in chat and a moderator
// repeats the same answer by hand.
// =============================================================================

import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import { exit } from "@tauri-apps/plugin-process";
import { Portal } from "../Portal";

type BanInfo = {
  status?: string;
  nicks?: string;
  reason?: string;
  actor?: string;
  /** Метка времени окончания в миллисекундах; пусто — бессрочно. */
  date_end?: string;
  permanent?: number;
};

/** Человеческая дата из метки времени LiteBans. */
function formatEnd(raw?: string): string {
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

const HwidBanModal = () => {
  const [info, setInfo] = useState<BanInfo | null>(null);

  useEffect(() => {
    const un = listen<string>("hwid-banned", (e) => {
      try {
        setInfo(JSON.parse(e.payload) as BanInfo);
      } catch {
        // Сервер мог ответить не разбираемым телом — окно всё равно нужно.
        setInfo({ nicks: e.payload });
      }
    });
    return () => {
      un.then((f) => f()).catch(() => { });
    };
  }, []);

  // Проверка при ОТКРЫТИИ лаунчера, а не только при нажатии «Играть».
  //
  // Иначе заблокированный игрок узнавал бы о блокировке лишь после того, как
  // дождался загрузки и упёрся в отказ у самой двери.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const cfg = await invoke<{ username?: string }>("get_config");
        const found = await invoke<BanInfo | null>("check_device_ban", {
          nick: cfg.username || "",
        });
        // null означает «не заблокировано» либо «сервер не ответил».
        // Недоступный сервер не повод объявлять человека забаненным.
        if (!cancelled && found) setInfo(found);
      } catch {
        // Молча: решение всё равно принимает сервер.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  if (!info) return null;

  const permanent = info.permanent === 1 || !info.date_end;
  const until = formatEnd(info.date_end);
  const byDevice = info.status === "hwid_banned" || info.status === "ip_banned";

  return (
    <Portal>
      <div className="fixed inset-0 z-[10001] flex items-center justify-center bg-black/95 backdrop-blur-md p-4">
        <div
          role="alertdialog"
          aria-modal="true"
          aria-label="Доступ заблокирован"
          className="w-[34rem] max-w-full rounded-2xl bg-[#1A1214] border-2 border-red-500/60 shadow-[0_0_90px_rgba(239,68,68,0.4)] overflow-hidden"
        >
          <div className="bg-red-500/[0.14] px-7 py-6 border-b border-red-500/25">
            <div className="flex items-center gap-3">
              <span className="text-3xl leading-none">⛔</span>
              <h2 className="text-lg font-black text-red-300 tracking-wide">
                {permanent ? "ВЫ ЗАБАНЕНЫ НАВСЕГДА!" : "ВЫ ЗАБАНЕНЫ"}
              </h2>
            </div>
          </div>

          <div className="px-7 py-6 flex flex-col gap-4">
            {byDevice && (
              <p className="text-[13px] leading-[1.7] text-gray-200">
                Блокировка распространяется на это устройство
                {info.nicks ? (
                  <>
                    {" — с него играл "}
                    <span className="font-mono text-red-300">{info.nicks}</span>
                  </>
                ) : null}
                . Вход другим ником тоже не сработает.
              </p>
            )}

            <div className="rounded-xl bg-white/[0.04] border border-white/[0.07] divide-y divide-white/[0.06]">
              {info.reason ? (
                <div className="px-4 py-3 flex gap-3">
                  <span className="text-[12px] text-gray-500 w-24 shrink-0">Причина</span>
                  <span className="text-[13px] text-gray-100">{info.reason}</span>
                </div>
              ) : null}
              {info.actor ? (
                <div className="px-4 py-3 flex gap-3">
                  <span className="text-[12px] text-gray-500 w-24 shrink-0">Выдал</span>
                  <span className="text-[13px] text-gray-100">{info.actor}</span>
                </div>
              ) : null}
              <div className="px-4 py-3 flex gap-3">
                <span className="text-[12px] text-gray-500 w-24 shrink-0">Истекает</span>
                <span
                  className={
                    permanent
                      ? "text-[13px] font-bold text-red-300"
                      : "text-[13px] text-gray-100"
                  }
                >
                  {permanent ? "никогда — блокировка бессрочная" : until || "—"}
                </span>
              </div>
            </div>

            <p className="text-[12px] leading-[1.6] text-gray-500">
              Если блокировку снимут, доступ восстановится автоматически в
              течение минуты.
            </p>
          </div>

          <div className="px-7 py-4 border-t border-white/[0.07] flex justify-end">
            <button
              onClick={() => exit(0)}
              className="px-6 py-2.5 rounded-xl text-xs font-bold bg-red-500/15 hover:bg-red-500/25 border border-red-500/40 text-red-200 transition-all cursor-pointer"
            >
              Закрыть лаунчер
            </button>
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default HwidBanModal;
