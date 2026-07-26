// =============================================================================
// Безопасное открытие внешних ссылок / Safe external link opening
// =============================================================================
//
// Ссылки в лаунчере приходят из удалённых источников (remote config, news.json,
// BlueMap URL). Их нельзя передавать в window.open без проверки схемы: URL вида
// `javascript:...` выполнится в окне с живой ссылкой window.opener на лаунчер,
// где доступен объект window.__TAURI__.
//
// Links in the launcher come from remote sources (remote config, news.json,
// BlueMap URL). They must never reach window.open unchecked: a `javascript:` URL
// executes in a window holding a live window.opener reference back to the
// launcher, where the window.__TAURI__ object is reachable.
// =============================================================================

import { openUrl } from "@tauri-apps/plugin-opener";

/** Разрешённые схемы для внешних ссылок / Allowed schemes for external links */
const ALLOWED_PROTOCOLS = ["http:", "https:", "mailto:"];

/**
 * Проверяет, что URL безопасен для открытия во внешнем браузере.
 * Отклоняет javascript:, data:, file:, blob: и любые нестандартные схемы.
 *
 * Checks that a URL is safe to open in an external browser.
 * Rejects javascript:, data:, file:, blob: and any non-standard scheme.
 */
export function isSafeExternalUrl(url: string): boolean {
  if (!url || typeof url !== "string") return false;
  const trimmed = url.trim();
  if (!trimmed || trimmed === "#") return false;

  try {
    // Второй аргумент не задаём: относительные URL должны отклоняться,
    // внешняя ссылка обязана быть абсолютной.
    // No base argument on purpose: relative URLs must be rejected,
    // an external link has to be absolute.
    const parsed = new URL(trimmed);
    return ALLOWED_PROTOCOLS.includes(parsed.protocol.toLowerCase());
  } catch {
    return false;
  }
}

/**
 * Открывает ссылку в системном браузере через Tauri opener.
 * При отказе плагина откатывается на window.open — но только если схема
 * прошла проверку. Небезопасные URL не открываются вообще.
 *
 * Opens a link in the system browser via the Tauri opener.
 * Falls back to window.open if the plugin refuses — but only when the scheme
 * passed validation. Unsafe URLs are not opened at all.
 */
export async function openExternalSafely(url: string): Promise<void> {
  if (!isSafeExternalUrl(url)) {
    console.warn("[safeOpen] Заблокирована небезопасная ссылка:", url);
    return;
  }

  try {
    await openUrl(url);
  } catch (err) {
    console.warn("[safeOpen] Tauri opener недоступен, откат на window.open:", err);
    window.open(url, "_blank", "noopener,noreferrer");
  }
}
