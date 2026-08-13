// =============================================================================
// Сообщение об обновлении лаунчера / Launcher updated toast
// =============================================================================
//
// После обновления лаунчер закрывается и открывается снова. Со стороны это
// выглядит как сбой при нажатии «Играть»: окно исчезло, окно вернулось, и
// человек не понимает, что произошло. Номер версии в углу замечают не все.
//
// Поэтому обновление объявляется само — один раз, зелёным, и с предложением
// посмотреть, что изменилось. Ошибкой это не выглядит, а вопрос снимает.
// =============================================================================

import { useEffect, useState } from "react";

type Props = {
  version: string;
  onWhatsNew: () => void;
  onClose: () => void;
};

/// Сколько висит, если ничего не нажимать.
const HIDE_AFTER_MS = 8_000;

const UpdatedToast = ({ version, onWhatsNew, onClose }: Props) => {
  // Появление отдельным состоянием: без него карточка возникала бы рывком, а
  // так она въезжает сверху и её видно даже боковым зрением.
  const [shown, setShown] = useState(false);

  useEffect(() => {
    const appear = setTimeout(() => setShown(true), 60);
    const leave = setTimeout(onClose, HIDE_AFTER_MS);
    return () => {
      clearTimeout(appear);
      clearTimeout(leave);
    };
  }, [onClose]);

  return (
    <div
      role="status"
      className="absolute top-3 left-1/2 z-[1600] flex items-center gap-2.5 pl-3 pr-2 py-1.5 rounded-2xl"
      style={{
        transform: `translateX(-50%) translateY(${shown ? "0" : "-14px"})`,
        opacity: shown ? 1 : 0,
        transition: "transform .35s cubic-bezier(.22,1,.36,1), opacity .35s ease",
        background: "rgba(34,197,94,.16)",
        border: "1px solid rgba(74,222,128,.50)",
        backdropFilter: "var(--glass-blur-thin)",
        WebkitBackdropFilter: "var(--glass-blur-thin)",
        boxShadow: "0 10px 30px rgba(0,0,0,.40), 0 0 24px rgba(74,222,128,.20)",
      }}
    >
      <span
        className="grid place-items-center w-5 h-5 rounded-full text-[11px] font-bold shrink-0"
        style={{
          background: "rgba(74,222,128,.20)",
          border: "1px solid rgba(74,222,128,.55)",
          color: "rgb(187,247,208)",
        }}
      >
        ✓
      </span>

      <span className="text-[13px] font-semibold text-green-100 whitespace-nowrap">
        Обновлено до {version}
      </span>

      <button
        onClick={onWhatsNew}
        className="shrink-0 text-[12px] text-green-200/90 hover:text-white underline underline-offset-2 decoration-dotted cursor-pointer transition-colors"
      >
        что нового
      </button>

      <button
        onClick={onClose}
        title="Скрыть"
        aria-label="Скрыть сообщение об обновлении"
        className="shrink-0 w-6 h-6 grid place-items-center rounded-lg text-green-200/60 hover:text-white hover:bg-white/10 transition-colors cursor-pointer"
      >
        ✕
      </button>
    </div>
  );
};

export default UpdatedToast;
