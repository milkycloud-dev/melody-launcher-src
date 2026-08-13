// =============================================================================
// Состояние запуска: блокировка / Launch state: the ban
// =============================================================================
//
// Проверяется то, ради чего блокировку и переносили из окна в состояние: бан,
// пришедший во время игры, показывает окно сам; запуск при бане не уходит на
// сервер; снятая блокировка возвращает кнопку к жизни без перезапуска.
// =============================================================================

import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

type Handler = (e: { payload: unknown }) => void;
const handlers = new Map<string, Handler>();

vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, cb: Handler) => {
    handlers.set(name, cb);
    return Promise.resolve(() => handlers.delete(name));
  },
}));

vi.mock("@tauri-apps/plugin-process", () => ({ exit: vi.fn() }));

import { LaunchProvider, useLaunch } from "./LaunchContext";

const BAN = {
  status: "hwid_banned",
  reason: "чит",
  actor: "MilkyDev",
  permanent: 1,
};

function Probe() {
  const { ban, banNoticeOpen, play, status } = useLaunch();
  return (
    <div>
      <span data-testid="ban">{ban ? "заблокирован" : "чисто"}</span>
      <span data-testid="notice">{banNoticeOpen ? "окно" : "нет окна"}</span>
      <span data-testid="status">{status}</span>
      <button onClick={() => void play()}>запуск</button>
    </div>
  );
}

function launchCalls() {
  return invoke.mock.calls.filter((c) => c[0] === "start_game").length;
}

function mountWith(banAnswer: unknown) {
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "get_config") {
      return Promise.resolve({ username: "Skintik", memory_mb: 5120 });
    }
    if (cmd === "check_device_ban") return Promise.resolve(banAnswer);
    if (cmd === "start_game") return Promise.resolve(null);
    return Promise.resolve(null);
  });
  return render(
    <LaunchProvider>
      <Probe />
    </LaunchProvider>,
  );
}

beforeEach(() => {
  invoke.mockReset();
  handlers.clear();
  vi.useRealTimers();
});

describe("блокировка в состоянии запуска", () => {
  it("проверка при открытии находит бан", async () => {
    mountWith(BAN);
    await waitFor(
      () => expect(screen.getByTestId("ban").textContent).toBe("заблокирован"),
      { timeout: 3000 },
    );
    // Сама по себе найденная блокировка окно не открывает: человек увидит
    // красную кнопку и решит сам, читать ли подробности.
    expect(screen.getByTestId("notice").textContent).toBe("нет окна");
  });

  it("бан во время игры открывает окно сам", async () => {
    mountWith(null);
    await waitFor(() => expect(handlers.has("hwid-banned")).toBe(true));

    act(() => {
      handlers.get("hwid-banned")!({ payload: JSON.stringify(BAN) });
    });

    expect(screen.getByTestId("ban").textContent).toBe("заблокирован");
    expect(screen.getByTestId("notice").textContent).toBe("окно");
  });

  it("неразборчивый ответ сервера всё равно считается баном", async () => {
    mountWith(null);
    await waitFor(() => expect(handlers.has("hwid-banned")).toBe(true));

    act(() => {
      handlers.get("hwid-banned")!({ payload: "не json" });
    });

    expect(screen.getByTestId("ban").textContent).toBe("заблокирован");
  });

  it("запуск при бане не уходит на сервер", async () => {
    mountWith(BAN);
    await waitFor(
      () => expect(screen.getByTestId("ban").textContent).toBe("заблокирован"),
      { timeout: 3000 },
    );

    const user = userEvent.setup();
    await user.click(screen.getByText("запуск"));

    expect(invoke).not.toHaveBeenCalledWith("start_game");
    expect(screen.getByTestId("notice").textContent).toBe("окно");
  });

  it("молчание сервера баном не считается", async () => {
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "get_config") return Promise.resolve({ username: "Skintik" });
      if (cmd === "check_device_ban") return Promise.reject(new Error("нет связи"));
      return Promise.resolve(null);
    });

    render(
      <LaunchProvider>
        <Probe />
      </LaunchProvider>,
    );

    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_config"));
    expect(screen.getByTestId("ban").textContent).toBe("чисто");
  });

  it("во время игры второй запуск не уходит на сервер", async () => {
    mountWith(null);
    const user = userEvent.setup();
    await waitFor(() => expect(handlers.has("launch-status")).toBe(true));

    await user.click(screen.getByText("запуск"));
    await waitFor(() => expect(launchCalls()).toBe(1));

    act(() => {
      handlers.get("launch-status")!({ payload: { status: "Готово", progress: 100 } });
    });
    expect(screen.getByTestId("status").textContent).toBe("launched");

    await user.click(screen.getByText("запуск"));
    expect(launchCalls()).toBe(1);
  });

  it("два нажатия подряд запускают игру один раз", async () => {
    mountWith(null);
    const user = userEvent.setup();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_config"));

    await user.click(screen.getByText("запуск"));
    await user.click(screen.getByText("запуск"));

    expect(launchCalls()).toBe(1);
    expect(screen.getByTestId("status").textContent).toBe("loading");
  });

  it("конец игры возвращает кнопку к жизни", async () => {
    mountWith(null);
    const user = userEvent.setup();
    await waitFor(() => expect(handlers.has("game-closed")).toBe(true));

    await user.click(screen.getByText("запуск"));
    await waitFor(() => expect(launchCalls()).toBe(1));

    act(() => {
      handlers.get("game-closed")!({ payload: { crashed: false } });
    });
    expect(screen.getByTestId("status").textContent).toBe("idle");

    await user.click(screen.getByText("запуск"));
    await waitFor(() => expect(launchCalls()).toBe(2));
  });

  it("ник не опрашивает сервер на каждую букву", async () => {
    vi.useFakeTimers();
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "get_config") return Promise.resolve({ username: "" });
      return Promise.resolve(null);
    });

    render(
      <LaunchProvider>
        <Probe />
      </LaunchProvider>,
    );

    act(() => {
      vi.advanceTimersByTime(200);
    });
    expect(invoke).not.toHaveBeenCalledWith("check_device_ban", expect.anything());

    act(() => {
      vi.advanceTimersByTime(1000);
    });
    expect(invoke).toHaveBeenCalledWith("check_device_ban", { nick: "" });
    vi.useRealTimers();
  });
});
