// =============================================================================
// Сообщение об обновлении / The updated toast
// =============================================================================
//
// Оно должно назвать версию, увести к списку изменений и уйти само. Висящее
// вечно сообщение — такой же мусор на экране, как и его отсутствие.
// =============================================================================

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";

import UpdatedToast from "./UpdatedToast";

const onWhatsNew = vi.fn();
const onClose = vi.fn();

beforeEach(() => {
  onWhatsNew.mockReset();
  onClose.mockReset();
});

afterEach(() => {
  vi.useRealTimers();
});

describe("сообщение об обновлении", () => {
  it("называет версию одной строкой", () => {
    render(<UpdatedToast version="6.0.3" onWhatsNew={onWhatsNew} onClose={onClose} />);

    expect(screen.getByText(/Обновлено до 6\.0\.3/)).toBeTruthy();
  });

  it("уводит к списку изменений", async () => {
    const user = userEvent.setup();
    render(<UpdatedToast version="6.0.3" onWhatsNew={onWhatsNew} onClose={onClose} />);

    await user.click(screen.getByText("что нового"));
    expect(onWhatsNew).toHaveBeenCalledTimes(1);
  });

  it("закрывается вручную", async () => {
    const user = userEvent.setup();
    render(<UpdatedToast version="6.0.3" onWhatsNew={onWhatsNew} onClose={onClose} />);

    await user.click(screen.getByLabelText("Скрыть сообщение об обновлении"));
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("уходит через восемь секунд и не раньше", () => {
    vi.useFakeTimers();
    render(<UpdatedToast version="6.0.3" onWhatsNew={onWhatsNew} onClose={onClose} />);

    act(() => {
      vi.advanceTimersByTime(7_500);
    });
    expect(onClose).not.toHaveBeenCalled();

    act(() => {
      vi.advanceTimersByTime(1_000);
    });
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("снятое с экрана сообщение не закрывает себя задним числом", () => {
    // Таймер снимается вместе с карточкой: иначе он сработал бы уже после
    // ухода и закрыл бы то, чего нет.
    vi.useFakeTimers();
    const view = render(
      <UpdatedToast version="6.0.3" onWhatsNew={onWhatsNew} onClose={onClose} />,
    );

    view.unmount();
    act(() => {
      vi.advanceTimersByTime(30_000);
    });
    expect(onClose).not.toHaveBeenCalled();
  });
});
