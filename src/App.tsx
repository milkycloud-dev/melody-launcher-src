import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import Header from "./components/header/Header";
import Sidebar from "./components/sidebar/Sidebar";
import Slider from "./components/slider/Slider";
import UpdateModal from "./components/update/UpdateModal";

const CURRENT_VERSION = "1.0.1";

function App() {
  const [updateData, setUpdateData] = useState<{ version: string; url: string } | null>(null);
  const [bgImage, setBgImage] = useState("/images/note.jpg");
  const [showNews, setShowNews] = useState(true);

  useEffect(() => {
    fetch("https://notebuns.inflexus.world/settings.json")
      .then((res) => res.json())
      .then(async (data) => {
          if (data) {
            try {
              const currentConfig: any = await invoke("get_config");
              let updated = false;
              
              if (data.link_telegram && currentConfig.link_telegram !== data.link_telegram) { currentConfig.link_telegram = data.link_telegram; updated = true; }
              if (data.link_discord && currentConfig.link_discord !== data.link_discord) { currentConfig.link_discord = data.link_discord; updated = true; }
              if (data.link_shop && currentConfig.link_shop !== data.link_shop) { currentConfig.link_shop = data.link_shop; updated = true; }
              if (data.link_news && currentConfig.link_news !== data.link_news) { currentConfig.link_news = data.link_news; updated = true; }
              if (data.launcher_bg && currentConfig.launcher_bg !== data.launcher_bg) { currentConfig.launcher_bg = data.launcher_bg; updated = true; }
              if (data.launcher_logo && currentConfig.launcher_logo !== data.launcher_logo) { currentConfig.launcher_logo = data.launcher_logo; updated = true; }
              if (data.java_args !== undefined && currentConfig.java_args !== data.java_args) { currentConfig.java_args = data.java_args; updated = true; }
              if (data.enable_news !== undefined && currentConfig.enable_news !== data.enable_news) { currentConfig.enable_news = data.enable_news; updated = true; }
              
              if (updated) {
                await invoke("save_config", { config: currentConfig });
                console.log("Updated settings from manifest:", data);
              }
              
              setBgImage(currentConfig.launcher_bg || "/images/note.jpg");
              setShowNews(currentConfig.enable_news !== false);
              
            } catch (e) {
              console.error("Failed to update config:", e);
            }
          }
          
          // Use Github API for updates instead of manifest links to prevent downgrades
          fetch("https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest")
            .then(res => res.json())
            .then(release => {
              if (release && release.tag_name) {
                const remoteVersion = release.tag_name.replace(/^v/, '');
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
            }).catch(e => console.log("Failed to fetch github release:", e));
        })
        .catch((err) => console.log("Failed to fetch remote settings:", err));
  }, []);
  useEffect(() => {
    // Initial load from config before fetch completes
    invoke<any>("get_config").then((c) => {
      if (c) {
        setBgImage(c.launcher_bg || "/images/note.jpg");
        setShowNews(c.enable_news !== false);
      }
    }).catch(() => {});
  }, []);

  return (
    <div className="flex h-screen w-screen bg-cover overflow-hidden bg-[#0f1117] transition-all duration-700" style={{ backgroundImage: `url('${bgImage}')` }}>
      {updateData && (
        <UpdateModal
          version={updateData.version}
          updateUrl={updateData.url}
          onClose={() => setUpdateData(null)}
        />
      )}
      <Sidebar />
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
