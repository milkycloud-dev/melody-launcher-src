import { useCallback, useEffect, useMemo, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import "./App.css";
import SidebarNav, { type Section } from "./components/sidebar/SidebarNav";
import Dock from "./components/dock/Dock";
import LaunchModals from "./components/launch/LaunchModals";
import NewsV6 from "./components/news/NewsV6";
import ShopPanel from "./components/shop/ShopPanel";
import OfflineNotice from "./components/net/OfflineNotice";
import UpdateAccessNotice from "./components/net/UpdateAccessNotice";
import UpdatedToast from "./components/update/UpdatedToast";
import { markVersionSeen } from "./utils/updateAccess";
import { useUpdateAccess } from "./context/UpdateAccessContext";
import NewsEditor from "./components/news/NewsEditor";
import ChangelogModal from "./components/changelog/ChangelogModal";
import PlaySplashOverlay from "./components/splash/PlaySplashOverlay";
import AntiCheatBanModal from "./components/anticheat/AntiCheatBanModal";
import KickNoticeModal from "./components/ban/KickNoticeModal";
import VtuberBackdrop from "./components/backdrop/VtuberBackdrop";
import SecurityNoticeModal, {
  type SecurityNotice,
} from "./components/notice/SecurityNoticeModal";
import { useRemoteConfig } from "./context/RemoteConfigContext";
import { useLive } from "./context/LiveContext";
import { useUiText } from "./context/UiTextContext";
import { readHosts, readPages, readShopMode, readShow, readTimings } from "./live/schema";
import AnnouncementModal from "./components/notice/AnnouncementModal";
import CustomPage from "./components/page/CustomPage";
import UpdateRequiredNotice from "./components/net/UpdateRequiredNotice";
import { openExternalSafely } from "./utils/safeOpen";

export function useAppVersion(): string {
  const [version, setVersion] = useState("");
  useEffect(() => {
    getVersion().then(setVersion).catch(() => {});
  }, []);
  return version;
}


function App() {
  // Открываем изначально скрытое окно только после завершения монтирования React элементов
  useEffect(() => {
    getCurrentWindow().show().catch(() => {});
  }, []);
  // Настройки берём из общего контекста. Загрузку/обновление делает провайдер:
  // сперва мгновенно отдаёт кэш, затем подменяет свежими данными с сервера,
  // поэтому здесь достаточно просто прочитать актуальное значение.
  // Settings come from the shared context. The provider handles loading/refreshing:
  // it returns the cache instantly, then swaps in fresh server data, so here we
  // just read the current value.
  const { config } = useRemoteConfig();
  const live = useLive();
  const streamCheckSec = readTimings(live).streamCheckSec;
  const { link } = useUiText();
  const appVersion = useAppVersion();
  const hostList = useMemo(() => readHosts(live), [live]);
  const hostLogins = hostList.map((h) => h.login).join(",");
  const [updateRequired, setUpdateRequired] = useState<string | null>(null);

  useEffect(() => {
    const off = listen<string>("update-required", (e) => {
      let min = "";
      try {
        min = String(JSON.parse(e.payload || "{}").min_version || "");
      } catch {
        min = "";
      }
      setUpdateRequired(min);
    });
    return () => {
      off.then((f) => f());
    };
  }, []);

  // Фон лаунчера: серверную картинку применяем ТОЛЬКО после успешной предзагрузки,
  // иначе битая ссылка оставила бы окно без фона. Встроенной картинки нет: до загрузки фон просто тёмный.
  // Launcher background: apply the server image ONLY after a successful preload,
  // otherwise a broken link would leave the window without a background.
  const [bgUrl, setBgUrl] = useState("");
  useEffect(() => {
    const remoteBg = config.launcher_bg;
    if (!remoteBg) return;
    const probe = new Image();
    probe.onload = () => setBgUrl(remoteBg);
    probe.src = remoteBg;
  }, [config.launcher_bg]);

  const backgroundImage = bgUrl ? `url('${bgUrl}')` : undefined;

  // Уведомление об обработке данных: показывается ровно один раз за всё время.
  // Пока отметка не прочитана из конфига, окно не показываем вовсе, иначе оно
  // мигнуло бы на долю секунды у тех, кто его уже принял.
  //
  // Data-processing notice: shown exactly once ever. Until the flag is read from
  // the config the window is not rendered at all, otherwise it would flash for
  // a split second for people who had already accepted it.
  const [noticeOpen, setNoticeOpen] = useState(false);
  const [noticeMode, setNoticeMode] = useState<"consent" | "review">("consent");
  const [notice, setNotice] = useState<SecurityNotice | null>(null);
  const [section, setSection] = useState<Section>("news");
  const [openPage, setOpenPage] = useState<string | null>(null);
  const [newsEditorOpen, setNewsEditorOpen] = useState(false);
  const [isEditor, setIsEditor] = useState(false);
  const [newsSeed, setNewsSeed] = useState(0);
  const [changelogOpen, setChangelogOpen] = useState(false);
  const [liveHosts, setLiveHosts] = useState<string[]>([]);
  const [newsVisible, setNewsVisible] = useState(
    () => localStorage.getItem("notebuns.news.hidden") !== "1",
  );

  useEffect(() => {
    const onToggle = (e: Event) =>
      setNewsVisible(Boolean((e as CustomEvent<boolean>).detail));
    window.addEventListener("news-visibility", onToggle);
    return () => window.removeEventListener("news-visibility", onToggle);
  }, []);

  useEffect(() => {
    const hosts = hostLogins ? hostLogins.split(",") : [];
    if (!hosts.length) return;
    if (import.meta.env.DEV && import.meta.env.VITE_SIM_LIVE) {
      setLiveHosts(hosts);
      return;
    }
    const tick = () => {
      invoke<Record<string, boolean>>("check_broadcast", { logins: hosts })
        .then((map) => setLiveHosts(hosts.filter((h) => map?.[h])))
        .catch(() => { });
    };
    tick();
    const id = setInterval(tick, streamCheckSec * 1000);
    return () => clearInterval(id);
  }, [hostLogins, streamCheckSec]);

  // Сообщение об обновлении. Отметка перезаписывается сразу после чтения,
  // поэтому следующий запуск сравнивает версию саму с собой и молчит. Обещание
  // «ровно один раз» держится именно на этом.
  //
  // Ждём ответа о принятом уведомлении: он отличает нового человека от того,
  // кто просто обновился со сборки, ещё не умевшей ставить отметку.
  const [updatedTo, setUpdatedTo] = useState("");
  const closeUpdatedToast = useCallback(() => setUpdatedTo(""), []);
  const markVersion = useCallback((knownUser: boolean) => {
    const announce = markVersionSeen(localStorage, appVersion, knownUser);
    if (announce) setUpdatedTo(announce);
  }, [appVersion]);

  // Проверка связи с сервером обновлений живёт в общем состоянии: её ответ
  // нужен и здесь для окна, и нижней панели для кнопки «Играть».
  const { access, state: accessState, checking: accessChecking, noticeOpen: accessNoticeOpen, recheck, closeNotice } =
    useUpdateAccess();

  useEffect(() => {
    invoke<boolean>("is_news_editor")
      .then((v) => setIsEditor(Boolean(v)))
      .catch(() => setIsEditor(false));
  }, []);
  const [settingsOpen, setSettingsOpen] = useState(false);

  useEffect(() => {
    if (!appVersion) return;
    invoke<boolean>("is_notice_accepted")
      .then(async (accepted) => {
        // Принятое уведомление означает, что лаунчер у человека не первый раз.
        markVersion(Boolean(accepted));
        if (accepted) return;

        const loaded = await invoke<SecurityNotice>("fetch_security_notice");
        // enabled:false: выключатель на стороне сервера, окно не показываем.
        // enabled:false is the server-side kill switch, the window stays hidden.
        if (!loaded?.enabled) return;

        setNotice(loaded);
        setNoticeMode("consent");
        setNoticeOpen(true);
      })
      // Ответа нет, но отметку всё равно ставим, иначе следующий запуск объявил
      // бы обновлением обычный старт.
      .catch(() => markVersion(false));
  }, [markVersion, appVersion]);

  // Открытие по кнопке «Условия использования» в боковом меню.
  //
  // Текст запрашивается заново по действию игрока, а не хранится с первого
  // показа: правила правятся на сервере, и показывать сохранённую редакцию
  // годичной давности было бы хуже, чем один запрос по клику.
  //
  // Выключатель enabled здесь намеренно НЕ проверяется: он гасит обязательное
  // окно при запуске, но не должен прятать правила от того, кто открыл их сам.
  //
  // Opened from the "Terms of use" entry in the sidebar.
  //
  // The text is re-fetched on the player's action rather than kept from the
  // first showing: the rules are edited on the server, and showing a year-old
  // stored revision would be worse than one request per click.
  //
  // The enabled kill switch is deliberately NOT checked here: it suppresses the
  // mandatory startup window, but must not hide the rules from someone who
  // asked to see them.
  useEffect(() => {
    const openTerms = async () => {
      try {
        const loaded = await invoke<SecurityNotice>("fetch_security_notice");
        setNotice(loaded);
        setNoticeMode("review");
        setNoticeOpen(true);
      } catch (err) {
        console.error("[Notice] Не удалось загрузить условия:", err);
      }
    };
    window.addEventListener("open-terms", openTerms);
    return () => window.removeEventListener("open-terms", openTerms);
  }, []);

  // Показывать блок новостей, если он не отключён в серверных настройках.
  // Show the news block unless it is disabled in server settings.
  const showNews = config.enable_news !== false;
  const show = readShow(live);
  const pages = readPages(live);
  const page = openPage ? pages[openPage] : undefined;

  return (
    <div
      className="relative flex h-screen w-screen bg-cover overflow-hidden bg-[#0f1117] transition-all duration-700"
      style={{ backgroundImage }}
    >
      {/* Фон с ведущими поверх старой картинки: серверный launcher_bg остаётся
          подложкой на случай, если картинки ведущих не подгрузились.
          The host backdrop over the old picture: the server launcher_bg stays
          underneath in case the host artwork did not load. */}
      <VtuberBackdrop />
      {show.offlineNotice ? <OfflineNotice /> : null}
      {updatedTo && show.updatedToast ? (
        <UpdatedToast
          version={updatedTo}
          onWhatsNew={() => {
            setUpdatedTo("");
            setChangelogOpen(true);
          }}
          onClose={closeUpdatedToast}
        />
      ) : null}
      {/* Окно об уведомлении о данных важнее: оно спрашивает согласие, и два
          диалога поверх друг друга человек читать не станет. */}
      {accessNoticeOpen && access && !noticeOpen && show.accessNotice ? (
        <UpdateAccessNotice
          access={access}
          mode={accessState === "blocked" ? "blocked" : "fallback"}
          checking={accessChecking}
          onRetry={recheck}
          onClose={closeNotice}
        />
      ) : null}
      {updateRequired !== null ? (
        <UpdateRequiredNotice minVersion={updateRequired} onClose={() => setUpdateRequired(null)} />
      ) : null}
      <PlaySplashOverlay />
      {show.anticheatModal ? <AntiCheatBanModal /> : null}
      {show.kickModal ? <KickNoticeModal /> : null}
      {!noticeOpen ? <AnnouncementModal /> : null}
      <SecurityNoticeModal
        open={noticeOpen}
        notice={notice}
        mode={noticeMode}
        onClose={() => setNoticeOpen(false)}
      />
      <LaunchModals settingsOpen={settingsOpen} onSettingsClose={() => setSettingsOpen(false)} />
      <ChangelogModal
        open={changelogOpen}
        onClose={() => setChangelogOpen(false)}
        currentVersion={appVersion}
      />
      <NewsEditor
        open={newsEditorOpen}
        onClose={() => setNewsEditorOpen(false)}
        onPublished={() => setNewsSeed((n) => n + 1)}
      />

      {/* Меню и контент лежат НАД фоном: без своего слоя они оказались бы под
          затемнением и артворком.
          The menu and the content sit ABOVE the backdrop: without a layer of
          their own they would end up under the scrim and the artwork. */}
      <div className="relative z-10 flex flex-col flex-1 min-w-0 overflow-hidden">
        <div className="flex flex-1 min-h-0">
          <SidebarNav
            section={section}
            openPage={page ? openPage : null}
            onPage={(id) => setOpenPage(id)}
            onSection={(next) => {
              if (next === "rules") {
                window.dispatchEvent(new Event("open-terms"));
                return;
              }
              if (next === "changelog") {
                setChangelogOpen(true);
                return;
              }
              if (next === "shop" && readShopMode(live) === "external") {
                openExternalSafely(link("shop", config.link_shop || "https://notebuns.inflexus.world/store"));
                return;
              }
              setOpenPage(null);
              setSection(next);
            }}
            settingsOpen={settingsOpen}
            onSettings={() => setSettingsOpen(true)}
            isEditor={isEditor}
            onNewsEditor={() => setNewsEditorOpen(true)}
            liveHosts={liveHosts}
            hosts={hostList}
            appVersion={appVersion}
          />

          <div className="flex flex-col flex-1 min-w-0 overflow-hidden relative">
            <main className="flex-1 min-h-0 flex flex-col overflow-hidden px-6 py-4">
              {page ? <CustomPage page={page} /> : null}
              {!page && section === "news" && showNews && newsVisible && <NewsV6 key={newsSeed} />}
              {!page && section === "shop" && <ShopPanel />}
            </main>
            <Dock />
          </div>
        </div>
      </div>
    </div>
  );
}

export default App;
