import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Конфигурация Vite для фронтенда / Vite configuration for frontend
export default defineConfig({
  // Плагины React и TailwindCSS / React and TailwindCSS plugins
  plugins: [react(), tailwindcss()],
  // Предотвращаем очистку консоли Rust / Prevent clearing Rust console
  clearScreen: false,
  publicDir: "public", // Папка со статичными файлами / Static files directory
  // Настройки Dev-сервера / Dev server settings
  server: {
    port: 14320,
    strictPort: true, // Использовать только порт 14320 / Use exactly port 14320
    host: "127.0.0.1", // Слушать на 127.0.0.1 / Listen on 127.0.0.1
    watch: {
      // Игнорируем изменения в бэкенде Rust для Vite / Ignore Rust backend changes for Vite
      ignored: ["**/src-tauri/**"],
    },
  },
  // Передаем переменные окружения VITE_ и TAURI_ / Expose VITE_ and TAURI_ env vars
  envPrefix: ["VITE_", "TAURI_"],
  base: "./",
  // Настройки продакшн-сборки / Production build settings
  build: {
    outDir: "dist", // Папка вывода / Output directory
    emptyOutDir: true, // Очищать папку перед сборкой / Clear dir before build
    // Поддержка современных браузеров и Tauri webview / Support modern browsers and Tauri webview
    target: ["es2021", "chrome100", "safari13"],
    sourcemap: false, // Отключаем sourcemaps для релиза / Disable sourcemaps for release
    assetsDir: "assets",
  },
});
