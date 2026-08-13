// =============================================================================
// Связи с основным сервером нет / No link to the main server
// =============================================================================
//
// Файл обновления лежит в релизе на GitHub, и только там. Если до GitHub нет
// хода — из-за VPN, антивируса, брандмауэра или провайдера, — лаунчер молча
// оставался на старой сборке: проверка проваливалась, и никто об этом не знал.
// Изнутри это выглядит как «у меня всё работает», а снаружи — как игрок,
// который годами сидит на версии, где давно всё починили.
//
// Окно показывается при каждом запуске, пока связи нет: показать один раз и
// забыть — значит вернуться ровно к тому молчанию, из-за которого люди и
// застревали.
//
// Случая два, и путать их нельзя.
//
// Жёлтый — данные пришли с запасного зеркала: играть можно, но связь рвётся, и
// человек должен знать почему, если игра поведёт себя странно.
//
// Красный — данных нет ниоткуда: лаунчер не знает ни настроек, ни версии.
// Запускать игру в такой слепоте нечего, и кнопка «Играть» погашена.
// =============================================================================

import { Portal } from "../Portal";
import { openExternalSafely } from "../../utils/safeOpen";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { useUiText } from "../../context/UiTextContext";
import type { UpdateAccess } from "../../utils/updateAccess";

type Props = {
  access: UpdateAccess;
  /// blocked — данных нет вовсе, играть нельзя.
  /// fallback — данные с запасного зеркала, играть можно.
  mode: "blocked" | "fallback";
  checking: boolean;
  onRetry: () => void;
  onClose: () => void;
};

const RELEASES_URL =
  "https://github.com/milkycloud-dev/melody-launcher-minecraft/releases/";

/// Российское зеркало: та же сборка, что в выпуске, с проверенной контрольной
/// суммой. Обновляется само раз в час.
const MIRROR_URL = "https://download.inflexus.world/cloud/exe-mirror/";

const UpdateAccessNotice = ({ access, mode, checking, onRetry, onClose }: Props) => {
  const { config } = useRemoteConfig();
  const { t, link } = useUiText();
  const blocked = mode === "blocked";
  const accent = blocked ? "239,68,68" : "245,158,11";

  return (
    <Portal>
      <div className="fixed inset-0 z-[2200] flex items-center justify-center bg-black/80 backdrop-blur-md p-6">
        <div
          role="dialog"
          aria-modal="true"
          className="w-[38rem] max-w-full rounded-3xl overflow-hidden"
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
            <span className="text-2xl">{blocked ? "⛔" : "⚠"}</span>
            <h2
              className="font-bold text-lg tracking-tight"
              style={{ color: `rgb(${accent})` }}
            >
              {blocked
                ? t("update.blocked.title", "Ошибка проверки обновлений")
                : t("update.shaky.title", "Связь с основным сервером потеряна")}
            </h2>
          </div>

          <div className="px-7 py-5 flex flex-col gap-3 text-sm leading-relaxed text-gray-200">
            {blocked ? (
              <>
                <p>
                  {t("update.blocked.body",
                    "Лаунчер не смог получить данные с основного сервера обновлений — "
                    + "ни настройки, ни сведения о версии. Убедитесь, что подключение "
                    + "стабильно и ничего его не блокирует: VPN, антивирус, брандмауэр "
                    + "или ограничения провайдера.")}
                </p>
                <p>
                  {t("update.blocked.github",
                    "Для полноценной работы лаунчера необходим доступ к github.com — "
                    + "обновления приходят только оттуда.")}
                </p>
                <p
                  className="rounded-2xl px-4 py-3 text-[13px]"
                  style={{
                    background: `rgba(${accent},.08)`,
                    border: `1px solid rgba(${accent},.20)`,
                  }}
                >
                  {t("update.blocked.noplay",
                    "Пока данных нет, запуск игры закрыт: без настроек и проверки "
                    + "версии сервер всё равно не пустит.")}
                </p>
              </>
            ) : (
              <>
                <p>
                  {t("update.shaky.body",
                    "До github.com лаунчер не достучался — сеть нестабильна либо "
                    + "доступ туда что-то блокирует. Настройки и сведения о версии "
                    + "получены с запасного сервера, поэтому играть можно.")}
                </p>
                <p>
                  {t("update.shaky.risk",
                    "Имейте в виду: на такой связи возможны обрывы подключения к "
                    + "игровому серверу, а обновления лаунчера доходить не будут. "
                    + "Если играть неудобно — отключите VPN или смените в нём сервер.")}
                </p>
              </>
            )}

            {access.newer && access.latest ? (
              <p
                className="rounded-2xl px-4 py-3 text-[13px]"
                style={{
                  background: `rgba(${accent},.08)`,
                  border: `1px solid rgba(${accent},.20)`,
                }}
              >
                {t("update.blocked.available", "Уже вышла версия")} {access.latest}
                {access.current ? ` (у вас ${access.current})` : ""}.{" "}
                {t("update.blocked.manual",
                  "Пока доступа нет, скачайте её вручную — ссылки ниже.")}
              </p>
            ) : null}

            {access.detail ? (
              <p className="text-[11px] text-gray-500 font-mono break-all">
                {access.detail}
              </p>
            ) : null}
          </div>

          <div className="px-7 pb-6 flex flex-col gap-2.5">
            <div className="flex gap-3">
              <button
                onClick={onRetry}
                disabled={checking}
                className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white transition-colors"
                style={{
                  background: `rgba(${accent},.18)`,
                  border: `1px solid rgba(${accent},.50)`,
                  cursor: checking ? "default" : "pointer",
                  opacity: checking ? 0.6 : 1,
                }}
              >
                {checking
                  ? t("update.blocked.checking", "Проверяем...")
                  : t("update.blocked.retry", "Проверить снова")}
              </button>
              <button
                onClick={onClose}
                className="flex-1 py-3 rounded-2xl text-[13px] text-gray-300 border border-white/10 hover:bg-white/5 transition-colors cursor-pointer"
              >
                {t("common.close", "Закрыть")}
              </button>
            </div>

            <div className="flex gap-3">
              <button
                onClick={() => openExternalSafely(RELEASES_URL)}
                className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                style={{
                  background: "rgba(148,163,184,.18)",
                  border: "1px solid rgba(148,163,184,.45)",
                }}
              >
                {t("update.blocked.download", "Скачать вручную")}
              </button>
              <button
                onClick={() => openExternalSafely(MIRROR_URL)}
                className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                style={{
                  background: "rgba(56,189,248,.18)",
                  border: "1px solid rgba(56,189,248,.50)",
                }}
              >
                {t("update.blocked.mirror", "Скачать с российского сервера")}
              </button>
              <button
                onClick={() =>
                  openExternalSafely(
                    link("discord", config.link_discord || "https://discord.gg/ATrVAemPtA"),
                  )
                }
                className="flex-1 py-3 rounded-2xl text-[13px] font-semibold text-white cursor-pointer transition-colors"
                style={{
                  background: "rgba(88,101,242,.22)",
                  border: "1px solid rgba(88,101,242,.55)",
                }}
              >
                {t("update.blocked.help", "Помощь в Discord")}
              </button>
            </div>
          </div>
        </div>
      </div>
    </Portal>
  );
};

export default UpdateAccessNotice;
