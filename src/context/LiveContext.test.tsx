import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render } from "@testing-library/react";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { LiveProvider } from "./LiveContext";

afterEach(() => {
  vi.useRealTimers();
  document.documentElement.style.cssText = "";
});

describe("live.json: провайдер", () => {
  it("theme перекрашивает только известные переменные и отбрасывает опасные значения", async () => {
    document.documentElement.style.setProperty("--sky-500", "#38bdf8");
    document.documentElement.style.setProperty("--ink-900", "#0b0c10");
    invoke.mockImplementation(() =>
      Promise.resolve({ theme: { "--sky-500": "#ff8800", "--ink-900": "url(https://x)", "--unknown": "#fff" } }),
    );
    render(<LiveProvider>{null}</LiveProvider>);
    await act(async () => {});
    const root = document.documentElement.style;
    expect(root.getPropertyValue("--sky-500")).toBe("#ff8800");
    expect(root.getPropertyValue("--ink-900")).toBe("#0b0c10");
    expect(root.getPropertyValue("--unknown")).toBe("");
  });

  it("timings.live_refresh_min задаёт, как часто перечитывать live.json", async () => {
    vi.useFakeTimers();
    invoke.mockReset();
    invoke.mockImplementation(() => Promise.resolve({ revision: 5, timings: { live_refresh_min: 3 } }));
    render(<LiveProvider>{null}</LiveProvider>);
    await act(async () => {});
    const refreshes = () => invoke.mock.calls.filter((c) => c[0] === "refresh_live").length;
    const first = refreshes();
    await act(async () => {
      vi.advanceTimersByTime(2 * 60_000 + 50_000);
    });
    expect(refreshes()).toBe(first);
    await act(async () => {
      vi.advanceTimersByTime(20_000);
    });
    expect(refreshes()).toBe(first + 1);
  });
});
