// =============================================================================
// Боковое меню / Side menu
// =============================================================================
//
// По новому макету панель отвечает только за навигацию и ссылки: ник и кнопка
// запуска переехали вниз по центру. Разделы открываются внутри окна, а не
// отдельными модальными окнами. Из-за этого «Правила» и «Что нового» здесь
// такие же пункты, как «Новости».
//
// Настройки остались модальным окном: это не раздел для чтения, а диалог,
// который заканчивается «Сохранить» или «Отмена».
//
// In the new layout the panel is responsible only for navigation and links: the
// nickname and the play button moved to the bottom centre. Sections open inside
// the window rather than as separate modals, which is why "Rules" and "What's
// new" are entries here just like "News".
//
// Settings stayed a modal: it is not a section to read but a dialog that ends
// with "Save" or "Cancel".
// =============================================================================

import { Icon, NavItem, SectionLabel, SocialButton, StreamerChip } from "../../design/ds";
import { openExternalSafely } from "../../utils/safeOpen";
import { useEffect, useState } from "react";
import HostAvatar from "./HostAvatar";
import TopSidebar from "../top/TopPlayers";
import { useRemoteConfig } from "../../context/RemoteConfigContext";
import { useUiText } from "../../context/UiTextContext";
import { useLive } from "../../context/LiveContext";
import {
  readCommunity,
  readSidebar,
  readSidebarSections,
  readVersionPlace,
  readLayoutFlags,
  type HostConfig,
} from "../../live/schema";

export type Section = "news" | "shop" | "rules" | "changelog";

type Props = {
  section: Section;
  onSection: (s: Section) => void;
  onSettings: () => void;
  onNewsEditor: () => void;
  onPage?: (page: string) => void;
  openPage?: string | null;
  isEditor?: boolean;
  settingsOpen: boolean;
  /// Кто из ведущих сейчас в эфире. Пустой список значит, что не знаем, и точка в
  /// чипе не горит: гореть по умолчанию значило бы врать.
  /// Which hosts are live now. An empty list means we do not know, and the dot
  /// on the chip stays dark: lighting it by default would be a lie.
  liveHosts?: string[];
  hosts?: HostConfig[];
  appVersion?: string;
};

type NavEntry = { id: string; label: string; icon: string; url?: string; page?: string };

const BUILTIN_ICONS: Record<string, string> = {
  news: "newspaper",
  shop: "shopping-bag",
  rules: "file-text",
  settings: "settings",
  changelog: "sparkles",
};

const builtinLabel = (t: (k: string, f: string) => string, id: string): string =>
  id === "news"
    ? t("nav.news", "Новости")
    : id === "shop"
      ? t("nav.shop", "Магазин")
      : id === "rules"
        ? t("nav.rules", "Правила")
        : id === "settings"
          ? t("nav.settings", "Настройки")
          : t("nav.changelog", "Что нового");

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
  hosts = [],
  appVersion = "",
  onPage,
  openPage = null,
}: Props) => {
  const { config } = useRemoteConfig();
  const { t, link } = useUiText();
  const live = useLive();
  const nav: NavEntry[] = readSidebar(live)
    .filter((item) => item.visible)
    .map((item) => ({
      id: item.id,
      url: item.url,
      page: item.page,
      label: item.label ?? (item.url ? item.id : builtinLabel(t, item.id)),
      icon: item.icon ?? BUILTIN_ICONS[item.id] ?? "link",
    }));
  const community = readCommunity(live).filter((c) => c.visible).map((c) => c.id);
  const sections = readSidebarSections(live);
  const flags = readLayoutFlags(live);
  const versionPlace = appVersion ? readVersionPlace(live) : "hidden";
  const versionText = `${t("sidebar.version", "Версия")} ${appVersion}`;

  const [compact, setCompact] = useState(
    () => localStorage.getItem(COMPACT_KEY) === "1",
  );
  const [newsHidden, setNewsHidden] = useState(
    () => localStorage.getItem(NEWS_HIDDEN_KEY) === "1",
  );

  useEffect(() => {
    if (!flags.collapse && compact) setCompact(false);
  }, [flags.collapse, compact]);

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
        {flags.logo ? (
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
        ) : null}
        {compact || (!flags.title && versionPlace !== "header") ? null : (
          <div className="flex flex-col min-w-0 leading-tight">
            {flags.title ? (
              <span className="font-bold text-[15px] tracking-tight text-white select-none">
                {t("sidebar.title", "NoteBuns")}
              </span>
            ) : null}
            {versionPlace === "header" ? (
              <button
                type="button"
                onClick={() => onSection("changelog")}
                title={t("sidebar.version_hint", "Что нового в этой версии")}
                className="self-start text-[11px] text-gray-400 hover:text-white tabular-nums select-none cursor-pointer transition-colors"
              >
                {versionText}
              </button>
            ) : null}
          </div>
        )}
        {compact ? null : <div className="flex-1" />}
        {flags.collapse ? (
        <button
          onClick={toggleCompact}
          title={compact ? t("sidebar.expand", "Развернуть меню") : t("sidebar.collapse", "Свернуть меню")}
          className={`${compact ? "w-full h-6" : "w-7 h-7"} shrink-0 grid place-items-center rounded-lg text-gray-400 hover:text-white hover:bg-white/[.10] transition-colors cursor-pointer`}
          style={compact ? { background: "rgba(255,255,255,.05)" } : undefined}
        >
          <Icon name={compact ? "chevron-right" : "chevron-left"} size={14} />
        </button>
        ) : null}
      </div>

      <nav className="flex flex-col gap-0.5">
        {nav.map((item) => (
          <NavItem
            key={item.id}
            label={
              compact ? (
                ""
              ) : item.id === "changelog" && versionPlace === "changelog" ? (
                <span className="flex flex-col leading-tight">
                  <span className="truncate">{item.label}</span>
                  <span className="truncate text-[11px] text-gray-500 tabular-nums">{versionText}</span>
                </span>
              ) : (
                item.label
              )
            }
            title={item.label}
            active={item.page ? openPage === item.page : item.id === "settings" ? settingsOpen : !openPage && section === item.id}
            onClick={() =>
              item.page
                ? onPage?.(item.page)
                : item.url
                ? openExternalSafely(item.url)
                : item.id === "settings"
                  ? onSettings()
                  : onSection(item.id as Section)
            }
            style={compact ? { justifyContent: "center", padding: "9px 0", gap: 0 } : undefined}
            icon={<Icon name={item.icon} size={18} />}
            trailing={
              item.id === "news" && !compact && flags.newsToggle ? (
                <span
                  role="button"
                  tabIndex={0}
                  title={newsHidden ? t("news.show", "Показать новости") : t("news.hide", "Скрыть новости")}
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
            /gate news add. Остальные его не видят вовсе, иначе кнопка
            дразнила бы отказом. */}
        {isEditor && flags.editorButton ? (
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

      {sections.vtubers && hosts.length ? (
      <section className={compact ? "flex flex-col gap-2.5 items-center" : "flex flex-col gap-2"}>
        {compact ? null : (
          <SectionLabel>{t("sidebar.vtubers", "Стримеры")}</SectionLabel>
        )}
        {hosts.map((host) =>
          compact ? (
            <HostAvatar
              key={host.login}
              name={host.name}
              avatar={host.avatar}
              live={liveHosts.includes(host.login)}
              onClick={() => openExternalSafely(host.url)}
            />
          ) : (
            <StreamerChip
              key={host.login}
              name={host.name}
              avatar={host.avatar}
              live={liveHosts.includes(host.login)}
              style={{ width: "100%" }}
              onClick={() => openExternalSafely(host.url)}
            />
          ),
        )}
      </section>
      ) : null}

      <TopSidebar compact={compact} />

      {sections.community && community.length ? (
      <section className={compact ? "flex flex-col gap-2 items-center" : "flex flex-col gap-2"}>
        {compact ? null : (
          <SectionLabel>{t("sidebar.community", "Сообщество")}</SectionLabel>
        )}
        <div className={compact ? "flex flex-col gap-1.5 items-center" : "flex gap-2"}>
          {community.map((id) =>
            id === "site" ? (
              compact ? null : (
                <SocialButton
                  key="site"
                  brand="website"
                  label={t("sidebar.site", "notebuns.inflexus.world")}
                  icon={<Icon name="globe" size={18} />}
                  style={{ flex: 1 }}
                  onClick={() => openExternalSafely(link("site", "https://notebuns.inflexus.world"))}
                />
              )
            ) : id === "discord" ? (
              <SocialButton
                key="discord"
                brand="discord"
                style={compact ? { background: "transparent", border: "none" } : { flex: 1 }}
                onClick={() =>
                  openExternalSafely(link("discord", config.link_discord || "https://discord.gg/ATrVAemPtA"))
                }
              />
            ) : (
              <SocialButton
                key="telegram"
                brand="telegram"
                style={compact ? { background: "transparent", border: "none" } : { flex: 1 }}
                onClick={() =>
                  openExternalSafely(link("telegram", config.link_telegram || "https://t.me/notebuns_minecraft"))
                }
              />
            ),
          )}
        </div>
      </section>
      ) : null}

    </aside>
  );
};

export default SidebarNav;
