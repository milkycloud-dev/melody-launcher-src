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
import "./App.css";
import Header from "./components/header/Header";
import Sidebar from "./components/sidebar/Sidebar";
import NewsGrid from "./components/news/NewsGrid";
import PlaySplashOverlay from "./components/splash/PlaySplashOverlay";
import AntiCheatBanModal from "./components/anticheat/AntiCheatBanModal";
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
