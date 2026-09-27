import { describe, expect, it } from "vitest";
import { humanTime, parseTop } from "./TopPlayers";

const sample = {
  yesterday: {
    day: "2026-09-25",
    time: { name: "MilkyDev", seconds: 9000 },
    time_top: [
      { name: "MilkyDev", seconds: 9000 },
      { name: "ngame22800", seconds: 1699 },
      { name: "Sylvan", seconds: 240 },
      { name: "Sora_Vest", seconds: 100 },
    ],
  },
  time: {
    all: [
      { name: "Sylvan", seconds: 249380 },
      { name: "milkydev", seconds: 200000 },
      { name: "Sora_Vest", seconds: 142310 },
      { name: "arlekino", seconds: 88091 },
      { name: "bb_pozerr", seconds: 87468 },
      { name: "AEROChannelEkat", seconds: 82403 },
      { name: "Skintik_", seconds: 1 },
    ],
  },
  kills: {
    all: [
      { name: "Sora_Vest", kills: 50 },
      { name: "MilkyDev", kills: 40 },
      { name: "Sylvan", kills: 30 },
      { name: "bb_pozerr", kills: 20 },
    ],
  },
};

describe("топ игроков", () => {
  it("исключённый ник не виден ни в одном списке, место занимает следующий", () => {
    const top = parseTop(sample, ["MilkyDev"])!;
    expect(top.yesterday.map((r) => r.name)).toEqual(["ngame22800", "Sylvan", "Sora_Vest"]);
    expect(top.allTime.map((r) => r.name)).toEqual([
      "Sylvan",
      "Sora_Vest",
      "arlekino",
      "bb_pozerr",
      "AEROChannelEkat",
    ]);
    expect(top.kills.map((r) => r.name)).toEqual(["Sora_Vest", "Sylvan", "bb_pozerr"]);
  });

  it("без исключений: топ-3 за сутки, топ-5 за всё время, топ-3 по монстрам", () => {
    const top = parseTop(sample)!;
    expect(top.yesterday.length).toBe(3);
    expect(top.allTime.length).toBe(5);
    expect(top.kills.length).toBe(3);
    expect(top.yesterdayDay).toBe("2026-09-25");
  });

  it("старый формат без time_top: берётся победитель", () => {
    const top = parseTop({ yesterday: { day: "2026-09-25", time: { name: "Sylvan", seconds: 60 } } })!;
    expect(top.yesterday.map((r) => r.name)).toEqual(["Sylvan"]);
  });

  it("мусорные строки отбрасываются", () => {
    const top = parseTop({
      yesterday: { time_top: [{ name: "<img src=x>", seconds: 5 }, { name: "Ok_Nick", seconds: "5" }] },
    })!;
    expect(top.yesterday).toEqual([]);
    expect(parseTop(null)).toBeNull();
  });

  it("время читается по-человечески", () => {
    expect(humanTime(90)).toBe("1 мин");
    expect(humanTime(3 * 3600 + 5 * 60)).toBe("3 ч 5 мин");
    expect(humanTime(2 * 86400 + 3600)).toBe("2 д 1 ч");
  });
});
