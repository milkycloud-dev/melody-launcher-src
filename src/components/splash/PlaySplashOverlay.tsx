// =============================================================================
// Полноэкранный 3D-сплэш вылетающих кубов Minecraft прямиком в экран (60 FPS)
// Full-Screen 3D Minecraft Blocks Fly-In-Face Splash Overlay (60 FPS)
// =============================================================================

import { useEffect, useRef } from "react";
import { Portal } from "../Portal";

interface Minecraft3DParticle {
  nx: number;
  ny: number;
  z: number;
  vz: number;
  vnx: number;
  vny: number;
  rotation: number;
  vRot: number;
  alpha: number;
  colorType: "grass" | "dirt" | "stone" | "emerald" | "diamond" | "gold" | "tnt" | "log" | "obsidian";
  baseSize: number;
}

export default function PlaySplashOverlay() {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const texturesRef = useRef<Record<string, HTMLImageElement>>({});

  // Мгновенная предзагрузка Base64 PNG-текстур блоков (0мс задержки)
  useEffect(() => {
    const dataURIs: Record<string, string> = {
      grass: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAMAAAAoLQ9TAAAAeFBMVEWcy2yXxmeTwmOSwWKQv2CNvF2KuVp/v1V+vlSDslOBsFF2tkx1tUt0tEpzs0lxsUdwsEa5hVxvr0VtrUNsrEJrq0FqqkBpqT9oqD5npz2Hh4dmpjxkpDpiojhhoTdgoDZfnzVXly2WbEpQkCZsbGx0WER5VTpZPSnN78OwAAAAnElEQVR42jWNCw7CMAxDw/8/CBuMbTBGGPb9b4hbQRtZT3Gfaodd0XXnoVrvrk3dv0vbV8vthrfHMJ0XfdVcbEG71zzxsJpN+HrSOJJHkgNLgoQFwhkQc0QQBkYISEADN1e2Ak+jyhKHlGDOsJS6FCNZhkg2oZMlLbIfdJfUwrKoZpRCjSnzBj8pKfgg1U6ZYYlAheP/ratuocjvvsNMH5BFYTKgAAAAAElFTkSuQmCC',
      dirt: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAFVBMVEW5hVyHh4eWbEpsbGx0WER5VTpZPSnqDkA3AAAAbklEQVR42hXLwQnDQAwEwOVA7uDyNgq6AtJD/mLD6m0Muv5LCJ7/YES6OhNsvjLGhpXJtA1vW+nMQJy31o+Ncu4uJUwzDSQE13I5giyGGuxqCQTTxnX4RPDkJ+5ChZskgPp6HemIqwp8+ojp8voDZ2EdYwBe7AYAAAAASUVORUSComputer',
      stone: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAAAAAA6mKC9AAAAZElEQVR42jWNsQ0AMQjEGJcB3HsEr/xSkncBOgkfUyXIguoo4mEXGdkFFvBdlGmpwKCAWIWOeYFladCK4n2BXZZn6vR3dsXRfLnKWfFoXmtUrX81AiboaZ9u4I1G8KdqPICl6AdyLn2NfcJFIAAAAABJRU5ErkJggg==',
      diamond: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAHlBMVEXV//Z359GNrbGioqIe0NaPj49/f390dHQjlphnZ2fHnuD/AAAAiElEQVR42gVAMQrCMBR93sChg45WmgsI4lwQM4qShK5C3sdRoT9kLTi42SEtva3AR9GcogO1OC+LQpbzc84bwvlmHHyToMzFaCCi/Layyj3StbLGkujKvl5u8YCx9XmlDHiY6WWH+xGTXkrdzQlkdGH8eEg3hXVlA9zuq6e2IeTtfDRJQbIn6f6qxS+NaJn2aQAAAABJRU5ErkJggg==',
      gold: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAHlBMVEX//7X87kvrnQ6ioqKPj49/f3+ccCB0dHRoaGhcXFxcSQIKAAAAjklEQVR42hXLzQ2CMBgG4JcNjLpA0QTPIGEAWmWAfrZeS/g5C03hjlIWILqt+twfcO7s4IhAttKkFwXli3Ue1wpSLKa5mwZWr6zlYQqp2SYakh5Wxtvyv5zvDql7VChMXnJ6/jpLz+LzFpiSqx/r0wzyk3iFQQtVR7eO7TJcWJBbk/VQ8Z4o4UeQTJ0Uir7gZysnxZjc/QAAAABJRU5ErkJggg==',
      emerald: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAJFBMVEXZ/+tB84QX3WKPj48XxUR/f390dHRoaGgcmClSa1A3Wz4Aexi817XJAAAAjklEQVR42hXIoQrCUBQG4J9Vi1E0Ly3J4Q58AbG6w39ledwzZh0sWNW+MuHaF4yiyB5P9sUPIj7URoJRxcXOo0yMTTJPxkGy3BC4G1VyQnW7etR1hXBZTmMoBzTPze1lfYo+PYix+KH4CF1sHdqgp+O6M5B078Vd4S3677TvIGXiz9e8gg+Za50KSDEVzz+iVy0bT+zk1AAAAABJRU5ErkJggg==',
      tnt: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAHlBMVEX////d2dnOzs6+srPqQxjbLxqRLRGxFSc3NlYbGjwg8AI1AAAATUlEQVR42mNwCYdAhtAyCMTHYBJUEhRSFBRgYOyY2KQp0anAIKyp1KGh2CjIwCQh2NihNMmQgVFTsUlTaaICgzEUMJSnQSA+k8vLIBAAaGUqJHBby+wAAAAASUVORUSComputer',
      log: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAElBMVEWYeEmRcUJ0WjZfSitMPSY4Kxj0FtFUAAAAaklEQVR42hXGQRHDMAwEQI1VBJINwLoTgLgEaiHohD+YOPtaoaXl3BBqas6C5DeVPBkgkOXSkVDQxKpT+8kqX2ZvbrvCYcJ/XHA3iV8sdLslJhI84UnLVvIJH5qxpJXRGSG2Y5D7TXXGxgPEiBE7ybf/RAAAAABJRU5ErkJggg==',
      obsidian: 'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQBAMAAADt3eJSAAAAD1BMVEU7J1QnHj0QDBwGAwsAAAFbDTSxAAAAaUlEQVR42gVAARGAMAj8mUA3AzhYAOUJoED/TB68Ut/xNLiFb9wVhfPpaybePs3KHJ+squmRCVpCNBbG9+ekJvySq3hPVZI7qgl56aBihTmPph+Cyu4ng3kJ2vRSHMoQ+8FGHLU9o5FwkfyEoFb7iY82bAAAAAElFTkSuQmCC',
    };

    Object.entries(dataURIs).forEach(([type, src]) => {
      const img = new Image();
      img.src = src;
      texturesRef.current[type] = img;
    });
  }, []);

  // 60 FPS 3D Рендер-цикл
  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    let animId: number;
    let running = false;
    let particles: Minecraft3DParticle[] = [];

    const triggerExplosion = () => {
      const types: Minecraft3DParticle["colorType"][] = [
        "grass",
        "dirt",
        "stone",
        "emerald",
        "diamond",
        "gold",
        "tnt",
        "log",
        "obsidian",
      ];

      canvas.width = window.innerWidth;
      canvas.height = window.innerHeight;

      // Спавним 110 блоков с разнесенной начальной глубиной Z для 3-секундного кинематографичного потока
      for (let i = 0; i < 110; i++) {
        const angle = Math.random() * Math.PI * 2;
        const spread = 0.02 + Math.random() * 0.38;
        particles.push({
          nx: Math.cos(angle) * spread,
          ny: Math.sin(angle) * spread,
          z: 0.005 + (i / 110) * 0.35,
          vz: 0.003 + Math.random() * 0.004,
          vnx: Math.cos(angle) * (0.001 + Math.random() * 0.006),
          vny: Math.sin(angle) * (0.001 + Math.random() * 0.006),
          baseSize: 22 + Math.random() * 16,
          rotation: Math.random() * Math.PI * 2,
          vRot: (Math.random() - 0.5) * 0.12,
          alpha: 1,
          colorType: types[Math.floor(Math.random() * types.length)],
        });
      }

      // Цикл мог остановиться после прошлого залпа — поднимаем его снова.
      // The loop may have stopped after the previous burst — start it again.
      if (!running) {
        running = true;
        animId = requestAnimationFrame(render);
      }
    };

    // Слушаем эвент клика по кнопке Играть
    window.addEventListener("play-started", triggerExplosion);

    const render = () => {
      // Цикл живёт только пока есть что рисовать.
      //
      // Раньше requestAnimationFrame планировался безусловно и крутился всё
      // время работы лаунчера, вызывая clearRect по 60 раз в секунду при пустом
      // экране. Теперь после последней частицы цикл останавливается и
      // запускается заново только по нажатию «Играть».
      //
      // The loop only lives while there is something to draw.
      //
      // requestAnimationFrame used to be scheduled unconditionally and ran for
      // the entire launcher lifetime, calling clearRect 60 times a second on an
      // empty screen. It now stops after the last particle and restarts only
      // when "Play" is pressed.
      if (particles.length === 0) {
        ctx.clearRect(0, 0, canvas.width, canvas.height);
        running = false;
        return;
      }

      {
        if (canvas.width !== window.innerWidth || canvas.height !== window.innerHeight) {
          canvas.width = window.innerWidth;
          canvas.height = window.innerHeight;
        }
        ctx.clearRect(0, 0, canvas.width, canvas.height);

        const centerX = canvas.width / 2;
        const centerY = canvas.height / 2;

        particles.sort((a, b) => a.z - b.z);

        // Начальная точка выброса блоков (кнопка "Играть" в левой панели)
        const btnNx = -0.32;
        const btnNy = 0.30;

        for (let i = particles.length - 1; i >= 0; i--) {
          const p = particles[i];

          // Гладкое 3-секундное ускорение Z прямиком в экран
          p.z += p.vz;
          p.vz *= 1.022;
          p.nx += p.vnx;
          p.ny += p.vny;
          p.rotation += p.vRot;

          const depth = Math.max(0.008, 1.15 - p.z);
          const scale = Math.min(14.0, 1.0 / depth);

          // Траектория вылета: выбиваются из кнопки Играть (btnNx, btnNy) и стремятся к центру и в лицо
          const flyProgress = Math.min(1.0, p.z * 2.2);
          const currNx = btnNx + (p.nx - btnNx) * flyProgress;
          const currNy = btnNy + (p.ny - btnNy) * flyProgress;

          const screenX = centerX + currNx * scale * canvas.width * 0.45;
          const screenY = centerY + currNy * scale * canvas.height * 0.45;
          const renderSize = p.baseSize * scale;

          if (p.z > 0.98) {
            p.alpha -= 0.025;
          }

          if (p.alpha <= 0 || p.z > 1.3) {
            particles.splice(i, 1);
            continue;
          }

          const img = texturesRef.current[p.colorType];

          // Без загруженной текстуры блок не рисуется вовсе.
          //
          // Раньше здесь была запасная заливка сплошным цветом — те самые
          // «слаймы», которые появлялись, пока текстуры ещё не подгрузились.
          // Пропустить кадр незаметно, а цветной квадрат вместо блока заметен
          // сразу.
          //
          // Without a loaded texture the block is not drawn at all.
          //
          // This used to fall back to a solid colour fill — the "slime" squares
          // that appeared while the textures were still loading. Skipping a frame
          // goes unnoticed; a coloured square instead of a block does not.
          if (!img || !img.complete || img.naturalWidth === 0) {
            continue;
          }

          ctx.save();
          ctx.globalAlpha = Math.max(0, Math.min(1, p.alpha));
          ctx.translate(screenX, screenY);
          ctx.rotate(p.rotation);

          ctx.imageSmoothingEnabled = false; // 100% пиксельная четкость
          ctx.drawImage(img, -renderSize / 2, -renderSize / 2, renderSize, renderSize);

          ctx.strokeStyle = "rgba(0, 0, 0, 0.45)";
          ctx.lineWidth = Math.max(1, 1.5 * Math.min(3, scale));
          ctx.strokeRect(-renderSize / 2, -renderSize / 2, renderSize, renderSize);

          ctx.restore();
        }
      }

      animId = requestAnimationFrame(render);
    };

    return () => {
      window.removeEventListener("play-started", triggerExplosion);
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
