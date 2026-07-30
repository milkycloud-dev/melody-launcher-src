// =============================================================================
// Главный компонент приложения / Main Application Component
// =============================================================================
// Отвечает за:
// Responsible for:
//   - Загрузку удалённых настроек через Rust (fetch_remote_settings)
//     Loading remote settings via Rust (fetch_remote_settings)
//   - Установку фонового изображения и флага новостей
//     Setting background image and news flag
//   - Отображение модального окна обновления (через GitHub API)
//     Displaying the update modal (via GitHub API)
// =============================================================================

import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import Header from "./components/header/Header";
import Sidebar from "./components/sidebar/Sidebar";
import NewsGrid from "./components/news/NewsGrid";
import PlaySplashOverlay from "./components/splash/PlaySplashOverlay";
import AntiCheatBanModal from "./components/anticheat/AntiCheatBanModal";
import HwidBanModal from "./components/ban/HwidBanModal";
import KickNoticeModal from "./components/ban/KickNoticeModal";
import SecurityNoticeModal, {
  type SecurityNotice,
} from "./components/notice/SecurityNoticeModal";
import { useRemoteConfig } from "./context/RemoteConfigContext";

function App() {
  // Открываем изначально скрытое окно только после завершения монтирования React элементов
  useEffect(() => {
    getCurrentWindow().show().catch(() => {});
  }, []);
  // Настройки берём из общего контекста. Загрузку/обновление делает провайдер:
  // сперва мгновенно отдаёт кэш, затем подменяет свежими данными с сервера —
  // поэтому здесь достаточно просто прочитать актуальное значение.
  // Settings come from the shared context. The provider handles loading/refreshing:
  // it returns the cache instantly, then swaps in fresh server data — so here we
  // just read the current value.
  const { config } = useRemoteConfig();

  // Фон лаунчера: серверную картинку применяем ТОЛЬКО после успешной предзагрузки,
  // иначе битая ссылка оставила бы окно без фона. По умолчанию — локальная картинка.
  // Launcher background: apply the server image ONLY after a successful preload,
  // otherwise a broken link would leave the window without a background.
  const [bgUrl, setBgUrl] = useState("/images/note.jpg");
  useEffect(() => {
    const remoteBg = config.launcher_bg;
    if (!remoteBg) return;
    const probe = new Image();
    probe.onload = () => setBgUrl(remoteBg);
    probe.src = remoteBg;
  }, [config.launcher_bg]);

  const backgroundImage = `url('${bgUrl}')`;

  // Уведомление об обработке данных: показывается ровно один раз за всё время.
  // Пока отметка не прочитана из конфига, окно не показываем вовсе — иначе оно
  // мигнуло бы на долю секунды у тех, кто его уже принял.
  //
  // Data-processing notice: shown exactly once ever. Until the flag is read from
  // the config the window is not rendered at all — otherwise it would flash for
  // a split second for people who had already accepted it.
  const [noticeOpen, setNoticeOpen] = useState(false);
  const [noticeMode, setNoticeMode] = useState<"consent" | "review">("consent");
  const [notice, setNotice] = useState<SecurityNotice | null>(null);

  useEffect(() => {
    invoke<{ security_notice_accepted?: boolean }>("get_config")
      .then(async (cfg) => {
        // Уже принявшему игроку текст не нужен — лишний сетевой запрос на
        // каждом запуске не делаем.
        // A player who already accepted needs no text — we skip the extra
        // network request on every start.
        if (cfg.security_notice_accepted) return;

        const loaded = await invoke<SecurityNotice>("fetch_security_notice");
        // enabled:false — выключатель на стороне сервера, окно не показываем.
        // enabled:false is the server-side kill switch, the window stays hidden.
        if (!loaded?.enabled) return;

        setNotice(loaded);
        setNoticeMode("consent");
        setNoticeOpen(true);
      })
      .catch(() => { });
  }, []);

  // Открытие по кнопке «Условия использования» в боковом меню.
  //
  // Текст запрашивается заново по действию игрока, а не хранится с первого
  // показа: правила правятся на сервере, и показывать сохранённую редакцию
  // годичной давности было бы хуже, чем один запрос по клику.
  //
  // Выключатель enabled здесь намеренно НЕ проверяется: он гасит обязательное
  // окно при запуске, но не должен прятать правила от того, кто открыл их сам.
  //
  // Opened from the "Terms of use" entry in the sidebar.
  //
  // The text is re-fetched on the player's action rather than kept from the
  // first showing: the rules are edited on the server, and showing a year-old
  // stored revision would be worse than one request per click.
  //
  // The enabled kill switch is deliberately NOT checked here: it suppresses the
  // mandatory startup window, but must not hide the rules from someone who
  // asked to see them.
  useEffect(() => {
    const openTerms = async () => {
      try {
        const loaded = await invoke<SecurityNotice>("fetch_security_notice");
        setNotice(loaded);
        setNoticeMode("review");
        setNoticeOpen(true);
      } catch (err) {
        console.error("[Notice] Не удалось загрузить условия:", err);
      }
    };
    window.addEventListener("open-terms", openTerms);
    return () => window.removeEventListener("open-terms", openTerms);
  }, []);

  // Показывать блок новостей, если он не отключён в серверных настройках.
  // Show the news block unless it is disabled in server settings.
  const showNews = config.enable_news !== false;

  return (
    <div
      className="flex h-screen w-screen bg-cover overflow-hidden bg-[#0f1117] transition-all duration-700"
      style={{ backgroundImage }}
    >
      <PlaySplashOverlay />
      <AntiCheatBanModal />
      <HwidBanModal />
      <KickNoticeModal />
      <SecurityNoticeModal
        open={noticeOpen}
        notice={notice}
        mode={noticeMode}
        onClose={() => setNoticeOpen(false)}
      />
      <Sidebar />

      {/* Основной контент (хедер + сетка новостей) / Main content */}
      <div className="flex flex-col flex-1 min-w-0 overflow-hidden relative">
        <Header />
        <main className="flex-1 overflow-y-auto px-6 py-4">
          {showNews && <NewsGrid />}
        </main>
      </div>
    </div>
  );
}

export default App;
