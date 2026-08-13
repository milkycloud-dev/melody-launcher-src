// =============================================================================
// Предупреждение о техработах / Maintenance warning
// =============================================================================
//
// Два разных случая, и путать их нельзя.
//
// Жёлтый — «работаем, но чинимся»: зайти можно, и человек сам решает, стоит ли.
// Поэтому окно с двумя кнопками, и отказ ничего не ломает.
//
// Красный — «сервер недоступен»: выбора нет, есть только объяснение и куда
// идти за подробностями. Показывать здесь кнопку «всё равно зайти» значило бы
// отправить игрока грузить сборку впустую.
//
// Two different cases, and they must not be conflated.
//
// Yellow — "running, but under repair": joining is possible and the person
// decides for themselves. Hence a window with two buttons, where declining
// breaks nothing.
//
// Red — "the server is unavailable": there is no choice, only an explanation
// and where to ask. A "join anyway" button here would send the player off to
// download the pack for nothing.
// =============================================================================

import { Portal } from "../Portal";
import { openExternalSafely } from "../../utils/safeOpen";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { useUiText } from "../../context/UiTextContext";

type Props = {
  /// tech — жёлтый: работы объявлены, зайти можно на свой риск.
  /// off — красный: администрация закрыла вход, запускать нечего.
  /// unreachable — сервер или плагин защиты не отвечают вовсе.
  mode: "tech" | "off" | "unreachable";
  /// Пояснение от администрации, если она его написала.
  /// The note from the administration, if they wrote one.
  note?: string;
  /// Есть только у жёлтого статуса и только когда запускать вообще есть что:
  /// осознанный запуск во время работ. У красного и у недоступности запуска из
  /// окна нет вовсе — в это время игра и не должна стартовать.
  onAccept?: () => void;
  onClose: () => void;
};

const MaintenanceNotice = ({ mode, note, onAccept, onClose }: Props) => {
  const { config } = useRemoteConfig();
  const { t, link } = useUiText();
  const tech = mode === "tech";
  const unreachable = mode === "unreachable";
  const accent = tech ? "245,158,11" : "239,68,68";

  return (
    <Portal>
      <div className="fixed inset-0 z-[2100] flex items-center justify-center bg-black/80 backdrop-blur-md p-6">
        <div
          role="dialog"
          aria-modal="true"
          className="w-[34rem] max-w-full rounded-3xl overflow-hidden"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: `1px solid rgba(${accent},.45)`,
            boxShadow: `0 24px 64px rgba(0,0,0,.60), inset 0 1px 0 rgba(255,255,255,.20), 0 0 40px rgba(${accent},.18)`,
          }}
        >
          <div
            className="px-7 py-5 flex items-center gap-3"
            style={{
              background: `rgba(${accent},.10)`,
              borderBottom: `1px solid rgba(${accent},.22)`,
            }}
          >
            <span className="text-2xl">{tech ? "🛠" : unreachable ? "🛜" : "⛔"}</span>
            <h2
              className="font-bold text-lg tracking-tight"
              style={{ color: `rgb(${accent})` }}
            >
              {tech
                ? t("maint.tech.title", "На сервере идут технические работы")
                : unreachable
                  ? t("maint.unreachable.title", "Игровой сервер не отвечает")
                  : t("maint.off.title", "Вход закрыт администрацией")}
            </h2>
          </div>

          <div className="px-7 py-6 flex flex-col gap-3 text-sm leading-relaxed text-gray-200">
            {tech ? (
              <>
                <p>
                  {t("maint.tech.body",
                    "Зайти можно, но сервер может вести себя нестабильно: возможны лаги, "
                    + "внезапные перезагрузки и отключения. Прогресс в это время лучше не "
                    + "считать надёжно сохранённым.")}
                </p>
                <p className="text-gray-400">
                  {t("maint.tech.choice",
                    "Если готовы рискнуть — запускайте. Если нет, зайдите позже, когда "
                    + "работы закончатся.")}
                </p>
              </>
            ) : unreachable ? (
              <>
                <p>
                  {t("maint.unreachable.body",
                    "Лаунчер не смог связаться с игровым сервером и не знает, "
                    + "принимает ли тот игроков. Пока связи нет, вход закрыт.")}
                </p>
                <p>
                  {t("maint.unreachable.hint",
                    "Проверьте подключение к интернету. Если пользуетесь VPN — он "
                    + "может мешать: попробуйте отключить его или сменить сервер.")}
                </p>
                <p className="text-gray-400">
                  {t("maint.unreachable.retry",
                    "Лаунчер продолжает проверять связь сам — как только сервер "
                    + "ответит, кнопка станет активной.")}
                </p>
              </>
            ) : (
              <>
                <p>
                  {t("maint.off.body",
                    "Администрация закрыла вход на сервер. Запускать игру "
                    + "бессмысленно — подключиться не получится.")}
                </p>
                <p className="text-gray-400">
                  {t("maint.off.where", "Подробности и сроки — в Discord сервера.")}
                </p>
              </>
            )}

            {note ? (
              <p
                className="rounded-2xl px-4 py-3 text-[13px]"
                style={{
                  background: `rgba(${accent},.08)`,
                  border: `1px solid rgba(${accent},.20)`,
                }}
              >
                {note}
              </p>
            ) : null}
          </div>

          <div className="px-7 pb-6 flex gap-3">
            {tech ? (
              <>
                <button
                  onClick={onClose}
                  className="flex-1 py-3 rounded-2xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/5 transition-colors cursor-pointer"
                >
                  {onAccept
                    ? t("maint.tech.decline", "Не сейчас")
                    : t("common.close", "Закрыть")}
                </button>
                {/* Кнопки запуска нет, когда запускать нечего: игра уже идёт
                    или сборка ещё готовится. Мёртвая кнопка на её месте
                    выглядела рабочей и молча ничего не делала. */}
                {onAccept ? (
                  <button
                    onClick={onAccept}
                    className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                    style={{
                      background: `rgba(${accent},.18)`,
                      border: `1px solid rgba(${accent},.50)`,
                    }}
                  >
                    {t("maint.tech.accept", "Понимаю, запустить")}
                  </button>
                ) : null}
              </>
            ) : (
              <>
                <button
                  onClick={onClose}
                  className="flex-1 py-3 rounded-2xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/5 transition-colors cursor-pointer"
                >
                  {t("common.close", "Закрыть")}
                </button>
                <button
                  onClick={() =>
                    openExternalSafely(link("discord", config.link_discord || "https://discord.gg/ATrVAemPtA"))
                  }
                  className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                  style={{
                    background: "rgba(88,101,242,.22)",
                    border: "1px solid rgba(88,101,242,.55)",
                  }}
                >
                  {t("maint.off.discord", "Открыть Discord")}
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default MaintenanceNotice;
