import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { ChampionChip } from "./TopPlayers";
import { Icon } from "../../design/ds";
import { readTopChip, type TopChip } from "../../live/schema";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const draw = (chip: Partial<TopChip>, compact = false) =>
  render(
    <ChampionChip
      name="Sylvan"
      title="Топ-игрок за вчера: Sylvan"
      compact={compact}
      chip={{ ...readTopChip(null), ...chip }}
      onClick={() => {}}
    />,
  );

const head = (container: HTMLElement) => container.querySelector('img[src*="minotar.net"]');
const chipButton = () => screen.getByTitle("Топ-игрок за вчера: Sylvan");

describe("чип топ-игрока", () => {
  it("по умолчанию как у стримеров: голова 20px внутри пилюли, ник по центру с ней", () => {
    const { container } = draw({});
    const img = head(container) as HTMLImageElement;
    expect(img).toBeTruthy();
    expect(img.getAttribute("width")).toBe("20");
    const button = chipButton();
    expect(button.style.padding).toBe("6px 10px 6px 6px");
    expect(button.style.alignItems).toBe("center");
    expect(button.style.borderRadius).toBe("var(--radius-pill)");
    expect(button.className).not.toContain("nb-glow");
    expect(screen.getByText("Sylvan").className).not.toContain("nb-shine-text");
    expect(container.querySelector("svg")).toBeTruthy();
  });

  it("все иконки интерфейса есть в наборе", () => {
    for (const name of ["crown", "x", "check", "link", "settings", "newspaper", "shopping-bag", "file-text", "sparkles", "map", "trophy"]) {
      const { container, unmount } = render(<Icon name={name} />);
      expect(container.querySelector("svg"), name).toBeTruthy();
      unmount();
    }
  });

  it("голову можно убрать, отступы тогда ровные", () => {
    const { container } = draw({ head: false });
    expect(head(container)).toBeNull();
    expect(chipButton().style.padding).toBe("6px 12px");
  });

  it("корона, блик, свечение и обводка переключаются", () => {
    const { container } = draw({
      crown: false,
      shine: true,
      glow: true,
      border: "none",
      shineColor: "#ffffff",
      glowColor: "#f59e0b",
    });
    expect(container.querySelector("svg")).toBeNull();
    expect(screen.getByText("Sylvan").className).toContain("nb-shine-text");
    const button = chipButton();
    expect(button.className).toContain("nb-glow");
    expect(button.style.borderStyle).toBe("none");
    expect(button.style.getPropertyValue("--nb-glow-color")).toBe("#f59e0b");
    expect(button.style.getPropertyValue("--nb-shine-peak")).toBe("#ffffff");
  });

  it("свои цвета обводки, фона и текста", () => {
    draw({ border: "#22c55e", background: "#101010", text: "#fde68a" });
    const button = chipButton();
    expect(button.style.border).toContain("rgb(34, 197, 94)");
    expect(button.style.background).toContain("rgb(16, 16, 16)");
    expect(screen.getByText("Sylvan").style.color).toBe("rgb(253, 230, 138)");
  });

  it("свёрнутое меню: квадратная голова 36px, без головы корона", () => {
    const withHead = draw({}, true);
    expect(head(withHead.container)?.getAttribute("width")).toBe("36");
    withHead.unmount();
    const noHead = draw({ head: false }, true);
    expect(head(noHead.container)).toBeNull();
    expect(noHead.container.querySelector("svg")).toBeTruthy();
  });
});
