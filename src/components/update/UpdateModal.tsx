import { invoke } from "@tauri-apps/api/core";
import { Download } from "lucide-react";

// Свойства окна обновления / Update modal properties
interface UpdateModalProps {
  version: string; // Новая версия лаунчера / New launcher version
  updateUrl: string; // Ссылка на скачивание / Download URL
  onClose: () => void; // Обработчик закрытия / Close handler
}

export default function UpdateModal({ version, updateUrl, onClose }: UpdateModalProps) {
  // Скачивание и открытие ссылки / Download and open link
  const handleDownload = async () => {
    try {
      await invoke("open_url", { url: updateUrl });
    } catch {
      window.open(updateUrl, "_blank", "noopener,noreferrer");
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm">
      <div className="bg-[#1a1b26] border border-white/10 p-8 rounded-2xl shadow-2xl max-w-sm w-full mx-4 relative overflow-hidden">
        <div className="absolute top-0 left-0 w-full h-1 bg-gradient-to-r from-blue-500 to-purple-500" />
        
        <h2 className="text-2xl font-bold text-white mb-2 flex items-center gap-2">
          <Download className="text-blue-400" size={24} />
          Обновление!
        </h2>
        
        <p className="text-gray-300 text-sm mb-6">
          Доступна новая версия лаунчера NoteBuns (<span className="text-white font-bold">{version}</span>). 
          Пожалуйста, скачайте обновление, чтобы получить новые функции и исправления.
        </p>

        <div className="flex gap-3 w-full">
          <button
            onClick={onClose}
            className="flex-1 py-2.5 rounded-xl bg-white/5 hover:bg-white/10 text-white text-sm font-medium transition-all"
          >
            Позже
          </button>
          <button
            onClick={handleDownload}
            className="flex-[2] py-2.5 rounded-xl bg-gradient-to-r from-blue-500 to-purple-500 hover:from-blue-600 hover:to-purple-600 text-white text-sm font-bold shadow-lg shadow-blue-500/25 transition-all"
          >
            Скачать
          </button>
        </div>
      </div>
    </div>
  );
}
