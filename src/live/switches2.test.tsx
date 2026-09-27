import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, renderHook, screen } from "@testing-library/react";
import type { Live } from "./schema";

let live: Live | null = null;
const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("../context/LiveContext", () => ({ useLive: () => live }));
vi.mock("../context/RemoteConfigContext", () => ({ useRemoteConfig: () => ({ config: {} }) }));

import SidebarNav from "../components/sidebar/SidebarNav";
import UpdatedToast from "../components/update/UpdatedToast";
import VtuberBackdrop from "../components/backdrop/VtuberBackdrop";
import { useNewsV6 } from "../components/news/NewsV6";

beforeEach(() => {
  live = null;
  invoke.mockReset();
  invoke.mockResolvedValue(null);
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("live.json: сообщество, плашка обновления, фон, новости", () => {
  it("layout.community задаёт порядок и прячет кнопки", () => {
    live = { layout: { community: ["telegram", { id: "discord", visible: false }, { id: "site", visible: false }] } };
    render(
      <SidebarNav section="news" onSection={() => {}} onSettings={() => {}} onNewsEditor={() => {}} settingsOpen={false} />,
    );
    expect(screen.queryByTitle("Telegram")).toBeTruthy();
    expect(screen.queryByTitle("Discord")).toBeNull();
    expect(screen.queryByText("notebuns.inflexus.world")).toBeNull();
  });

  it("timings.updated_toast_sec задаёт, сколько висит «Обновлено»", () => {
    vi.useFakeTimers();
    live = { timings: { updated_toast_sec: 3 } };
    const onClose = vi.fn();
    render(<UpdatedToast version="7.0.0" onWhatsNew={() => {}} onClose={onClose} />);
    act(() => {
      vi.advanceTimersByTime(2_900);
    });
    expect(onClose).not.toHaveBeenCalled();
    act(() => {
      vi.advanceTimersByTime(200);
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("settings.backdrop_interval переключает фон, пока картинки загружены", () => {
    vi.useFakeTimers();
    class LoadingImage {
      onload: (() => void) | null = null;
      onerror: (() => void) | null = null;
      set src(_: string) {
        setTimeout(() => this.onload?.(), 0);
      }
    }
    vi.stubGlobal("Image", LoadingImage);
    live = {
      settings: { backdrop_interval: 5 },
      backdrops: [
        { name: "a", image: "https://download.inflexus.world/a.jpeg" },
        { name: "b", image: "https://download.inflexus.world/b.jpeg" },
      ],
    };
    const { container } = render(<VtuberBackdrop />);
    act(() => {
      vi.advanceTimersByTime(10);
    });
    const shown = () =>
      Array.from(container.querySelectorAll<HTMLElement>("div[style*='opacity']"))
        .map((d) => d.style.opacity)
        .join(",");
    expect(shown()).toBe("1,0");
    act(() => {
      vi.advanceTimersByTime(5_000);
    });
    expect(shown()).toBe("0,1");
  });

  it("timings.news_refresh_sec задаёт период перечитывания новостей", async () => {
    vi.useFakeTimers();
    live = { timings: { news_refresh_sec: 30 } };
    renderHook(() => useNewsV6());
    await act(async () => {});
    const asked = () => invoke.mock.calls.filter((c) => c[0] === "fetch_news_v6").length;
    const first = asked();
    await act(async () => {
      vi.advanceTimersByTime(29_000);
    });
    expect(asked()).toBe(first);
    await act(async () => {
      vi.advanceTimersByTime(2_000);
    });
    expect(asked()).toBe(first + 1);
  });
});
