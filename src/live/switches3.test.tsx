import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Live } from "./schema";
import { readAnnouncements, readHosts, readShow } from "./schema";
import { validateUsername } from "../context/LaunchContext";

let live: Live | null = null;
let nick = "Sylvan";
const invoke = vi.fn();
const openExternal = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("../context/LiveContext", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../context/LiveContext")>();
  return { ...actual, useLive: () => live };
});
vi.mock("../context/RemoteConfigContext", () => ({ useRemoteConfig: () => ({ config: {} }) }));
vi.mock("../context/LaunchContext", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../context/LaunchContext")>();
  return { ...actual, useLaunch: () => ({ userConfig: { username: nick } }) };
});
vi.mock("../utils/safeOpen", () => ({ openExternalSafely: (url: string) => openExternal(url) }));

import AnnouncementModal from "../components/notice/AnnouncementModal";
import CustomPage from "../components/page/CustomPage";
import SidebarNav from "../components/sidebar/SidebarNav";

beforeEach(() => {
  live = null;
  nick = "Sylvan";
  invoke.mockReset();
  invoke.mockResolvedValue(null);
  openExternal.mockReset();
  localStorage.clear();
});

afterEach(() => {
  document.documentElement.className = "";
});

describe("live.json: объявления при старте", () => {
  it("общее объявление показывается при каждом запуске, личное только своему нику", async () => {
    live = {
      announcements: [
        { id: "all", title: "Всем", text: "Сервер обновится ночью" },
        { id: "mine", title: "Лично", text: "Зайдите в Discord", players: ["sylvan"] },
        { id: "other", title: "Не мне", text: "секрет", players: ["Someone"] },
      ],
    };
    const first = render(<AnnouncementModal />);
    expect(screen.getByText("Сервер обновится ночью")).toBeTruthy();
    await userEvent.click(screen.getByText("Понятно"));
    expect(screen.getByText("Зайдите в Discord")).toBeTruthy();
    await userEvent.click(screen.getByText("Понятно"));
    expect(screen.queryByText("секрет")).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    first.unmount();
    render(<AnnouncementModal />);
    expect(screen.getByText("Сервер обновится ночью")).toBeTruthy();
  });

  it("every_start:false показывается один раз, until и enabled выключают", async () => {
    live = {
      announcements: [
        { id: "once", text: "Один раз", every_start: false },
        { id: "old", text: "Прошло", until: "2020-01-01T00:00:00Z" },
        { id: "off", text: "Выключено", enabled: false },
      ],
    };
    const first = render(<AnnouncementModal />);
    await userEvent.click(screen.getByText("Понятно"));
    first.unmount();
    render(<AnnouncementModal />);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(readAnnouncements(live, "x")).toHaveLength(1);
  });

  it("кнопки и ссылка берутся из файла", async () => {
    live = { announcements: [{ id: "a", text: "Текст", button: "Ок, ясно", url: "https://notebuns.inflexus.world/faq", url_label: "FAQ" }] };
    render(<AnnouncementModal />);
    await userEvent.click(screen.getByText("FAQ"));
    expect(openExternal).toHaveBeenCalledWith("https://notebuns.inflexus.world/faq");
    expect(screen.getByText("Ок, ясно")).toBeTruthy();
  });
});

describe("live.json: свои страницы, окна, эффекты", () => {
  it("пункт меню со страницей открывает её", async () => {
    live = { layout: { sidebar: [{ id: "faq", label: "FAQ", icon: "book-open", page: "faq" }] } };
    const onPage = vi.fn();
    render(
      <SidebarNav section="news" onSection={() => {}} onSettings={() => {}} onNewsEditor={() => {}} settingsOpen={false} onPage={onPage} />,
    );
    await userEvent.click(screen.getByTitle("FAQ"));
    expect(onPage).toHaveBeenCalledWith("faq");
    render(
      <CustomPage
        page={{
          id: "faq",
          title: "Частые вопросы",
          blocks: [
            { type: "heading", text: "Как зайти", url: "" },
            { type: "text", text: "Нажмите «Запустить».", url: "" },
            { type: "link", text: "Discord", url: "https://discord.gg/x" },
          ],
        }}
      />,
    );
    expect(screen.getByText("Частые вопросы")).toBeTruthy();
    await userEvent.click(screen.getByText("Discord"));
    expect(openExternal).toHaveBeenCalledWith("https://discord.gg/x");
  });

  it("features.show выключает окна по одному", () => {
    expect(Object.values(readShow(null)).every(Boolean)).toBe(true);
    const off = readShow({ features: { show: { crash_dialog: false, kick_modal: false } } });
    expect(off.crashDialog).toBe(false);
    expect(off.kickModal).toBe(false);
    expect(off.banModal).toBe(true);
  });

  it("features.animations и blur вешают классы на документ", async () => {
    const { LiveProvider } = await vi.importActual<typeof import("../context/LiveContext")>("../context/LiveContext");
    invoke.mockResolvedValue({ features: { animations: false, blur: false } });
    render(<LiveProvider>{null}</LiveProvider>);
    await act(async () => {});
    expect(document.documentElement.classList.contains("nb-calm")).toBe(true);
    expect(document.documentElement.classList.contains("nb-flat")).toBe(true);
  });
});

describe("live.json: стримеры", () => {
  it("имена, аватары, ссылки, порядок, скрытие и количество задаются списком", () => {
    const hosts = readHosts({
      features: {
        hosts: [
          { login: "cinaminnie", name: "Синаминни", avatar: "https://download.inflexus.world/assets/cin.png" },
          { login: "meowlody_note", name: "Мелоди", visible: false },
          { login: "newstreamer", name: "Новый", url: "https://twitch.tv/newstreamer" },
          { login: "bad login!" },
        ],
      },
    });
    expect(hosts.map((h) => h.name)).toEqual(["Синаминни", "Новый"]);
    expect(hosts[0].avatar).toBe("https://download.inflexus.world/assets/cin.png");
    expect(hosts[1].avatar).toBe("/images/notebuns_icon_64.png");
    const many = readHosts({ features: { hosts: Array.from({ length: 20 }, (_, i) => ({ login: `streamer${i}` })) } });
    expect(many).toHaveLength(12);
    expect(readHosts({ features: { hosts: [] } })).toEqual([]);
  });
});

describe("live.json: скрытие элементов меню", () => {
  it("логотип, название, сворачивание, глазик новостей и отдельный стример прячутся", () => {
    live = {
      layout: { header: { logo: false, title: false, collapse: false }, news_toggle: false, version: "hidden" },
      features: {
        hosts: [
          { login: "meowlody_note", name: "meowlody_note" },
          { login: "cinaminnie", name: "cinaminnie", visible: false },
        ],
      },
    };
    const { container } = render(
      <SidebarNav
        section="news"
        onSection={() => {}}
        onSettings={() => {}}
        onNewsEditor={() => {}}
        settingsOpen={false}
        hosts={[{ login: "meowlody_note", name: "meowlody_note", avatar: "/a.png", url: "https://twitch.tv/meowlody_note" }]}
      />,
    );
    expect(container.querySelector('img[alt="NoteBuns"]')).toBeNull();
    expect(screen.queryByText("NoteBuns")).toBeNull();
    expect(screen.queryByTitle("Свернуть меню")).toBeNull();
    expect(screen.queryByTitle("Скрыть новости")).toBeNull();
    expect(screen.getByTitle("Новости")).toBeTruthy();
  });

  it("правила ника из live.json доходят до проверки", () => {
    expect(validateUsername("ab")).not.toBe("");
    expect(validateUsername("ab", { min: 2, max: 4, chars: "a-z" })).toBe("");
    expect(validateUsername("abcde", { min: 2, max: 4, chars: "a-z" })).not.toBe("");
    expect(validateUsername("Ab", { min: 2, max: 4, chars: "a-z" })).not.toBe("");
  });
});
