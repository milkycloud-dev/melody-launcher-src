// =============================================================================
// Полноэкранный сплэш: алмазы вылетают из кнопки «Играть» и падают вниз
// Full-screen splash: diamonds burst from the "Play" button and fall down
// =============================================================================
//
// Раньше блоки летели «в лицо» через фейковую глубину Z. Теперь физика обычная,
// экранная: начальный выброс вверх-в стороны, затем постоянное ускорение вниз.
// Так движение читается как настоящее падение, а не как наезд камеры.
//
// Blocks used to fly "into the face" through a fake Z depth. The physics is now
// plain screen-space: an initial upward/outward burst, then constant downward
// acceleration. That reads as real falling instead of a camera dolly.
// =============================================================================

import { useEffect, useRef } from "react";
import { Portal } from "../Portal";

interface DiamondParticle {
  x: number;
  y: number;
  /** Скорость в пикселях за кадр при 60 FPS / Speed in px per frame at 60 FPS */
  vx: number;
  vy: number;
  size: number;
  rotation: number;
  vRot: number;
  alpha: number;
}

/** Ускорение свободного падения, пикселей за кадр² при 60 FPS.
 *  Gravity, px per frame² at 60 FPS. */
const GRAVITY = 0.42;

/** Сопротивление воздуха по горизонтали: разлёт затухает, падение — нет.
 *  Horizontal drag: the spread decays, the fall does not. */
const DRAG = 0.992;

const PARTICLE_COUNT = 90;

export default function PlaySplashOverlay() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const textureRef = useRef<HTMLImageElement | null>(null);

  // Оригинальная 16×16 текстура предмета «алмаз» (assets/minecraft/textures/
  // item/diamond.png, 1.21.8), вшита в Base64: сетевой запрос за картинкой
  // успел бы не всегда, а без текстуры алмаз не рисуется вовсе.
  //
  // The original 16x16 diamond item texture (assets/minecraft/textures/item/
  // diamond.png, 1.21.8), inlined as Base64: a network request would not always
  // make it in time, and without the texture nothing is drawn at all.
  useEffect(() => {
    const img = new Image();
    img.src =
      'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAMAAAAoLQ9TAAAAIVBMVEUAAAD////V//ah++hK7dks4NggxbUaqqcckZoRcnoUXlN/hNeyAAAAAXRSTlMAQObYZgAAAFxJREFUeNqNjzkOxDAMAyORS1n8/4MXyGEnQIpMN1Po2L7S3f3wiMi+O4mUbw4kKK8QGUl6OQmUyldIAhgrhABw1BWSrKqSxjnELEmqucW/I2Ae4kEC8jbxzvubfzBNAqq5tnU2AAAAAElFTkSuQmCC';
    textureRef.current = img;
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let animId: number;
    let running = false;
    let lastTime = 0;
    let particles: DiamondParticle[] = [];

    const triggerBurst = () => {
      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;

      // Точка выброса — центр кнопки «Играть».
      //
      // Раньше координаты были долями окна и указывали на левую панель, где
      // кнопка стояла в старом макете. Теперь она внизу по центру, и точка
      // берётся у самой кнопки: доли пришлось бы подгонять заново при каждой
      // правке вёрстки.
      const button = document.querySelector("[data-splash-origin]");
      let originX = canvas.width * 0.5;
      let originY = canvas.height * 0.86;
      if (button) {
        const box = button.getBoundingClientRect();
        originX = box.left + box.width / 2;
        originY = box.top + box.height / 2;
      }

      // Скорость выброса берём от высоты окна, а не константой: иначе на
      // высоком экране дуга получалась низкой, а на низком алмазы улетали
      // за верхний край.
      // Launch speed is derived from the window height instead of a constant:
      // otherwise the arc looked flat on a tall screen, and on a short one the
      // diamonds shot past the top edge.
      const vMax = Math.sqrt(2 * GRAVITY * canvas.height * 0.7);

      for (let i = 0; i < PARTICLE_COUNT; i++) {
        // Разлёт веером вверх: угол от -160° до -20°, чтобы ни один алмаз
        // не стартовал строго вниз и все успели описать дугу.
        // Fan-shaped upward spread: -160° to -20°, so no diamond starts straight
        // down and every one has room to arc.
        const angle = (-160 + Math.random() * 140) * (Math.PI / 180);
        const speed = vMax * (0.45 + Math.random() * 0.55);

        particles.push({
          x: originX + (Math.random() - 0.5) * 40,
          y: originY + (Math.random() - 0.5) * 30,
          vx: Math.cos(angle) * speed,
          vy: Math.sin(angle) * speed,
          size: 20 + Math.random() * 20,
          rotation: Math.random() * Math.PI * 2,
          vRot: (Math.random() - 0.5) * 0.22,
          alpha: 1,
        });
      }

      // Цикл мог остановиться после прошлого залпа — поднимаем его снова.
      // The loop may have stopped after the previous burst — start it again.
      if (!running) {
        running = true;
        lastTime = performance.now();
        animId = requestAnimationFrame(render);
      }
    };

    window.addEventListener("play-started", triggerBurst);

    const render = (now: number) => {
      // Цикл живёт только пока есть что рисовать: иначе clearRect крутился бы
      // 60 раз в секунду по пустому экрану всё время работы лаунчера.
      //
      // The loop only lives while there is something to draw: otherwise
      // clearRect would run 60 times a second on an empty screen for the entire
      // launcher lifetime.
      if (particles.length === 0) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        running = false;
        return;
      }

      // Шаг в единицах кадра при 60 FPS. Без него на мониторе 144 Гц алмазы
      // падали бы вдвое медленнее, а на 30 FPS — вдвое быстрее.
      // Step in 60-FPS frame units. Without it diamonds would fall half as fast
      // on a 144 Hz monitor and twice as fast at 30 FPS.
      // Ограничение сверху спасает от скачка после сворачивания окна, когда
      // requestAnimationFrame не вызывается и накапливается большой разрыв.
      // The upper clamp guards against a jump after the window is minimised,
      // when requestAnimationFrame stops firing and a large gap builds up.
      const dt = Math.min(3, (now - lastTime) / (1000 / 60)) || 1;
      lastTime = now;

      if (canvas.width !== window.innerWidth || canvas.height !== window.innerHeight) {
        canvas.width = window.innerWidth;
        canvas.height = window.innerHeight;
      }
      ctx.clearRect(0, 0, canvas.width, canvas.height);

      const img = textureRef.current;
      const ready = img && img.complete && img.naturalWidth > 0;

      for (let i = particles.length - 1; i >= 0; i--) {
        const p = particles[i];

        p.vy += GRAVITY * dt;
        p.vx *= Math.pow(DRAG, dt);
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        p.rotation += p.vRot * dt;

        // Гаснут у самого низа. Порог намеренно ниже точки выброса (0.80):
        // иначе алмаз начинал таять сразу же, едва пойдя вниз, и падения было
        // не видно — только взлёт.
        //
        // They fade right at the bottom. The threshold is deliberately below
        // the launch point (0.80): otherwise a diamond started dissolving the
        // moment it turned downward and the fall was invisible — only the rise.
        if (p.y > canvas.height * 0.95) {
          p.alpha -= 0.05 * dt;
        }

        if (p.alpha <= 0 || p.y - p.size > canvas.height) {
          particles.splice(i, 1);
          continue;
        }

        // Без загруженной текстуры блок не рисуется вовсе. Раньше здесь была
        // запасная заливка сплошным цветом — те самые «слаймы», мелькавшие
        // пока текстура не подгрузилась. Пропустить кадр незаметно, цветной
        // квадрат вместо блока — заметно сразу.
        //
        // Without a loaded texture the block is not drawn at all. This used to
        // fall back to a solid colour fill — the "slime" squares that flashed
        // while the texture was still loading. Skipping a frame goes unnoticed;
        // a coloured square instead of a block does not.
        if (!ready) continue;

        ctx.save();
        ctx.globalAlpha = Math.max(0, Math.min(1, p.alpha));
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rotation);

        ctx.imageSmoothingEnabled = false; // пиксельная четкость / pixel-crisp
        ctx.drawImage(img, -p.size / 2, -p.size / 2, p.size, p.size);

        // Обводки нет намеренно: у блока она подчёркивала грань куба, а вокруг
        // предмета с прозрачным фоном рисовала бы рамку по пустоте.
        // No outline on purpose: on a block it emphasised the cube edge, but
        // around an item with a transparent background it would draw a frame
        // over empty space.
        ctx.restore();
      }

      animId = requestAnimationFrame(render);
    };

    return () => {
      window.removeEventListener("play-started", triggerBurst);
      cancelAnimationFrame(animId);
    };
  }, []);

  return (
    <Portal>
      <canvas
        ref={canvasRef}
        width={window.innerWidth}
        height={window.innerHeight}
        className="pointer-events-none fixed inset-0 z-[9999] w-screen h-screen"
      />
    </Portal>
  );
}
