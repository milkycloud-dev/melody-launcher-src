import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";

// Компонент Portal для рендера элементов вне основной иерархии DOM
// Portal component for rendering elements outside the main DOM hierarchy
export function Portal({ children }: { children: React.ReactNode }) {
  const el = useRef(document.createElement("div"));

  // Добавляем и удаляем элемент из DOM при монтировании/размонтировании
  // Add and remove element from DOM on mount/unmount
  useEffect(() => {
    const root = document.body;
    root.appendChild(el.current);
    return () => {
      root.removeChild(el.current);
    };
  }, []);

  return createPortal(children, el.current);
}
