import { describe, expect, it } from "vitest";
import {
  readBackdrops,
  readBanner,
  readCommunity,
  readDecor,
  readDock,
  readHiddenSettings,
  readHosts,
  readShopMode,
  readSidebar,
  readSidebarSections,
  readTheme,
  readTop,
  readTopChip,
  readVersionPlace,
  readTimings,
  spriteUrl,
} from "./schema";

describe("украшения", () => {
  it("без live.json украшений нет нигде", () => {
    for (const key of ["splash", "play_button", "click_burst"] as const) {
      const spec = readDecor(null, key);
      expect(spec.enabled).toBe(false);
      expect(spec.sprite).toBe("pumpkin");
    }
  });

  it("выключатель и замена картинки работают без релиза", () => {
    const live = {
      decor: {
        splash: { enabled: false },
        play_button: { enabled: true, sprite: "https://download.inflexus.world/assets/decor/snow.png", count: 6 },
      },
    };
    expect(readDecor(live, "splash").enabled).toBe(false);
    const button = readDecor(live, "play_button");
    expect(button.enabled).toBe(true);
    expect(button.count).toBe(6);
    expect(spriteUrl(button.sprite)).toBe("https://download.inflexus.world/assets/decor/snow.png");
  });

  it("чужие схемы картинок и огромные количества не проходят", () => {
    const live = {
      decor: {
        click_burst: { sprite: "javascript:alert(1)", count: 100000 },
        play_button: { sprite: "http://example.com/x.png", count: -5 },
      },
    };
    const burst = readDecor(live, "click_burst");
    expect(burst.sprite).toBe("pumpkin");
    expect(burst.count).toBe(150);
    expect(readDecor(live, "play_button").sprite).toBe("pumpkin");
    expect(readDecor(live, "play_button").count).toBe(0);
  });

  it("строка вместо объекта не ломает разбор", () => {
    expect(readDecor({ decor: "pumpkin" }, "splash").enabled).toBe(false);
    expect(readDecor({ decor: { splash: [1, 2] } }, "splash").enabled).toBe(false);
  });
});

describe("тема", () => {
  it("принимает цвета и числа", () => {
    const theme = readTheme({
      theme: { "--sky-400": "#ff8800", "--glass-tint": "rgba(16,18,26,.4)", "--radius-pill": "12px" },
    });
    expect(theme).toEqual({
      "--sky-400": "#ff8800",
      "--glass-tint": "rgba(16,18,26,.4)",
      "--radius-pill": "12px",
    });
  });

  it("отбрасывает загрузку ресурсов и выход из значения", () => {
    const theme = readTheme({
      theme: {
        "--a": "url(https://evil.example/x.png)",
        "--b": "red; background: url(x)",
        "--c": "var(--sky-400)",
        "--d": "image-set('x' 1x)",
        "color": "red",
        "--e": 5,
      },
    });
    expect(theme).toEqual({});
  });
});

describe("меню", () => {
  it("порядок и скрытие встроенных пунктов", () => {
    const items = readSidebar({
      layout: { sidebar: [{ id: "shop" }, { id: "news", visible: false }] },
    });
    expect(items.map((i) => i.id)).toEqual(["shop", "news", "rules", "settings", "changelog"]);
    expect(items.find((i) => i.id === "news")!.visible).toBe(false);
  });

  it("настройки встают после правил, двигаются, но не прячутся", () => {
    const old = readSidebar({
      layout: { sidebar: [{ id: "news" }, { id: "shop" }, { id: "rules" }, { id: "changelog" }] },
    });
    expect(old.map((i) => i.id)).toEqual(["news", "shop", "rules", "settings", "changelog"]);
    expect(readSidebar(null).map((i) => i.id)).toEqual(["news", "shop", "rules", "settings", "changelog"]);
    const moved = readSidebar({ layout: { sidebar: [{ id: "settings" }, { id: "news" }] } });
    expect(moved[0].id).toBe("settings");
    const hidden = readSidebar({ layout: { sidebar: [{ id: "settings", visible: false }] } });
    expect(hidden.find((i) => i.id === "settings")!.visible).toBe(true);
  });

  it("своя кнопка только со ссылкой https", () => {
    const items = readSidebar({
      layout: {
        sidebar: [
          { id: "map", label: "Карта", icon: "map", url: "https://map.inflexus.world" },
          { id: "bad", url: "javascript:alert(1)" },
          { id: "nourl" },
        ],
      },
    });
    const ids = items.map((i) => i.id);
    expect(ids).toContain("map");
    expect(ids).not.toContain("bad");
    expect(ids).not.toContain("nourl");
    expect(items[0]).toMatchObject({ id: "map", label: "Карта", url: "https://map.inflexus.world" });
  });

  it("соцсети и разделы", () => {
    const live = {
      layout: {
        community: ["telegram", { id: "discord", visible: false }],
        sidebar_sections: { vtubers: false },
      },
    };
    expect(readCommunity(live).map((c) => c.id)).toEqual(["telegram", "discord", "site"]);
    expect(readCommunity(live)[1].visible).toBe(false);
    expect(readSidebarSections(live)).toEqual({ vtubers: false, top: true, community: true });
  });
});

describe("нижняя панель и настройки", () => {
  it("порядок и скрытие элементов панели", () => {
    const dock = readDock({ layout: { dock: ["status", { id: "nickname", visible: false }, "top"] } });
    expect(dock.map((d) => d.id)).toEqual(["status", "nickname"]);
    expect(dock[1].visible).toBe(false);
  });

  it("скрываются только известные кнопки настроек", () => {
    const hidden = readHiddenSettings({ layout: { settings_hidden: ["reset", "nonsense", 5] } });
    expect([...hidden]).toEqual(["reset"]);
  });
});

describe("ведущие, фон, магазин, топ, баннер", () => {
  it("ведущие из live.json", () => {
    const hosts = readHosts({
      features: {
        hosts: [
          { login: "NewHost", avatar: "https://download.inflexus.world/a.png" },
          { login: "bad login!" },
        ],
      },
    });
    expect(hosts).toEqual([
      {
        login: "newhost",
        name: "NewHost",
        avatar: "https://download.inflexus.world/a.png",
        url: "https://twitch.tv/newhost",
      },
    ]);
    expect(readHosts(null).length).toBe(2);
  });

  it("фон: только https, интервал в пределах", () => {
    const bg = readBackdrops({
      backdrops: [{ image: "https://download.inflexus.world/a.jpg" }, { image: "http://x/b.jpg" }],
      settings: { backdrop_interval: 2, backdrop_shuffle: true },
    });
    expect(bg.list.map((b) => b.image)).toEqual(["https://download.inflexus.world/a.jpg"]);
    expect(bg.interval).toBe(5);
    expect(bg.shuffle).toBe(true);
  });

  it("магазин по умолчанию во внешнем браузере", () => {
    expect(readShopMode(null)).toBe("external");
    expect(readShopMode({ features: { shop_mode: "embed" } })).toBe("embed");
    expect(readShopMode({ features: { shop_mode: "iframe" } })).toBe("external");
  });

  it("топ: раз в 5 минут по умолчанию", () => {
    expect(readTop(null)).toEqual({ enabled: true, mirrors: [], refresh: 300, exclude: [] });
    expect(readTop({ features: { top: false } }).enabled).toBe(false);
    expect(readTop({ features: { top_exclude: ["MilkyDev", "bad nick", 5] } }).exclude).toEqual(["MilkyDev"]);
  });

  it("чип топа: по умолчанию как у стримеров, с головой и короной, без блика", () => {
    expect(readTopChip(null)).toEqual({
      streamerStyle: true,
      head: true,
      crown: true,
      border: "",
      background: "",
      text: "",
      shine: false,
      shineColor: "",
      glow: false,
      glowColor: "",
    });
    const gold = readTopChip({ features: { top_chip: { streamer_style: false } } });
    expect(gold.shine).toBe(true);
    expect(gold.glow).toBe(true);
  });

  it("чип топа: каждый переключатель и цвет задаётся отдельно", () => {
    const chip = readTopChip({
      features: {
        top_chip: {
          streamer_style: false,
          head: false,
          crown: false,
          border: "none",
          background: "rgba(10, 20, 30, .5)",
          text: "#fde68a",
          shine: false,
          shine_color: "#ffffff",
          glow: true,
          glow_color: "#f59e0b",
        },
      },
    });
    expect(chip).toEqual({
      streamerStyle: false,
      head: false,
      crown: false,
      border: "none",
      background: "rgba(10, 20, 30, .5)",
      text: "#fde68a",
      shine: false,
      shineColor: "#ffffff",
      glow: true,
      glowColor: "#f59e0b",
    });
  });

  it("чип топа: мусор вместо цвета не проходит", () => {
    const chip = readTopChip({
      features: {
        top_chip: {
          border: "url(javascript:alert(1))",
          background: "red; position: fixed",
          text: "var(--x)",
          head: "yes",
          glow_color: "none",
        },
      },
    });
    expect(chip.border).toBe("");
    expect(chip.background).toBe("");
    expect(chip.text).toBe("");
    expect(chip.head).toBe(true);
    expect(chip.glowColor).toBe("");
  });

  it("версия: под названием по умолчанию, в «Что нового» или скрыта", () => {
    expect(readVersionPlace(null)).toBe("header");
    expect(readVersionPlace({ layout: { version: "changelog" } })).toBe("changelog");
    expect(readVersionPlace({ layout: { version: "hidden" } })).toBe("hidden");
    expect(readVersionPlace({ layout: { version: "footer" } })).toBe("header");
  });

  it("интервалы: по умолчанию как раньше, крайние значения зажаты", () => {
    expect(readTimings(null)).toEqual({
      liveRefreshMin: 10,
      streamCheckSec: 120,
      serverStatusSec: 30,
      newsRefreshSec: 60,
      newsSlideSec: 7,
      banRecheckSec: 60,
      updatedToastSec: 8,
    });
    const t = readTimings({ timings: { server_status_sec: 1, news_slide_sec: 15, live_refresh_min: 100000 } });
    expect(t.serverStatusSec).toBe(10);
    expect(t.newsSlideSec).toBe(15);
    expect(t.liveRefreshMin).toBe(240);
  });

  it("баннер гаснет по сроку", () => {
    const live = { banner: { text: "Хэллоуин!", until: "2026-11-01T00:00:00Z", color: "#ff8800" } };
    expect(readBanner(live, Date.parse("2026-10-20T00:00:00Z"))).toEqual({
      text: "Хэллоуин!",
      color: "#ff8800",
      url: "",
    });
    expect(readBanner(live, Date.parse("2026-11-02T00:00:00Z"))).toBeNull();
    expect(readBanner({ banner: { text: "x", color: "red;" } })!.color).toBe("#38bdf8");
  });
});
