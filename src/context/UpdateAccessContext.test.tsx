// =============================================================================
// Проверка связи с сервером обновлений / The update-server link check
// =============================================================================
//
// Главное обещание: играть нельзя, пока лаунчер не получил свои данные.
// Проверяется, что состояние «проверяем» не превращается в разрешение само
// собой, что полный провал переспрашивается несколько раз, а не объявляется с
// первой попытки, и что данные с запасного зеркала играть разрешают, но окно
// всё равно показывают.
// =============================================================================

import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));

import {
  accessStateOf,
  UpdateAccessProvider,
  useUpdateAccess,
} from "./UpdateAccessContext";

const OK = { github: true, known: true, latest: "6.0.3", current: "6.0.3", newer: false, detail: "" };
const FALLBACK = { ...OK, github: false, detail: "api.github.com: нет ответа" };
const NOTHING = { github: false, known: false, latest: "", current: "6.0.3", newer: false, detail: "тишина" };

function Probe() {
  const { state, dataReady, noticeOpen, attempt, recheck } = useUpdateAccess();
  return (
    <div>
      <span data-testid="state">{state}</span>
      <span data-testid="ready">{dataReady ? "можно" : "нельзя"}</span>
      <span data-testid="notice">{noticeOpen ? "окно" : "нет окна"}</span>
      <span data-testid="attempt">{attempt}</span>
      <button onClick={recheck}>ещё раз</button>
    </div>
  );
}

function mount() {
  return render(
    <UpdateAccessProvider>
      <Probe />
    </UpdateAccessProvider>,
  );
}

beforeEach(() => {
  invoke.mockReset();
  vi.useRealTimers();
});

describe("состояние по ответу", () => {
  it("нет ответа — ещё проверяем", () => {
    expect(accessStateOf(null)).toBe("checking");
  });

  it("GitHub отвечает и данные есть — всё в порядке", () => {
    expect(accessStateOf(OK)).toBe("ok");
  });

  it("GitHub молчит, но данные есть — запасное зеркало", () => {
    expect(accessStateOf(FALLBACK)).toBe("fallback");
  });

  it("данных нет — запрет", () => {
    expect(accessStateOf(NOTHING)).toBe("blocked");
    // Даже при живом GitHub: отвечает — не значит «дал данные».
    expect(accessStateOf({ ...NOTHING, github: true })).toBe("blocked");
  });
});

describe("проверка при запуске", () => {
  it("до ответа играть нельзя", async () => {
    invoke.mockImplementation(() => new Promise(() => { }));
    mount();

    expect(screen.getByTestId("state").textContent).toBe("checking");
    expect(screen.getByTestId("ready").textContent).toBe("нельзя");
    expect(screen.getByTestId("notice").textContent).toBe("нет окна");
  });

  it("полный ответ разрешает игру и окна не показывает", async () => {
    invoke.mockResolvedValue(OK);
    mount();

    await waitFor(() => expect(screen.getByTestId("state").textContent).toBe("ok"));
    expect(screen.getByTestId("ready").textContent).toBe("можно");
    expect(screen.getByTestId("notice").textContent).toBe("нет окна");
    expect(invoke).toHaveBeenCalledTimes(1);
  });

  it("данные с запасного зеркала разрешают игру, но окно показывают", async () => {
    invoke.mockResolvedValue(FALLBACK);
    mount();

    await waitFor(() => expect(screen.getByTestId("state").textContent).toBe("fallback"));
    expect(screen.getByTestId("ready").textContent).toBe("можно");
    await waitFor(() => expect(screen.getByTestId("notice").textContent).toBe("окно"));
    // Ответ получен с первого раза — переспрашивать нечего.
    expect(invoke).toHaveBeenCalledTimes(1);
  });
});

describe("упорство перед отказом", () => {
  it("полный провал переспрашивается четыре раза", async () => {
    vi.useFakeTimers();
    invoke.mockResolvedValue(NOTHING);
    mount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("state").textContent).toBe("checking");

    await act(async () => {
      await vi.advanceTimersByTimeAsync(3_000);
    });
    expect(invoke).toHaveBeenCalledTimes(2);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(6_000);
    });
    expect(invoke).toHaveBeenCalledTimes(4);
    expect(screen.getByTestId("state").textContent).toBe("blocked");
    expect(screen.getByTestId("ready").textContent).toBe("нельзя");
    expect(screen.getByTestId("notice").textContent).toBe("окно");

    // Больше четырёх — уже назойливость, а не упорство.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(30_000);
    });
    expect(invoke).toHaveBeenCalledTimes(4);
  });

  it("связь, поднявшаяся со второй попытки, не считается отказом", async () => {
    vi.useFakeTimers();
    invoke.mockResolvedValueOnce(NOTHING).mockResolvedValue(OK);
    mount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    expect(screen.getByTestId("state").textContent).toBe("checking");

    await act(async () => {
      await vi.advanceTimersByTimeAsync(3_000);
    });
    expect(screen.getByTestId("state").textContent).toBe("ok");
    expect(screen.getByTestId("ready").textContent).toBe("можно");
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it("сорвавшийся вызов тоже считается провалом, а не разрешением", async () => {
    vi.useFakeTimers();
    invoke.mockRejectedValue(new Error("команда недоступна"));
    mount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(12_000);
    });
    expect(screen.getByTestId("state").textContent).toBe("blocked");
    expect(screen.getByTestId("ready").textContent).toBe("нельзя");
  });
});

describe("повторная проверка вручную", () => {
  it("возвращает игру, когда связь наладилась", async () => {
    vi.useFakeTimers();
    invoke.mockResolvedValue(NOTHING);
    mount();

    await act(async () => {
      await vi.advanceTimersByTimeAsync(12_000);
    });
    expect(screen.getByTestId("state").textContent).toBe("blocked");

    invoke.mockResolvedValue(OK);
    await act(async () => {
      screen.getByText("ещё раз").click();
      await vi.advanceTimersByTimeAsync(0);
    });

    expect(screen.getByTestId("state").textContent).toBe("ok");
    expect(screen.getByTestId("ready").textContent).toBe("можно");
    expect(screen.getByTestId("notice").textContent).toBe("нет окна");
  });
});
