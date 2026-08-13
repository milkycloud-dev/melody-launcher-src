// =============================================================================
// Боковое меню / Side menu
// =============================================================================
//
// По новому макету панель отвечает только за навигацию и ссылки: ник и кнопка
// запуска переехали вниз по центру. Разделы открываются внутри окна, а не
// отдельными модальными окнами — из-за этого «Правила» и «Что нового» здесь
// такие же пункты, как «Новости».
//
// Настройки остались модальным окном: это не раздел для чтения, а диалог,
// который заканчивается «Сохранить» или «Отмена».
//
// In the new layout the panel is responsible only for navigation and links: the
// nickname and the play button moved to the bottom centre. Sections open inside
// the window rather than as separate modals — which is why "Rules" and "What's
// new" are entries here just like "News".
//
// Settings stayed a modal: it is not a section to read but a dialog that ends
// with "Save" or "Cancel".
// =============================================================================

import { Icon, NavItem, SectionLabel, SocialButton, StreamerChip } from "../../design/ds";
import { openExternalSafely } from "../../utils/safeOpen";
import { useState } from "react";
import HostAvatar from "./HostAvatar";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { useUiText } from "../../context/UiTextContext";

export type Section = "news" | "shop" | "rules" | "changelog";

type Props = {
  section: Section;
  onSection: (s: Section) => void;
  onSettings: () => void;
  onNewsEditor: () => void;
  isEditor?: boolean;
  settingsOpen: boolean;
  /// Кто из ведущих сейчас в эфире. Пустой список — значит не знаем, и точка в
  /// чипе не горит: гореть по умолчанию значило бы врать.
  /// Which hosts are live now. An empty list means we do not know, and the dot
  /// on the chip stays dark: lighting it by default would be a lie.
  liveHosts?: string[];
};

type NavEntry = { id: Section; label: string; icon: string };

/// Пункты меню перечислены с их ключами явно, а не собираются из `id`.
///
/// Шаблонная строка `nav.${id}` выглядела короче, но такой ключ невозможно
/// найти в коде — и он не попадал в файл с надписями, то есть переименовать
/// пункт с сервера было бы нельзя.
///
/// The menu entries list their keys explicitly rather than deriving them from
/// `id`. A template `nav.${id}` looked shorter, but such a key cannot be found
/// in the source — so it never reached the strings file, meaning an entry could
/// not be renamed from the server.
const APP_VERSION = "6.0.3";

const navEntries = (t: (k: string, f: string) => string): NavEntry[] => [
  { id: "news", label: t("nav.news", "Новости"), icon: "newspaper" },
  { id: "shop", label: t("nav.shop", "Магазин"), icon: "shopping-bag" },
  { id: "rules", label: t("nav.rules", "Правила"), icon: "file-text" },
  { id: "changelog", label: t("nav.changelog", "Что нового"), icon: "sparkles" },
];

const COMPACT_KEY = "notebuns.sidebar.compact";
const NEWS_HIDDEN_KEY = "notebuns.news.hidden";

const SidebarNav = ({
  section,
  onSection,
  onSettings,
  onNewsEditor,
  isEditor = false,
  settingsOpen,
  liveHosts = [],
}: Props) => {
  const { config } = useRemoteConfig();
  const { t, link } = useUiText();

  const [compact, setCompact] = useState(
    () => localStorage.getItem(COMPACT_KEY) === "1",
  );
  const [newsHidden, setNewsHidden] = useState(
    () => localStorage.getItem(NEWS_HIDDEN_KEY) === "1",
  );

  const toggleCompact = () => {
    setCompact((was) => {
      const next = !was;
      localStorage.setItem(COMPACT_KEY, next ? "1" : "0");
      return next;
    });
  };

  const toggleNews = () => {
    setNewsHidden((was) => {
      const next = !was;
      localStorage.setItem(NEWS_HIDDEN_KEY, next ? "1" : "0");
      window.dispatchEvent(new CustomEvent("news-visibility", { detail: !next }));
      return next;
    });
  };

  return (
    <aside
      className={`${compact ? "w-[64px] px-2" : "w-[174px] px-2.5"} shrink-0 flex flex-col gap-3.5 py-3.5 relative z-20 transition-[width] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)]`}
      style={{
        background: "var(--glass-regular)",
        backdropFilter: "var(--glass-blur)",
        WebkitBackdropFilter: "var(--glass-blur)",
        borderRight: "1px solid var(--glass-hairline)",
        boxShadow: "inset 0 1px 0 rgba(255,255,255,.10)",
      }}
    >
      <div className={`flex items-center gap-2 min-w-0 ${compact ? "flex-col px-0" : "px-1"}`}>
        <img
          src={config.launcher_logo || "/images/notebuns_icon_64.png"}
          srcSet={
            config.launcher_logo
              ? undefined
              : "/images/notebuns_icon_32.png 32w, /images/notebuns_icon_64.png 64w, "
                + "/images/notebuns_icon_128.png 128w"
          }
          sizes="26px"
          alt="NoteBuns"
          width={26}
          height={26}
          className="block w-[26px] h-[26px] rounded-md"
          style={{ imageRendering: "auto" }}
          onError={(e) => {
            // Битая серверная ссылка возвращает нас к своей картинке, но ровно
            // один раз: иначе ошибка загрузки крутилась бы по кругу.
            // A broken server link falls back to the local picture exactly once:
            // otherwise the load error would loop.
            if (!e.currentTarget.src.endsWith("/images/notebuns_icon.png")) {
              e.currentTarget.src = "/images/notebuns_icon.png";
            } else {
              e.currentTarget.style.display = "none";
            }
          }}
        />
        {compact ? null : (
          <span className="font-bold text-[15px] tracking-tight text-white select-none">
            NoteBuns
          </span>
        )}
        {compact ? null : <div className="flex-1" />}
        <button
          onClick={toggleCompact}
          title={compact ? "Развернуть меню" : "Свернуть меню"}
          className={`${compact ? "w-full h-6" : "w-7 h-7"} shrink-0 grid place-items-center rounded-lg text-gray-400 hover:text-white hover:bg-white/[.10] transition-colors cursor-pointer`}
          style={compact ? { background: "rgba(255,255,255,.05)" } : undefined}
        >
          <Icon name={compact ? "chevron-right" : "chevron-left"} size={14} />
        </button>
      </div>

      <nav className="flex flex-col gap-0.5">
        {navEntries(t).map((item) => (
          <NavItem
            key={item.id}
            label={compact ? "" : item.label}
            title={item.label}
            active={section === item.id}
            onClick={() => onSection(item.id)}
            style={compact ? { justifyContent: "center", padding: "9px 0", gap: 0 } : undefined}
            icon={<Icon name={item.icon} size={18} />}
            trailing={
              item.id === "news" && !compact ? (
                <span
                  role="button"
                  tabIndex={0}
                  title={newsHidden ? "Показать новости" : "Скрыть новости"}
                  onClick={(e) => {
                    e.stopPropagation();
                    toggleNews();
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") {
                      e.stopPropagation();
                      toggleNews();
                    }
                  }}
                  className="grid place-items-center w-5 h-5 rounded-md text-gray-500 hover:text-white hover:bg-white/[.10] transition-colors"
                >
                  <Icon name={newsHidden ? "eye-off" : "eye"} size={13} />
                </span>
              ) : null
            }
          />
        ))}

        {/* Пункт появляется только у тех, чьё устройство внесено командой
            /gate news add. Остальные его не видят вовсе — иначе кнопка
            дразнила бы отказом. */}
        {isEditor ? (
          <>
            <div className="my-1 h-px bg-white/[.08]" />
            <NavItem
              label={compact ? "" : t("nav.news_editor", "Редактор")}
              title={t("nav.news_editor", "Редактор")}
              style={compact ? { justifyContent: "center", padding: "9px 0", gap: 0 } : undefined}
              onClick={onNewsEditor}
              icon={<Icon name="pencil" size={16} />}
            />
          </>
        ) : null}
      </nav>

      <div className="flex-1 min-h-[12px]" />

      <section className={compact ? "flex flex-col gap-2.5 items-center" : "flex flex-col gap-2"}>
        {compact ? null : (
          <SectionLabel>{t("sidebar.vtubers", "Витуберы")}</SectionLabel>
        )}
        {compact ? (
          <>
            <HostAvatar
              name={t("host.cinaminnie", "cinaminnie")}
              avatar="/images/cinaminnie_icon.png"
              live={liveHosts.includes("cinaminnie")}
              onClick={() =>
                openExternalSafely(link("twitch.cinaminnie", "https://twitch.tv/cinaminnie"))
              }
            />
            <HostAvatar
              name={t("host.meowlody", "meowlody_note")}
              avatar="/images/meowlody_note_icon.png"
              live={liveHosts.includes("meowlody_note")}
              onClick={() =>
                openExternalSafely(link("twitch.meowlody", "https://twitch.tv/meowlody_note"))
              }
            />
          </>
        ) : (
          <>
            <StreamerChip
              name={t("host.cinaminnie", "cinaminnie")}
              avatar="/images/cinaminnie_icon.png"
              live={liveHosts.includes("cinaminnie")}
              style={{ width: "100%" }}
              onClick={() =>
                openExternalSafely(link("twitch.cinaminnie", "https://twitch.tv/cinaminnie"))
              }
            />
            <StreamerChip
              name={t("host.meowlody", "meowlody_note")}
              avatar="/images/meowlody_note_icon.png"
              live={liveHosts.includes("meowlody_note")}
              style={{ width: "100%" }}
              onClick={() =>
                openExternalSafely(link("twitch.meowlody", "https://twitch.tv/meowlody_note"))
              }
            />
          </>
        )}
      </section>

      <section className={compact ? "flex flex-col gap-2 items-center" : "flex flex-col gap-2"}>
        {compact ? null : (
          <SectionLabel>{t("sidebar.community", "Сообщество")}</SectionLabel>
        )}
        <div className={compact ? "flex flex-col gap-1.5 items-center" : "flex gap-2"}>
          {compact ? null : (
            <SocialButton
              brand="website"
              label={t("sidebar.site", "notebuns.inflexus.world")}
              icon={<Icon name="globe" size={18} />}
              style={{ flex: 1 }}
              onClick={() => openExternalSafely(link("site", "https://notebuns.inflexus.world"))}
            />
          )}
          <SocialButton
            brand="discord"
            style={compact ? { background: "transparent", border: "none" } : { flex: 1 }}
            onClick={() =>
              openExternalSafely(link("discord", config.link_discord || "https://discord.gg/ATrVAemPtA"))
            }
          />
          <SocialButton
            brand="telegram"
            style={compact ? { background: "transparent", border: "none" } : { flex: 1 }}
            onClick={() =>
              openExternalSafely(link("telegram", config.link_telegram || "https://t.me/notebuns_minecraft"))
            }
          />
        </div>
      </section>

      <NavItem
        label={compact ? "" : t("nav.settings", "Настройки")}
        title={t("nav.settings", "Настройки")}
        active={settingsOpen}
        onClick={onSettings}
        style={compact ? { justifyContent: "center", padding: "9px 0", gap: 0 } : undefined}
        icon={<Icon name="settings" size={18} />}
      />

      {compact ? null : (
        <div className="px-2 pb-0.5 text-[11px] text-gray-500 tabular-nums select-none">
          {t("sidebar.version", "Версия")} {APP_VERSION}
        </div>
      )}
    </aside>
  );
};

export default SidebarNav;
