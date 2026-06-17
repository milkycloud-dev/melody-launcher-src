import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Portal } from "../Portal";

interface ResourcesModalProps {
  onClose: () => void;
  onVerify: () => void;
}

export default function ResourcesModal({ onClose, onVerify }: ResourcesModalProps) {
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [loading, setLoading] = useState(false);
  const [message, setMessage] = useState("");

  const handleVerify = () => {
    onVerify();
    onClose();
  };

  const handleOpenFolder = async () => {
    setLoading(true);
    try {
      await invoke("open_folder", { folder: "mods" });
      setMessage("Папка mods открыта!");
    } catch (e) {
      setMessage(`Ошибка: ${e}`);
    }
    setLoading(false);
  };

  return (
    <Portal>
      <div className="fixed inset-0 z-[100] flex items-center justify-center p-4">
        <div
          className="absolute inset-0 bg-black/60 backdrop-blur-sm"
          onClick={onClose}
        />

        <div className="relative w-full max-w-md overflow-hidden rounded-[24px] border border-white/10 bg-[#121214] shadow-2xl">
          <div className="p-6">
            <h2 className="text-xl font-semibold text-white">Ресурсы</h2>
            <p className="mt-2 text-sm text-gray-400">
              Если у вас возникли проблемы с ресурсами игры или не хватает каких-либо модов, вы можете запустить принудительную проверку и загрузку отсутствующих файлов.
            </p>

            <div className="mt-6">
              <button
                onClick={handleVerify}
                className="w-full rounded-xl bg-cyan-500/20 px-4 py-3 text-sm font-medium text-cyan-300 hover:bg-cyan-500/30 transition-colors border border-cyan-500/30"
              >
                Проверить целостность ресурсов с https://download.inflexus.world/
              </button>
            </div>

            <div className="mt-6 flex flex-col items-center">
              <button
                onClick={() => setShowAdvanced(!showAdvanced)}
                className="text-[10px] uppercase tracking-widest text-gray-600 hover:text-gray-400 transition-colors"
              >
                Ручное управление ресурсами (разработчикам)
              </button>

              {showAdvanced && (
                <div className="mt-4 w-full rounded-xl bg-black/30 p-4 border border-white/5">
                  <p className="text-xs text-gray-400 mb-3 text-center">
                    Для включения или отключения модов вручную откройте папку модов и измените расширение нужного мода (например, на .disabled).
                  </p>
                  <button
                    onClick={handleOpenFolder}
                    disabled={loading}
                    className="w-full rounded-lg bg-white/5 px-4 py-2 text-sm text-white hover:bg-white/10 transition-colors disabled:opacity-50"
                  >
                    {loading ? "Открытие..." : "Открыть папку mods"}
                  </button>
                  {message && (
                    <p className="mt-2 text-center text-xs text-emerald-400">
                      {message}
                    </p>
                  )}
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </Portal>
  );
}
