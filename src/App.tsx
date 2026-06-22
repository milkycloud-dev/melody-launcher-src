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
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import Header from "./components/header/Header";
import Sidebar from "./components/sidebar/Sidebar";
import Slider from "./components/slider/Slider";
import UpdateModal from "./components/update/UpdateModal";

// Текущая версия лаунчера. Обновлять при каждом релизе!
// Current launcher version. Update on every release!
const CURRENT_VERSION = "1.2.0";

// Тип серверных настроек (read-only, загружается из Rust)
// Remote settings type (read-only, loaded from Rust)
type RemoteConfig = {
  link_telegram: string;
  link_discord: string;
  link_shop: string;
  link_news: string;
  enable_news: boolean;
  launcher_bg: string;
  launcher_logo: string;
  java_args: string;
};

function App() {
  const [updateData, setUpdateData] = useState<{ version: string; url: string } | null>(null);
  const [bgImage, setBgImage] = useState("/images/note.jpg");
  const [showNews, setShowNews] = useState(true);

  useEffect(() => {
    // Загрузка серверных настроек через Rust-команду.
    // Rust сам делает HTTP-запрос к settings.json (GitHub → сервер fallback),
    // парсит и сохраняет в remote_settings.json.
    // Пользователь НЕ МОЖЕТ повлиять на этот процесс.
    //
    // Load remote settings via Rust command.
    // Rust itself makes HTTP request to settings.json (GitHub → server fallback),
    // parses and saves to remote_settings.json.
    // User CANNOT influence this process.
    invoke<RemoteConfig>("fetch_remote_settings")
      .then((remote) => {
        if (remote) {
          setShowNews(remote.enable_news !== false);
          if (remote.launcher_bg) {
            const img = new Image();
            img.src = remote.launcher_bg;
            img.onload = () => setBgImage(remote.launcher_bg);
          }
        }
      })
      .catch((err) => {
        console.log("Failed to fetch remote settings:", err);
        // Fallback: читаем кэшированные настройки
        // Fallback: read cached settings
        invoke<RemoteConfig>("get_remote_config")
          .then((cached) => {
            if (cached) {
              setShowNews(cached.enable_news !== false);
              if (cached.launcher_bg) {
                const img = new Image();
                img.src = cached.launcher_bg;
                img.onload = () => setBgImage(cached.launcher_bg);
              }
            }
          })
          .catch(() => {});
      });

    // Проверка обновлений через GitHub API.
    // Check for updates via GitHub API.
    // Сравниваем текущую версию с тегом последнего релиза.
    // Compare current version with the latest release tag.
    fetch("https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest")
      .then((res) => res.json())
      .then((release) => {
        if (release && release.tag_name) {
          const remoteVersion = release.tag_name.replace(/^v/, "");
          const currentParts = CURRENT_VERSION.split(".").map(Number);
          const remoteParts = remoteVersion.split(".").map(Number);

          let needsUpdate = false;
          for (let i = 0; i < 3; i++) {
            if (remoteParts[i] > currentParts[i]) {
              needsUpdate = true;
              break;
            } else if (remoteParts[i] < currentParts[i]) {
              break;
            }
          }

          if (needsUpdate) {
            const asset = release.assets?.find((a: any) => a.name.endsWith(".exe"));
            if (asset) {
              setUpdateData({ version: remoteVersion, url: asset.browser_download_url });
            }
          }
        }
      })
      .catch((e) => console.log("Failed to fetch github release:", e));
  }, []);

  return (
    <div
      className="flex h-screen w-screen bg-cover overflow-hidden bg-[#0f1117] transition-all duration-700"
      style={{ backgroundImage: `url('${bgImage}')` }}
    >
      {/* Модальное окно обновления / Update modal */}
      {updateData && (
        <UpdateModal
          version={updateData.version}
          updateUrl={updateData.url}
          onClose={() => setUpdateData(null)}
        />
      )}

      {/* Боковая панель (профиль, кнопка "Играть", настройки) / Sidebar */}
      <Sidebar />

      {/* Основной контент (хедер + слайдер новостей) / Main content */}
      <div className="flex flex-col flex-1 min-w-0 overflow-hidden">
        <Header />
        <main className="flex-1 overflow-y-auto px-6 py-4">
          {showNews && <Slider />}
        </main>
      </div>
    </div>
  );
}

export default App;
