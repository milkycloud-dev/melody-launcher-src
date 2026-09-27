// =============================================================================
// Нижняя панель: что происходит по нажатию «Запустить» / Dock: what pressing Play does
// =============================================================================
//
// Проверяется поведение, о котором жаловались игроки: бан гасит запуск, но не
// лаунчер; объявление о работах показывается раньше, чем недоступность; и
// подсказка под кнопкой действительно нажимается.
// =============================================================================

import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

const play = vi.fn();
const openBanNotice = vi.fn();
const setNick = vi.fn();

type LaunchStub = {
  userConfig: { username: string };
  nickError: string;
  isLoading: boolean;
  isLaunched: boolean;
  canPlay: boolean;
  progress: null;
  setNick: typeof setNick;
  play: typeof play;
  ban: Record<string, unknown> | null;
  openBanNotice: typeof openBanNotice;
};

let launch: LaunchStub;

vi.mock("../../context/LaunchContext", () => ({
  useLaunch: () => launch,
}));

vi.mock("../../context/UiTextContext", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../context/UiTextContext")>();
  return {
    ...actual,
    useUiText: () => ({
      t: (_key: string, fallback: string, vars?: Record<string, string | number>) => actual.fillText(fallback, vars),
      link: (_key: string, fallback: string) => fallback,
      mirrors: () => [] as string[],
    }),
  };
});

vi.mock("../../context/RemoteConfigContext", () => ({
  useRemoteConfig: () => ({ config: { link_discord: "https://discord.example" } }),
}));

const openAccessNotice = vi.fn();
let accessState: "checking" | "ok" | "fallback" | "blocked" = "ok";

vi.mock("../../context/UpdateAccessContext", () => ({
  useUpdateAccess: () => ({
    state: accessState,
    dataReady: accessState === "ok" || accessState === "fallback",
    openNotice: openAccessNotice,
  }),
}));

let dockLive: Record<string, unknown> | null = null;
vi.mock("../../context/LiveContext", () => ({ useLive: () => dockLive }));

import Dock from "./Dock";

type Status = {
  state: string;
  players: number;
  max: number;
  mode: string;
  note: string;
  guard: boolean;
};

const ONLINE: Status = { state: "online", players: 7, max: 100, mode: "on", note: "", guard: true };

function serverAnswers(status: Status | null) {
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "server_status") {
      return status ? Promise.resolve(status) : Promise.reject(new Error("нет связи"));
    }
    return Promise.resolve(null);
  });
}

function playButton() {
  // «Проверка» пишет кнопка запуска, «Проверяем...» индикатор сервера.
  return screen.getAllByRole("button").find((b) => /Запустить|Запуск закрыт|Бан|В игре|Загрузка|Проверка|никнейм/.test(b.textContent || ""))!;
}

/// Индикатор ищется по его собственной надписи и только после того, как ответ
/// сервера доехал. Поиск по цифрам счётчика находил его не всегда, и нажатие
/// молча уходило в пустоту, а тест при этом проходил.
async function statusPill() {
  const label = await screen.findByText(/Тех\. работы|В сети|Недоступен/);
  return label.closest("button")!;
}

beforeEach(() => {
  dockLive = null;
  invoke.mockReset();
  play.mockReset();
  openBanNotice.mockReset();
  openAccessNotice.mockReset();
  accessState = "ok";
  launch = {
    userConfig: { username: "Skintik" },
    nickError: "",
    isLoading: false,
    isLaunched: false,
    canPlay: true,
    progress: null,
    setNick,
    play,
    ban: null,
    openBanNotice,
  };
});

describe("бан гасит запуск, а не лаунчер", () => {
  it("кнопка краснеет и называет срок", async () => {
    const until = new Date("2026-12-31T18:30:00Z").getTime();
    launch.ban = { status: "hwid_banned", reason: "чит", date_end: String(until), permanent: 0 };
    launch.canPlay = false;
    serverAnswers(ONLINE);

    render(<Dock />);

    await waitFor(() => {
      expect(playButton().textContent).toContain("Бан");
    });
    expect(playButton().textContent).toContain("истекает");
    expect(playButton().textContent).toContain("31.12.2026");
    expect(playButton().getAttribute("style")).toMatch(/rgba\(239,\s*68,\s*68/);
    expect(playButton().hasAttribute("disabled")).toBe(false);
  });

  it("бессрочный бан говорит «никогда»", async () => {
    launch.ban = { status: "hwid_banned", permanent: 1 };
    launch.canPlay = false;
    serverAnswers(ONLINE);

    render(<Dock />);

    await waitFor(() => expect(playButton().textContent).toContain("никогда"));
  });

  it("нажатие открывает подробности и не запускает игру", async () => {
    launch.ban = { status: "hwid_banned", permanent: 1 };
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(playButton().textContent).toContain("Бан"));
    await user.click(playButton());

    expect(openBanNotice).toHaveBeenCalledTimes(1);
    expect(play).not.toHaveBeenCalled();
  });

  it("подсказка под кнопкой нажимается", async () => {
    launch.ban = { status: "hwid_banned", permanent: 1 };
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    const hint = await screen.findByText(/узнать причину и срок/);
    expect(hint.tagName).toBe("BUTTON");

    await user.click(hint);
    expect(openBanNotice).toHaveBeenCalled();
  });
});

describe("объявления сервера", () => {
  it("исправный сервер запускает игру", async () => {
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
  });

  it("техработы показывают жёлтое окно, а не «сервер не отвечает»", async () => {
    // Плагин во время работ не подтверждает приём игроков. Раньше из-за этого
    // вместо объявления показывалась недоступность.
    serverAnswers({ ...ONLINE, mode: "tech", guard: false, state: "offline" });
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    expect(
      await screen.findByRole("heading", { name: /технические работы/i }),
    ).toBeTruthy();
    expect(screen.queryByRole("heading", { name: /не отвечает/i })).toBeNull();
    expect(play).not.toHaveBeenCalled();
  });

  it("закрытый вход объясняется красным окном", async () => {
    serverAnswers({ ...ONLINE, mode: "off" });
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    expect(
      await screen.findByRole("heading", { name: /Вход закрыт администрацией/ }),
    ).toBeTruthy();
    expect(play).not.toHaveBeenCalled();
  });

  it("недоступный сервер объясняется отдельным окном", async () => {
    serverAnswers(null);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    expect(
      await screen.findByRole("heading", { name: /Игровой сервер не отвечает/ }),
    ).toBeTruthy();
    expect(play).not.toHaveBeenCalled();
  });

  it("клик по индикатору тоже объясняет техработы", async () => {
    serverAnswers({ ...ONLINE, mode: "tech" });
    const user = userEvent.setup();

    render(<Dock />);
    await user.click(await statusPill());

    expect(
      await screen.findByRole("heading", { name: /технические работы/i }),
    ).toBeTruthy();
  });

  it("закрытый вход не предлагает обойти себя", async () => {
    serverAnswers({ ...ONLINE, mode: "off" });
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    await screen.findByRole("heading", { name: /Вход закрыт администрацией/ });
    expect(screen.queryByText(/Всё равно запустить/)).toBeNull();
    expect(play).not.toHaveBeenCalled();
  });

  it("недоступный сервер не предлагает обойти себя", async () => {
    serverAnswers(null);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    await screen.findByRole("heading", { name: /Игровой сервер не отвечает/ });
    expect(screen.queryByText(/Всё равно запустить/)).toBeNull();
  });

  it("во время игры окно техработ ничего не запускает", async () => {
    // Так и ломалось: игра идёт, человек жмёт на жёлтый индикатор, в окне
    // соглашается, и второй запуск падал с жалобой на нехватку прав.
    launch.isLaunched = true;
    launch.canPlay = false;
    serverAnswers({ ...ONLINE, mode: "tech" });
    const user = userEvent.setup();

    render(<Dock />);
    await user.click(await statusPill());

    await screen.findByRole("heading", { name: /технические работы/i });
    expect(screen.queryByText(/Понимаю, запустить/)).toBeNull();
    expect(play).not.toHaveBeenCalled();

    await user.click(screen.getByText("Закрыть"));
    expect(play).not.toHaveBeenCalled();
  });

  it("во время загрузки окно техработ ничего не запускает", async () => {
    launch.isLoading = true;
    launch.canPlay = false;
    serverAnswers({ ...ONLINE, mode: "tech" });
    const user = userEvent.setup();

    render(<Dock />);
    await user.click(await statusPill());

    await screen.findByRole("heading", { name: /технические работы/i });
    expect(screen.queryByText(/Понимаю, запустить/)).toBeNull();
  });

  it("на техработах согласие запускает игру", async () => {
    serverAnswers({ ...ONLINE, mode: "tech" });
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await user.click(playButton());

    await screen.findByRole("heading", { name: /технические работы/i });
    await user.click(screen.getByText(/Понимаю, запустить/));

    expect(play).toHaveBeenCalledTimes(1);
  });

  it("состояние перечитывается в момент нажатия", async () => {
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(1));

    serverAnswers({ ...ONLINE, mode: "tech" });
    await user.click(playButton());

    expect(
      await screen.findByRole("heading", { name: /технические работы/i }),
    ).toBeTruthy();
  });
});

describe("состояния кнопки", () => {
  it("без ника кнопка мертва и подсказка не нажимается", async () => {
    launch.userConfig = { username: "" };
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    const button = playButton();
    expect(button.hasAttribute("disabled")).toBe(true);
    await user.click(button);
    expect(play).not.toHaveBeenCalled();

    const hint = screen.getByText(/Введите никнейм/);
    expect(hint.tagName).toBe("P");
  });

  it("во время игры кнопка зелёная и второй раз не запускает", async () => {
    launch.isLaunched = true;
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    const button = playButton();
    expect(button.textContent).toContain("В игре");
    expect(button.getAttribute("style")).toMatch(/rgba\(52,\s*211,\s*110/);

    await user.click(button);
    expect(play).not.toHaveBeenCalled();
  });

  it("во время загрузки клик не запускает второй раз", async () => {
    launch.isLoading = true;
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    await user.click(playButton());
    expect(play).not.toHaveBeenCalled();
  });

  it("снятый бан возвращает обычную кнопку", async () => {
    launch.ban = null;
    serverAnswers(ONLINE);

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    expect(playButton().textContent).toContain("Запустить");
    expect(playButton().textContent).not.toContain("Бан");
  });

  it("недоступный сервер гасит вид, но кнопку не убивает", async () => {
    serverAnswers(null);

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    expect(playButton().hasAttribute("disabled")).toBe(false);
  });
});

describe("данные лаунчера и кнопка запуска", () => {
  it("пока идёт проверка, кнопка мертва и говорит «Проверка»", async () => {
    accessState = "checking";
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    const button = playButton();
    expect(button.textContent).toContain("Проверка");
    expect(button.hasAttribute("disabled")).toBe(true);

    await user.click(button);
    expect(play).not.toHaveBeenCalled();
    expect(openAccessNotice).not.toHaveBeenCalled();
  });

  it("без данных запуск не проходит, а объясняется", async () => {
    accessState = "blocked";
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    await user.click(playButton());
    expect(play).not.toHaveBeenCalled();
    expect(openAccessNotice).toHaveBeenCalledTimes(1);
  });

  it("без данных подсказка нажимается и открывает объяснение", async () => {
    accessState = "blocked";
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    const hint = await screen.findByText(/Данные не получены/);
    expect(hint.tagName).toBe("BUTTON");

    await user.click(hint);
    expect(openAccessNotice).toHaveBeenCalled();
  });

  it("данные с запасного зеркала играть разрешают", async () => {
    accessState = "fallback";
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    await user.click(playButton());
    await waitFor(() => expect(play).toHaveBeenCalledTimes(1));
    expect(openAccessNotice).not.toHaveBeenCalled();
  });

  it("бан важнее проверки данных", async () => {
    accessState = "blocked";
    launch.ban = { status: "hwid_banned", permanent: 1 };
    launch.canPlay = false;
    serverAnswers(ONLINE);
    const user = userEvent.setup();

    render(<Dock />);
    await waitFor(() => expect(playButton().textContent).toContain("Бан"));

    await user.click(playButton());
    expect(openBanNotice).toHaveBeenCalledTimes(1);
    expect(openAccessNotice).not.toHaveBeenCalled();
    expect(play).not.toHaveBeenCalled();
  });

  it("во время игры проверка данных кнопку не переписывает", async () => {
    accessState = "blocked";
    launch.isLaunched = true;
    launch.canPlay = false;
    serverAnswers(ONLINE);

    render(<Dock />);
    await waitFor(() => expect(invoke).toHaveBeenCalled());

    expect(playButton().textContent).toContain("В игре");
  });

  it("timings.server_status_sec задаёт период опроса сервера", async () => {
    vi.useFakeTimers();
    dockLive = { timings: { server_status_sec: 60 } };
    serverAnswers(ONLINE);
    render(<Dock />);
    await act(async () => {});
    const asked = () => invoke.mock.calls.filter((c) => c[0] === "server_status").length;
    const first = asked();
    await act(async () => {
      vi.advanceTimersByTime(31_000);
    });
    expect(asked()).toBe(first);
    await act(async () => {
      vi.advanceTimersByTime(30_000);
    });
    expect(asked()).toBe(first + 1);
    vi.useRealTimers();
  });

  it("layout.dock прячет ник и статус, banner показывает объявление", async () => {
    dockLive = {
      layout: { dock: [{ id: "nickname", visible: false }, { id: "status", visible: false }] },
      banner: { text: "Хэллоуин на сервере!", color: "#ff8800" },
    };
    serverAnswers(ONLINE);
    render(<Dock />);
    await act(async () => {});
    expect(screen.queryByPlaceholderText("Никнейм")).toBeNull();
    expect(screen.queryByText(/В сети/)).toBeNull();
    expect(screen.getByText("Хэллоуин на сервере!")).toBeTruthy();
  });

  it("colors.play_button красит кнопку, пульс выключается, статус меняет цвет", async () => {
    dockLive = {
      colors: {
        play_button: { pulse: false, accent: "#ff8800", idle: { border: "#ff0000", text: "#00ff00" } },
        status: { online: "#123456" },
      },
    };
    serverAnswers(ONLINE);
    const withPulse = dockLive;
    dockLive = { colors: { play_button: { accent: "#ff8800" } } };
    const pulsing = render(<Dock />);
    await statusPill();
    await waitFor(() => expect(playButton().getAttribute("data-pulse")).toBe("on"));
    pulsing.unmount();
    dockLive = withPulse;
    const { container } = render(<Dock />);
    await statusPill();
    await waitFor(() => expect(playButton().hasAttribute("disabled")).toBe(false));
    expect(playButton().getAttribute("data-pulse")).toBe("off");
    const button = playButton();
    expect(button.style.border).toContain("rgb(255, 0, 0)");
    const wrapper = button.closest("div[style*='--nb-play-accent']") as HTMLElement | null;
    expect(wrapper?.style.getPropertyValue("--nb-play-accent")).toBe("255, 136, 0");
    expect(container.innerHTML).toContain("rgb(18, 52, 86)");
  });

  it("launch.blocked закрывает запуск всем, кроме ников из allow_nicks", async () => {
    dockLive = { launch: { blocked: true, allow_nicks: ["Admin"] } };
    serverAnswers(ONLINE);
    const first = render(<Dock />);
    await waitFor(() => expect(playButton().textContent).toContain("Запуск закрыт"));
    await userEvent.click(playButton());
    expect(play).not.toHaveBeenCalled();
    first.unmount();
    launch.userConfig = { username: "Admin" };
    render(<Dock />);
    await waitFor(() => expect(playButton().textContent).toContain("Запустить"));
  });

  it("launch.emergency_start запускает без сервера и без данных", async () => {
    dockLive = { launch: { emergency_start: true } };
    accessState = "blocked";
    serverAnswers(null);
    render(<Dock />);
    await waitFor(() => expect(screen.getByText(/Аварийный режим/)).toBeTruthy());
    await userEvent.click(playButton());
    expect(play).toHaveBeenCalledTimes(1);
    expect(openAccessNotice).not.toHaveBeenCalled();
  });

  it("layout.dock_hint прячет подсказку под кнопкой", async () => {
    dockLive = { layout: { dock_hint: false } };
    launch.userConfig = { username: "" };
    serverAnswers(ONLINE);
    render(<Dock />);
    await act(async () => {});
    expect(screen.queryByText("Введите никнейм")).toBeNull();
  });
});
