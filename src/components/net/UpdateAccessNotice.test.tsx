// =============================================================================
// Окно «связи с основным сервером нет» / The "no link to the main server" window
// =============================================================================
//
// Случая два, и они говорят разное: при жёлтом играть можно, при красном
// нельзя, и человек должен понять это из текста, а не из поведения кнопки.
// Плюс три выхода: проверить снова, скачать вручную (с GitHub или с
// зеркала) и спросить помощи.
// =============================================================================

import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

const openExternalSafely = vi.fn();
vi.mock("../../utils/safeOpen", () => ({
  openExternalSafely: (...args: unknown[]) => openExternalSafely(...args),
}));

vi.mock("../../context/UiTextContext", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../context/UiTextContext")>();
  return {
    ...actual,
    useUiText: () => ({
      t: (_key: string, fallback: string, vars?: Record<string, string | number>) => actual.fillText(fallback, vars),
      link: (_key: string, fallback: string) => fallback,
    }),
  };
});

vi.mock("../../context/RemoteConfigContext", () => ({
  useRemoteConfig: () => ({ config: { link_discord: "https://discord.example" } }),
}));

import UpdateAccessNotice from "./UpdateAccessNotice";
import type { UpdateAccess } from "../../utils/updateAccess";

const BLOCKED: UpdateAccess = {
  github: false,
  known: false,
  latest: "",
  current: "6.0.3",
  newer: false,
  detail: "api.github.com: соединение не установлено",
};

const FALLBACK: UpdateAccess = {
  ...BLOCKED,
  known: true,
  latest: "6.1.0",
  newer: true,
  detail: "raw.githubusercontent.com: превышено время ожидания",
};

const onRetry = vi.fn();
const onClose = vi.fn();

beforeEach(() => {
  openExternalSafely.mockReset();
  onRetry.mockReset();
  onClose.mockReset();
});

function show(
  access: UpdateAccess = BLOCKED,
  mode: "blocked" | "fallback" = "blocked",
  checking = false,
) {
  return render(
    <UpdateAccessNotice
      access={access}
      mode={mode}
      checking={checking}
      onRetry={onRetry}
      onClose={onClose}
    />,
  );
}

describe("данных нет вовсе", () => {
  it("называет причину, требуемый узел и закрытый запуск", async () => {
    show();

    expect(
      await screen.findByRole("heading", { name: /Ошибка проверки обновлений/ }),
    ).toBeTruthy();
    expect(screen.getByText(/нужен доступ к github\.com/)).toBeTruthy();
    expect(screen.getByText(/запуск игры закрыт/)).toBeTruthy();
    expect(screen.getByText(/api\.github\.com: соединение не установлено/)).toBeTruthy();
  });

  it("молчит о новой версии, пока её номер неизвестен", () => {
    show();
    expect(screen.queryByText(/Уже вышла версия/)).toBeNull();
  });
});

describe("данные с запасного зеркала", () => {
  it("говорит про нестабильную сеть и не пугает запретом", async () => {
    show(FALLBACK, "fallback");

    expect(
      await screen.findByRole("heading", { name: /Связь с основным сервером потеряна/ }),
    ).toBeTruthy();
    expect(screen.getByText(/поэтому играть можно/)).toBeTruthy();
    expect(screen.getByText(/возможны обрывы подключения/)).toBeTruthy();
    expect(screen.queryByText(/запуск игры закрыт/)).toBeNull();
  });

  it("называет версию, если её узнали с зеркала", () => {
    show(FALLBACK, "fallback");
    expect(screen.getByText(/Уже вышла версия/)).toBeTruthy();
    expect(screen.getByText(/6\.1\.0/)).toBeTruthy();
    expect(screen.getByText(/у вас 6\.0\.3/)).toBeTruthy();
  });
});

describe("выходы из окна", () => {
  it("повторная проверка запускается по кнопке", async () => {
    const user = userEvent.setup();
    show();

    await user.click(screen.getByText("Проверить снова"));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("во время проверки кнопка не принимает повторных нажатий", async () => {
    const user = userEvent.setup();
    show(BLOCKED, "blocked", true);

    const button = screen.getByText("Проверяем...");
    expect(button.hasAttribute("disabled")).toBe(true);
    await user.click(button);
    expect(onRetry).not.toHaveBeenCalled();
  });

  it("ручная загрузка ведёт на страницу выпусков", async () => {
    const user = userEvent.setup();
    show();

    await user.click(screen.getByText("Скачать вручную"));
    expect(openExternalSafely).toHaveBeenCalledWith(
      "https://github.com/milkycloud-dev/melody-launcher-minecraft/releases/",
    );
  });

  it("зеркало ведёт в папку с установщиком", async () => {
    const user = userEvent.setup();
    show();

    await user.click(screen.getByText("Скачать с зеркала"));
    expect(openExternalSafely).toHaveBeenCalledWith(
      "https://download.inflexus.world/cloud/exe-mirror/",
    );
  });

  it("за помощью отправляет в Discord", async () => {
    const user = userEvent.setup();
    show();

    await user.click(screen.getByText("Помощь в Discord"));
    expect(openExternalSafely).toHaveBeenCalledWith("https://discord.example");
  });

  it("окно закрывается", async () => {
    const user = userEvent.setup();
    show();

    await user.click(screen.getByText("Закрыть"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });
});
