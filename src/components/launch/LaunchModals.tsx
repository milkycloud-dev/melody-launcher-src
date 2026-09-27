// =============================================================================
// Окна вокруг запуска / Windows around launching
// =============================================================================
//
// Настройки, ошибка запуска и диагностика после краша раньше жили внутри
// боковой панели — просто потому, что кнопка «Играть» была там же. Кнопка
// переехала вниз, и держать окна в меню стало не за что.
//
// Собраны в одном месте, а не разложены по своим компонентам: все три
// показываются поверх всего окна и все три связаны с одним состоянием запуска.
//
// Settings, the launch error and the post-crash diagnostics used to live inside
// the sidebar simply because the "Play" button was there. The button moved to
// the bottom, and there was nothing left holding the windows in the menu.
//
// They are gathered in one place rather than scattered across their own
// components: all three appear over the whole window and all three hang off the
// same launch state.
// =============================================================================

import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { FaCopy, FaDiscord } from "react-icons/fa6";
import Modal from "../modal/Modal";
import SettingsModal from "../settings/SettingsModal";
import BanNoticeModal from "../ban/BanNoticeModal";
import { Portal } from "../Portal";
import { useLaunch } from "../../context/LaunchContext";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { openExternalSafely } from "../../utils/safeOpen";
import { toFriendlyError } from "../../utils/friendlyError";
import { useLive } from "../../context/LiveContext";
import { readShow } from "../../live/schema";
import { useUiText } from "../../context/UiTextContext";

type Props = {
  settingsOpen: boolean;
  onSettingsClose: () => void;
};

const LaunchModals = ({ settingsOpen, onSettingsClose }: Props) => {
  const show = readShow(useLive());
  const { t } = useUiText();
  const {
    errorModal, setErrorModal, crashModal, setCrashModal, reloadConfig,
    ban, banNoticeOpen, closeBanNotice,
  } = useLaunch();
  const { config } = useRemoteConfig();
  const [copied, setCopied] = useState(false);

  return (
    <>
      <SettingsModal
        open={settingsOpen}
        onClose={() => {
          onSettingsClose();
          // Настройки меняют ник и папку игры — читаем конфиг заново, иначе
          // нижняя панель осталась бы со старым значением.
          // Settings change the nickname and the game folder — the config is
          // re-read, otherwise the dock would keep the old value.
          reloadConfig();
        }}
      />

      <Modal open={!!errorModal} message={errorModal} onClose={() => setErrorModal("")} />

      {ban && banNoticeOpen && show.banModal ? (
        <BanNoticeModal info={ban} onClose={closeBanNotice} />
      ) : null}

      {crashModal && show.crashDialog && (
        <Portal>
          <div className="fixed inset-0 z-[2000] w-screen h-screen flex flex-col items-center justify-center bg-black/90 backdrop-blur-2xl p-8 animate-fade-in select-none">
            <div className="w-[36rem] max-w-full rounded-3xl bg-[#141417] border border-red-500/50 p-8 shadow-[0_0_50px_rgba(239,68,68,0.35)] text-center flex flex-col items-center">
              <div className="w-16 h-16 rounded-2xl bg-red-500/10 border border-red-500/30 flex items-center justify-center text-red-500 text-3xl mb-4 shadow-[0_0_20px_rgba(239,68,68,0.4)]">
                🚨
              </div>

              <h2 className="text-white font-extrabold text-2xl tracking-tight mb-2">
                {t("crash.title", "Игра завершилась с ошибкой")}
              </h2>

              <p className="text-gray-300 text-sm leading-relaxed mb-6 max-w-lg">
                {t("crash.body", "Похоже, Minecraft или Java аварийно закрылись. Скопируйте диагностику (логи и crash-report) и отправьте её в поддержку для устранения проблемы.")}
              </p>

              <div className="w-full bg-black/60 rounded-xl border border-red-500/20 p-4 mb-6 text-left">
                <div className="flex items-center justify-between text-xs text-gray-400 mb-2 font-mono uppercase">
                  <span>{t("crash.diagnostics", "Диагностика и лог ошибки")}</span>
                  <span className="text-red-400 font-bold">Crash Report</span>
                </div>
                <div className="text-[11px] font-mono text-red-300/90 bg-red-950/20 rounded-lg p-3 max-h-32 overflow-y-auto border border-red-500/20 scrollbar-thin">
                  • {t("crash.report_ready", "Автоматически сформирован отчёт отладки JVM и Minecraft.")}<br />
                  • {t("crash.report_copy", "Нажмите кнопку ниже, чтобы скопировать подробные логи.")}
                </div>
              </div>

              <div className="w-full flex flex-col gap-3">
                <div className="flex gap-3 w-full">
                  <button
                    onClick={() => setCrashModal(false)}
                    className="flex-1 py-3 rounded-xl text-xs text-gray-400 border border-white/10 hover:bg-white/5 transition-colors font-medium cursor-pointer"
                  >
                    {t("common.close", "Закрыть")}
                  </button>

                  <button
                    onClick={async () => {
                      try {
                        const report = await invoke<string>("get_crash_diagnostics");
                        await navigator.clipboard.writeText(report);
                        setCopied(true);
                      } catch (e) {
                        setErrorModal(toFriendlyError(e));
                      }
                    }}
                    className={`flex-1 py-3 rounded-xl text-xs font-bold transition-all cursor-pointer flex items-center justify-center gap-2 ${copied
                      ? "bg-sky-600/30 text-sky-300 border border-sky-500/40"
                      : "bg-red-900/40 hover:bg-red-900/60 text-red-200 border border-red-500/40"
                      }`}
                  >
                    <FaCopy />
                    <span>{copied ? t("crash.copied", "Лог скопирован ✓") : t("crash.copy", "Скопировать диагностику")}</span>
                  </button>
                </div>

                <button
                  onClick={() =>
                    openExternalSafely(config.link_discord || "https://discord.gg/ATrVAemPtA")
                  }
                  className="w-full py-3.5 rounded-xl text-xs font-extrabold bg-gradient-to-r from-indigo-600 to-indigo-500 hover:from-indigo-500 hover:to-indigo-400 text-white shadow-[0_0_20px_rgba(99,102,241,0.5)] transition-all cursor-pointer flex items-center justify-center gap-2 uppercase tracking-wide"
                >
                  <FaDiscord className="text-lg" />
                  <span>{t("crash.discord", "Перейти в Discord")}</span>
                </button>
              </div>
            </div>
          </div>
        </Portal>
      )}
    </>
  );
};

export default LaunchModals;
