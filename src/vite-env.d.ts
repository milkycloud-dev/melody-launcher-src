// Подключаем стандартные типы Vite для поддержки импортов (.svg, .css, метаданных import.meta.env)
// Include standard Vite types to support imports (.svg, .css, import.meta.env metadata)
/// <reference types="vite/client" />

// Константы, подставляемые Vite на этапе сборки (см. define в vite.config.ts).
// Constants injected by Vite at build time (see define in vite.config.ts).

/** Версия из package.json, например "5.0.0" / Version from package.json, e.g. "5.0.0" */
declare const __APP_VERSION__: string;

/** Дата сборки в формате ДД.ММ.ГГГГ / Build date formatted as DD.MM.YYYY */
declare const __BUILD_DATE__: string;
