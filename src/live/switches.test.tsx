import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Live } from "./schema";

let live: Live | null = null;
const invoke = vi.fn();
const openExternal = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("../context/LiveContext", () => ({ useLive: () => live }));
vi.mock("../context/RemoteConfigContext", () => ({ useRemoteConfig: () => ({ config: {} }) }));
vi.mock("../utils/safeOpen", () => ({ openExternalSafely: (url: string) => openExternal(url) }));

import SidebarNav from "../components/sidebar/SidebarNav";
import VtuberBackdrop from "../components/backdrop/VtuberBackdrop";
import PlayDecor from "../components/dock/PlayDecor";
import { UiTextProvider } from "../context/UiTextContext";
import splashSource from "../../public/splash.js?raw";

const TOP = {
  yesterday: {
    day: "2026-09-26",
    time_top: [
      { name: "MilkyDev", seconds: 9000 },
      { name: "Sylvan", seconds: 4000 },
      { name: "Sora_Vest", seconds: 100 },
    ],
  },
  time: { all: [{ name: "Sylvan", seconds: 90000 }] },
  kills: { all: [{ name: "Sylvan", kills: 50 }] },
};

const onSettings = vi.fn();
const onSection = vi.fn();

function sidebar() {
  return render(
    <UiTextProvider>
      <SidebarNav
        section="news"
        onSection={onSection}
        onSettings={onSettings}
        onNewsEditor={() => {}}
        settingsOpen={false}
        hosts={[{ login: "meowlody_note", name: "meowlody_note", avatar: "/a.png", url: "https://twitch.tv/meowlody_note" }]}
        appVersion="7.0.0"
      />
    </UiTextProvider>,
  );
}

const navTitles = () =>
  screen
    .getAllByRole("button")
    .map((b) => b.getAttribute("title") || "")
    .filter((t) => ["Новости", "Магазин", "Правила", "Настройки", "Что нового", "Карта"].includes(t));

beforeEach(() => {
  live = null;
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => (cmd === "fetch_top" ? Promise.resolve(TOP) : Promise.resolve(null)));
  onSettings.mockReset();
  onSection.mockReset();
  openExternal.mockReset();
  localStorage.clear();
});

describe("live.json: боковое меню", () => {
  it("без файла настройки стоят после правил и открываются кликом", async () => {
    sidebar();
    expect(navTitles()).toEqual(["Новости", "Магазин", "Правила", "Настройки", "Что нового"]);
    await userEvent.click(screen.getByTitle("Настройки"));
    expect(onSettings).toHaveBeenCalledTimes(1);
  });

  it("порядок, скрытие и свой пункт со ссылкой берутся из layout.sidebar", async () => {
    live = {
      layout: {
        sidebar: [
          { id: "settings" },
          { id: "shop", visible: false },
          { id: "map", label: "Карта", icon: "map", url: "https://map.inflexus.world" },
          { id: "news" },
        ],
      },
    };
    sidebar();
    expect(navTitles()).toEqual(["Настройки", "Карта", "Новости", "Правила", "Что нового"]);
    await userEvent.click(screen.getByTitle("Карта"));
    expect(openExternal).toHaveBeenCalledWith("https://map.inflexus.world");
  });

  it("layout.version: под названием, второй строкой в «Что нового» или скрыта", async () => {
    const { unmount } = sidebar();
    const header = screen.getByText("Версия 7.0.0");
    await userEvent.click(header);
    expect(onSection).toHaveBeenCalledWith("changelog");
    unmount();

    live = { layout: { version: "changelog" } };
    const second = sidebar();
    expect(screen.getByTitle("Что нового").textContent).toContain("Версия 7.0.0");
    second.unmount();

    live = { layout: { version: "hidden" } };
    sidebar();
    expect(screen.queryByText(/7\.0\.0/)).toBeNull();
  });

  it("разделы стримеров, топа и сообщества выключаются", async () => {
    const { unmount } = sidebar();
    expect(screen.getByText("Стримеры")).toBeTruthy();
    expect(await screen.findByText("Топ-игрок за вчера")).toBeTruthy();
    expect(screen.getByText("Сообщество")).toBeTruthy();
    unmount();

    live = { layout: { sidebar_sections: { vtubers: false, top: false, community: false } } };
    invoke.mockClear();
    sidebar();
    await act(async () => {});
    expect(screen.queryByText("Стримеры")).toBeNull();
    expect(screen.queryByText("Топ-игрок за вчера")).toBeNull();
    expect(screen.queryByText("Сообщество")).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("fetch_top", expect.anything());
  });

  it("надписи меню и топа заменяются через ui", async () => {
    live = { ui: { "nav.settings": "Опции", "sidebar.top": "Лучший вчера", "sidebar.version": "Сборка" } };
    sidebar();
    expect(screen.getByTitle("Опции")).toBeTruthy();
    expect(await screen.findByText("Лучший вчера")).toBeTruthy();
    expect(screen.getByText("Сборка 7.0.0")).toBeTruthy();
  });
});

describe("live.json: топ-игрок", () => {
  it("top_exclude убирает ник из топа только в лаунчере", async () => {
    const { unmount } = sidebar();
    expect(await screen.findByTitle("Топ-игрок за вчера: MilkyDev")).toBeTruthy();
    unmount();
    live = { features: { top_exclude: ["MilkyDev"] } };
    sidebar();
    expect(await screen.findByTitle("Топ-игрок за вчера: Sylvan")).toBeTruthy();
  });

  it("features.top: false выключает запросы и чип", async () => {
    live = { features: { top: false } };
    sidebar();
    await act(async () => {});
    expect(screen.queryByTitle(/Топ-игрок за вчера:/)).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("fetch_top", expect.anything());
  });

  it("top_chip.head и crown убирают голову и корону в меню", async () => {
    live = { features: { top_chip: { head: false, crown: false } } };
    sidebar();
    const chip = await screen.findByTitle("Топ-игрок за вчера: MilkyDev");
    expect(chip.querySelector('img[src*="minotar"]')).toBeNull();
    expect(chip.querySelector("svg")).toBeNull();
  });

  it("mirrors.top и top_refresh доходят до запроса", async () => {
    vi.useFakeTimers();
    live = { mirrors: { top: ["https://download.inflexus.world/stats/top.json"] }, features: { top_refresh: 120 } };
    sidebar();
    await act(async () => {});
    expect(invoke).toHaveBeenCalledWith("fetch_top", { mirrors: ["https://download.inflexus.world/stats/top.json"] });
    const first = invoke.mock.calls.filter((c) => c[0] === "fetch_top").length;
    await act(async () => {
      vi.advanceTimersByTime(119_000);
    });
    expect(invoke.mock.calls.filter((c) => c[0] === "fetch_top").length).toBe(first);
    await act(async () => {
      vi.advanceTimersByTime(2_000);
    });
    expect(invoke.mock.calls.filter((c) => c[0] === "fetch_top").length).toBe(first + 1);
    vi.useRealTimers();
  });
});

describe("live.json: фон и украшения", () => {
  it("без backdrops встроенных картинок нет, со списком рисуется картинка из файла", () => {
    const { container, unmount } = render(<VtuberBackdrop />);
    expect(container.innerHTML).not.toContain("/images/");
    expect(container.innerHTML).not.toContain("url(");
    unmount();
    live = { backdrops: [{ name: "h", image: "https://download.inflexus.world/assets/backdrops/h.jpeg" }] };
    const second = render(<VtuberBackdrop />);
    expect(second.container.innerHTML).toContain("https://download.inflexus.world/assets/backdrops/h.jpeg");
  });

  it("decor.play_button: по умолчанию пусто, включается и считает спрайты", () => {
    const { container, unmount } = render(<PlayDecor />);
    expect(container.querySelectorAll("img").length).toBe(0);
    unmount();
    live = { decor: { play_button: { enabled: true, count: 3 } } };
    const second = render(<PlayDecor />);
    const imgs = second.container.querySelectorAll("img");
    expect(imgs.length).toBe(3);
    expect(imgs[0].getAttribute("src")).toBe("/images/decor/pumpkin.png");
  });
});

describe("live.json: заставка splash.js", () => {
  async function runSplash(decor: unknown) {
    document.body.innerHTML = '<canvas id="splash-canvas"></canvas>';
    const canvas = document.getElementById("splash-canvas") as HTMLCanvasElement;
    canvas.getContext = (() => ({ clearRect() {}, save() {}, restore() {}, translate() {}, rotate() {}, drawImage() {} })) as never;
    const raf = vi.fn();
    vi.stubGlobal("requestAnimationFrame", raf);
    (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
      invoke: () => Promise.resolve(decor === undefined ? null : { decor: { splash: decor } }),
    };
    new Function(splashSource)();
    await new Promise((r) => setTimeout(r, 450));
    vi.unstubAllGlobals();
    return raf.mock.calls.length > 0;
  }

  it("без live.json и при enabled:false заставки нет, при enabled:true есть", async () => {
    expect(await runSplash(undefined)).toBe(false);
    expect(await runSplash({ enabled: false })).toBe(false);
    expect(await runSplash({ enabled: true, count: 5 })).toBe(true);
  });
});
