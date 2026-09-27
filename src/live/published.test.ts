import { describe, expect, it } from "vitest";
import published from "./fixtures/live_rev6.json";
import {
  readAnnouncements,
  readBackdrops,
  readDecor,
  readEffects,
  readHosts,
  readLaunch,
  readLayoutFlags,
  readMemoryUi,
  readPages,
  readPlayButton,
  readShow,
  readSidebar,
  readTimings,
  readTop,
  readTopChip,
  readVersionPlace,
  type Live,
} from "./schema";

const live = published as unknown as Live;

describe("опубликованная редакция 6 не меняет поведение", () => {
  it("каждый раздел совпадает с встроенными значениями", () => {
    for (const key of ["splash", "play_button", "click_burst"] as const) expect(readDecor(live, key)).toEqual(readDecor(null, key));
    expect(readTimings(live)).toEqual(readTimings(null));
    expect(readShow(live)).toEqual(readShow(null));
    expect(readEffects(live)).toEqual(readEffects(null));
    expect(readLayoutFlags(live)).toEqual(readLayoutFlags(null));
    expect(readMemoryUi(live)).toEqual(readMemoryUi(null));
    expect(readTopChip(live)).toEqual(readTopChip(null));
    expect(readPlayButton(live)).toEqual(readPlayButton(null));
    expect(readVersionPlace(live)).toBe("header");
    const launch = readLaunch(live);
    expect(launch.blocked).toBe(false);
    expect(launch.emergencyStart).toBe(false);
    expect(launch.nick).toEqual(readLaunch(null).nick);
    expect(readAnnouncements(live, "Sylvan")).toEqual([]);
    expect(readPages(live)).toEqual({});
  });

  it("меню, стримеры, топ и фон как задумано", () => {
    expect(readSidebar(live).map((i) => i.id)).toEqual(["news", "shop", "rules", "settings", "changelog"]);
    expect(readHosts(live).map((h) => h.login)).toEqual(["meowlody_note", "cinaminnie"]);
    expect(readTop(live).exclude).toEqual(["MilkyDev"]);
    expect(readBackdrops(live).list).toHaveLength(1);
    expect((live.ui as Record<string, string>)["top.kills"]).toBe("Больше всех убито монстров");
  });
});
