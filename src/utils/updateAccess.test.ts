// =============================================================================
// Доступность обновлений и отметка о версии / Update access and the version mark
// =============================================================================
//
// Проверяется обещание, которое иначе ничем не подтвердить: окно об обновлении
// показывается ровно один раз после смены версии — не при каждом запуске, не на
// чистой установке и не при откате.
// =============================================================================

import { describe, expect, it } from "vitest";
import {
  isNewerVersion,
  markVersionSeen,
  shouldWarnAboutUpdates,
  updatedVersion,
  VERSION_SEEN_KEY,
  type UpdateAccess,
} from "./updateAccess";

const ACCESS: UpdateAccess = {
  github: true,
  known: true,
  latest: "6.0.3",
  current: "6.0.3",
  newer: false,
  detail: "",
};

describe("сравнение версий", () => {
  it("новее только вверх", () => {
    expect(isNewerVersion("6.0.4", "6.0.3")).toBe(true);
    expect(isNewerVersion("6.1.0", "6.0.9")).toBe(true);
    expect(isNewerVersion("7.0.0", "6.9.9")).toBe(true);
    expect(isNewerVersion("6.0.3", "6.0.3")).toBe(false);
    expect(isNewerVersion("6.0.2", "6.0.3")).toBe(false);
  });

  it("разная длина номера не путает сравнение", () => {
    expect(isNewerVersion("6.1", "6.0.9")).toBe(true);
    expect(isNewerVersion("6.0", "6.0.0")).toBe(false);
    expect(isNewerVersion("6.0.0.1", "6.0.0")).toBe(true);
  });

  it("хвосты и префиксы не мешают", () => {
    expect(isNewerVersion("v6.0.4", "6.0.3")).toBe(true);
    expect(isNewerVersion("6.0.4-beta", "6.0.3")).toBe(true);
    expect(isNewerVersion("", "6.0.3")).toBe(false);
    expect(isNewerVersion("6.0.3", "")).toBe(false);
    expect(isNewerVersion("мусор", "6.0.3")).toBe(false);
  });
});

describe("окно о недоступных обновлениях", () => {
  it("молчит, пока проверка не ответила", () => {
    expect(shouldWarnAboutUpdates(null)).toBe(false);
  });

  it("молчит, когда GitHub отвечает", () => {
    expect(shouldWarnAboutUpdates(ACCESS)).toBe(false);
  });

  it("предупреждает, когда GitHub недоступен", () => {
    expect(shouldWarnAboutUpdates({ ...ACCESS, github: false })).toBe(true);
  });

  it("предупреждает, даже если версию узнали с нашего зеркала", () => {
    // Знать о новой версии и суметь её скачать — разные вещи: файл лежит
    // только в релизе на GitHub.
    expect(
      shouldWarnAboutUpdates({
        ...ACCESS,
        github: false,
        known: true,
        latest: "6.1.0",
        newer: true,
      }),
    ).toBe(true);
  });

  it("не предупреждает при живом GitHub и неизвестной версии", () => {
    // Выпуск могли ещё не опубликовать — это не повод пугать игрока.
    expect(
      shouldWarnAboutUpdates({ ...ACCESS, known: false, latest: "" }),
    ).toBe(false);
  });
});

describe("сообщение об обновлении", () => {
  it("после смены версии говорит о новой", () => {
    expect(updatedVersion("6.0.2", "6.0.3")).toBe("6.0.3");
  });

  it("при обычном запуске молчит", () => {
    expect(updatedVersion("6.0.3", "6.0.3")).toBe("");
  });

  it("на чистой установке молчит", () => {
    expect(updatedVersion(null, "6.0.3")).toBe("");
    expect(updatedVersion("", "6.0.3")).toBe("");
    expect(updatedVersion("   ", "6.0.3")).toBe("");
  });

  it("откат назад обновлением не называет", () => {
    expect(updatedVersion("6.0.4", "6.0.3")).toBe("");
  });

  it("второй запуск той же сборки уже молчит", () => {
    // Так это и работает в лаунчере: отметка перезаписывается сразу после
    // чтения, поэтому следующий запуск сравнивает версию саму с собой.
    const first = updatedVersion("6.0.2", "6.0.3");
    const remembered = first || "6.0.2";
    expect(first).toBe("6.0.3");
    expect(updatedVersion(remembered, "6.0.3")).toBe("");
  });

  it("перескок через несколько версий тоже считается обновлением", () => {
    expect(updatedVersion("5.1.2", "6.0.3")).toBe("6.0.3");
  });

  it("испорченная отметка не ломает проверку", () => {
    // Нечитаемая отметка считается очень старой версией: показать сообщение
    // лишний раз безобиднее, чем промолчать о настоящем обновлении.
    expect(updatedVersion("сломано", "6.0.3")).toBe("6.0.3");
    // Неизвестная своя версия — говорить нечего.
    expect(updatedVersion("6.0.3", "сломано")).toBe("");
  });
});

describe("отметка о версии", () => {
  function fakeStorage(initial: Record<string, string> = {}) {
    const box = { ...initial };
    return {
      box,
      getItem: (k: string) => (k in box ? box[k] : null),
      setItem: (k: string, v: string) => {
        box[k] = v;
      },
    };
  }

  it("чистая установка молчит, но отметку ставит", () => {
    const s = fakeStorage();
    expect(markVersionSeen(s, "6.0.3", false)).toBe("");
    expect(s.box[VERSION_SEEN_KEY]).toBe("6.0.3");
    // И следующий запуск тоже молчит — отметка уже своя.
    expect(markVersionSeen(s, "6.0.3", true)).toBe("");
  });

  it("обновление со сборки без отметки считается обновлением", () => {
    // Прежние версии отметок не ставили. Если человек лаунчером уже
    // пользовался, отсутствие отметки означает ровно это — и именно этот
    // перезапуск люди принимают за сбой.
    const s = fakeStorage();
    expect(markVersionSeen(s, "6.0.3", true)).toBe("6.0.3");
    expect(markVersionSeen(s, "6.0.3", true)).toBe("");
  });

  it("пустая отметка ведёт себя как отсутствующая", () => {
    const empty = fakeStorage({ [VERSION_SEEN_KEY]: "   " });
    expect(markVersionSeen(empty, "6.0.3", false)).toBe("");

    const known = fakeStorage({ [VERSION_SEEN_KEY]: "   " });
    expect(markVersionSeen(known, "6.0.3", true)).toBe("6.0.3");
  });

  it("после обновления говорит один раз и больше не повторяется", () => {
    const s = fakeStorage({ [VERSION_SEEN_KEY]: "6.0.2" });

    expect(markVersionSeen(s, "6.0.3", true)).toBe("6.0.3");
    // Каждый следующий запуск той же сборки.
    expect(markVersionSeen(s, "6.0.3", true)).toBe("");
    expect(markVersionSeen(s, "6.0.3", true)).toBe("");
    expect(s.box[VERSION_SEEN_KEY]).toBe("6.0.3");
  });

  it("следующее обновление снова сообщает", () => {
    const s = fakeStorage({ [VERSION_SEEN_KEY]: "6.0.2" });
    expect(markVersionSeen(s, "6.0.3", true)).toBe("6.0.3");
    expect(markVersionSeen(s, "6.0.4", true)).toBe("6.0.4");
    expect(markVersionSeen(s, "6.0.4", true)).toBe("");
  });

  it("откат назад не празднуют, но отметку поправляют", () => {
    const s = fakeStorage({ [VERSION_SEEN_KEY]: "6.1.0" });
    expect(markVersionSeen(s, "6.0.3", true)).toBe("");
    expect(s.box[VERSION_SEEN_KEY]).toBe("6.0.3");
  });

  it("недоступное хранилище не роняет запуск и молчит", () => {
    const broken = {
      getItem: () => {
        throw new Error("хранилище выключено");
      },
      setItem: () => {
        throw new Error("хранилище выключено");
      },
    };
    expect(markVersionSeen(broken, "6.0.3", true)).toBe("");
  });

  it("запись срывается после чтения — сообщения не будет", () => {
    // Иначе отметка осталась бы старой, и сообщение вылезало бы каждый запуск.
    const halfBroken = {
      getItem: () => "6.0.2",
      setItem: () => {
        throw new Error("нет места");
      },
    };
    expect(markVersionSeen(halfBroken, "6.0.3", true)).toBe("");
  });
});
