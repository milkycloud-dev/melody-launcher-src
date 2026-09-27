import { useLive } from "../../context/LiveContext";
import { readDecor, spriteUrl } from "../../live/schema";

const SLOTS = [
  { left: -30, bottom: -6, size: 30, delay: 0, tilt: -10 },
  { right: -30, bottom: -6, size: 30, delay: 0.6, tilt: 10 },
  { left: -52, bottom: 16, size: 22, delay: 1.1, tilt: -18 },
  { right: -52, bottom: 16, size: 22, delay: 1.7, tilt: 18 },
  { left: 18, top: -18, size: 20, delay: 0.3, tilt: -6 },
  { right: 18, top: -18, size: 20, delay: 0.9, tilt: 6 },
  { left: -74, bottom: -2, size: 18, delay: 1.4, tilt: -24 },
  { right: -74, bottom: -2, size: 18, delay: 2.0, tilt: 24 },
];

export default function PlayDecor() {
  const live = useLive();
  const spec = readDecor(live, "play_button");
  if (!spec.enabled || spec.count <= 0) return null;
  const src = spriteUrl(spec.sprite);

  return (
    <div aria-hidden="true" className="pointer-events-none absolute inset-0">
      {SLOTS.slice(0, spec.count).map((slot, i) => (
        <img
          key={i}
          src={src}
          alt=""
          draggable={false}
          className="absolute select-none nb-decor-bob"
          style={{
            left: slot.left,
            right: slot.right,
            top: slot.top,
            bottom: slot.bottom,
            width: slot.size,
            height: slot.size,
            imageRendering: "pixelated",
            animationDelay: `${slot.delay}s`,
            ["--nb-tilt" as string]: `${slot.tilt}deg`,
            filter: "drop-shadow(0 3px 4px rgba(0,0,0,.45))",
          }}
        />
      ))}
    </div>
  );
}
