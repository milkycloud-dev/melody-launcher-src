import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";
import Header from "./components/header/Header";
import Sidebar from "./components/sidebar/Sidebar";
import VTubersList from "./components/vtubers/VTubersList";
import Slider from "./components/slider/Slider";
import UpdateModal from "./components/update/UpdateModal";

const CURRENT_VERSION = "1.0.1";

function App() {
  const [updateData, setUpdateData] = useState<{ version: string; url: string } | null>(null);
  const [bgImage, setBgImage] = useState("/images/note.jpg");
  const [showVtubers, setShowVtubers] = useState(true);
  const [showNews, setShowNews] = useState(true);

  useEffect(() => {
    fetch("https://notebuns.inflexus.world/settings.json")
      .then((res) => res.json())
      .then(async (data) => {
        if (data.server_ip && data.server_port) {
          try {
            const currentConfig: any = await invoke("get_config");
            if (
              currentConfig.server_ip !== data.server_ip ||
              currentConfig.server_port !== data.server_port ||
              (data.link_telegram && currentConfig.link_telegram !== data.link_telegram) ||
              (data.link_discord && currentConfig.link_discord !== data.link_discord) ||
              (data.link_shop && currentConfig.link_shop !== data.link_shop) ||
              (data.link_news && currentConfig.link_news !== data.link_news) ||
              (data.link_resources && currentConfig.link_resources !== data.link_resources) ||
              (data.launcher_bg && currentConfig.launcher_bg !== data.launcher_bg) ||
              (data.launcher_logo && currentConfig.launcher_logo !== data.launcher_logo) ||
              (data.java_args !== undefined && currentConfig.java_args !== data.java_args) ||
              (data.enable_vtubers !== undefined && currentConfig.enable_vtubers !== data.enable_vtubers) ||
              (data.enable_news !== undefined && currentConfig.enable_news !== data.enable_news) ||
              (data.gamelog !== undefined && currentConfig.gamelog !== data.gamelog) ||
              (data.manifest_url && currentConfig.manifest_url !== data.manifest_url)
            ) {
              currentConfig.server_ip = data.server_ip || currentConfig.server_ip;
              currentConfig.server_port = data.server_port || currentConfig.server_port;
              if (data.link_telegram) currentConfig.link_telegram = data.link_telegram;
              if (data.link_discord) currentConfig.link_discord = data.link_discord;
              if (data.link_shop) currentConfig.link_shop = data.link_shop;
              if (data.link_news) currentConfig.link_news = data.link_news;
              if (data.link_resources) currentConfig.link_resources = data.link_resources;
              if (data.launcher_bg) currentConfig.launcher_bg = data.launcher_bg;
              if (data.launcher_logo) currentConfig.launcher_logo = data.launcher_logo;
              if (data.java_args !== undefined) currentConfig.java_args = data.java_args;
              if (data.enable_vtubers !== undefined) currentConfig.enable_vtubers = data.enable_vtubers;
              if (data.enable_news !== undefined) currentConfig.enable_news = data.enable_news;
              if (data.gamelog !== undefined) currentConfig.gamelog = data.gamelog;
              if (data.manifest_url) currentConfig.manifest_url = data.manifest_url;
              
              await invoke("save_config", { config: currentConfig });
              console.log("Updated settings from GitHub:", data);
            }
            
            setBgImage(currentConfig.launcher_bg || "/images/note.jpg");
            setShowVtubers(currentConfig.enable_vtubers !== false);
            setShowNews(currentConfig.enable_news !== false);
            
          } catch (e) {
            console.error("Failed to update config:", e);
          }
        }
        
        if (data.launcher_version && data.update_url) {
          // Simple semver compare, assuming format X.Y.Z
          const currentParts = CURRENT_VERSION.split(".").map(Number);
          const remoteParts = data.launcher_version.split(".").map(Number);
          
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
            setUpdateData({ version: data.launcher_version, url: data.update_url });
          }
        }
      })
      .catch((err) => console.log("Failed to fetch remote settings:", err));
  }, []);
  useEffect(() => {
    // Initial load from config before fetch completes
    invoke<any>("get_config").then((c) => {
      if (c) {
        setBgImage(c.launcher_bg || "/images/note.jpg");
        setShowVtubers(c.enable_vtubers !== false);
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
          {showVtubers && <VTubersList />}
        </main>
      </div>
    </div>
  );
}

export default App;
