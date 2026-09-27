import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";

let live: Record<string, unknown> | null = null;
const invoke = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => {}) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("../../context/LiveContext", () => ({ useLive: () => live }));
vi.mock("../../context/LaunchContext", () => ({ useLaunch: () => ({ reloadConfig: vi.fn() }) }));

import SettingsModal from "./SettingsModal";

const CONFIG = {
  username: "Sylvan",
  memory_mb: 6144,
  memory_manual: false,
  width: 1280,
  height: 720,
  fullscreen: false,
  game_dir: "C:/NoteBuns",
  send_crash_reports: true,
  keep_launcher_open: true,
};

beforeEach(() => {
  live = null;
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "get_config") return Promise.resolve(CONFIG);
    if (cmd === "get_memory_info") return Promise.resolve({ system_total_mb: 16384 });
    if (cmd === "whitelist_status") return Promise.resolve({ state: "ok", expires: 1830000000, reason: "" });
    if (cmd === "describe_reset") return Promise.resolve({ dir: "C:/NoteBuns", root: false, entries: ["mods"], foreign: 0 });
    return Promise.resolve(null);
  });
});

const LABELS = [
  "Папка игры",
  "Оперативная память",
  "Разрешение окна при запуске",
  "Отправка отчётов о крашах",
  "Проверить целостность",
  "Сброс и переустановка",
  "Создать ярлык на рабочем столе",
];

function visible(label: string): boolean {
  const node = screen.queryByText(label);
  return !!node && !node.closest("[hidden]");
}

describe("live.json: layout.settings_hidden", () => {
  it("без файла все пункты настроек на месте", async () => {
    render(<SettingsModal open onClose={() => {}} />);
    await act(async () => {});
    for (const label of LABELS) expect(visible(label), label).toBe(true);
    expect(screen.getByText(/Вайтлист античита принят/)).toBeTruthy();
  });

  it("каждый пункт прячется своим ключом", async () => {
    live = {
      layout: {
        settings_hidden: ["folder", "memory", "resolution", "crash_reports", "verify", "reset", "shortcut", "whitelist"],
      },
    };
    render(<SettingsModal open onClose={() => {}} />);
    await act(async () => {});
    for (const label of LABELS) expect(visible(label), label).toBe(false);
    expect(screen.queryByText(/Вайтлист античита/)).toBeNull();
  });

  it("fullscreen, extra и maintenance прячутся, пустой раздел исчезает с заголовком", async () => {
    live = { layout: { settings_hidden: ["fullscreen", "crash_reports", "whitelist", "verify", "reset", "shortcut"] } };
    render(<SettingsModal open onClose={() => {}} />);
    await act(async () => {});
    expect(visible("Полноэкранный режим")).toBe(false);
    expect(visible("Дополнительно")).toBe(false);
    expect(visible("Обслуживание и Исправление")).toBe(false);
    expect(visible("Папка игры")).toBe(true);
  });
});

describe("live.json: memory в окне настроек", () => {
  it("шаги, отметки, порог и рекомендация берутся из файла", async () => {
    live = { memory: { steps: [6144, 8192, 10240], marks: [6144, 10240], critical_below_mb: 8192, recommended_gb: 8 } };
    render(<SettingsModal open onClose={() => {}} />);
    await act(async () => {});
    expect(screen.getByText(/рекомендуется 8 GB/)).toBeTruthy();
    expect(screen.getByText(/КРИТИЧЕСКИЙ РЕЖИМ ПАМЯТИ/)).toBeTruthy();
    expect(screen.getByText(/МЕНЕЕ 8 ГБ/)).toBeTruthy();
  });
});

