import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

import { readFileSync } from "node:fs";

// package.json читается через fs, а не через import с атрибутом type: "json".
// Импорт JSON потребовал бы resolveJsonModule в tsconfig.node.json и поддержки
// import attributes и сборщиком, и Node — лишние точки отказа в CI.
//
// package.json is read via fs rather than an import with a type: "json"
// attribute. A JSON import would require resolveJsonModule in tsconfig.node.json
// plus import-attribute support in both the bundler and Node — extra CI failure
// points for no benefit.
const pkg = JSON.parse(
  readFileSync(new URL("./package.json", import.meta.url), "utf-8"),
) as { version: string };

// Конфигурация Vite для фронтенда / Vite configuration for frontend
export default defineConfig({
  // Версия и дата сборки подставляются на этапе компиляции из package.json.
  // Раньше версия была захардкожена в Sidebar.tsx и молча устаревала при каждом
  // релизе: интерфейс показывал игроку версию, которой он уже не пользуется.
  //
  // The version and build date are injected at compile time from package.json.
  // The version used to be hardcoded in Sidebar.tsx and silently went stale on
  // every release: the UI showed the player a version they were no longer running.
  define: {
    __APP_VERSION__: JSON.stringify(pkg.version),
    __BUILD_DATE__: JSON.stringify(
      new Date().toLocaleDateString("ru-RU", {
        day: "2-digit",
        month: "2-digit",
        year: "numeric",
      }),
    ),
  },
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
  test: {
    environment: "jsdom",
    globals: true,
    include: ["src/**/*.test.tsx", "src/**/*.test.ts"],
  },
});
