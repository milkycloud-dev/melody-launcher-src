// =============================================================================
// Фон окна — ведущие / Window backdrop — the hosts
// =============================================================================
//
// Плоский скриншот игры на фоне заменён на артворки ведущих. На каждого
// приходится два слоя: размытая подложка, растянутая за края и медленно
// плывущая, и поверх неё чёткая картинка, левый край которой растворяется в
// подложке. Иначе прямоугольник артворка резал бы окно пополам.
//
// Ведущие сменяют друг друга плавно, раз в несколько секунд.
//
// Затемнение слева — не украшение, а защита: под ним лежат боковое меню и
// новости, и без него текст читался бы поверх светлой части картинки.
//
// The flat game screenshot behind the window is replaced by host artwork. Each
// host gets two layers: a blurred wash stretched past the edges and drifting
// slowly, and the crisp artwork on top whose left edge dissolves into that wash.
// Otherwise the rectangle of the artwork would cut the window in half.
//
// Hosts cross-fade into one another every few seconds.
//
// The scrim on the left is protection rather than decoration: the sidebar and
// the news live under it, and without it the text would sit on the bright part
// of the picture.
// =============================================================================

import { useEffect, useMemo, useState } from "react";
import { useRemoteConfig } from "../../context/RemoteConfigContext";

export type Host = {
  name: string;
  backdrop: string;
  /// Куда смещать кадрирование: у Минечки персонаж справа, у Мелоди по центру.
  /// Where to bias the crop: Minechka's character sits right, Melody's centred.
  position: string;
};

export const DEFAULT_HOSTS: Host[] = [
  {
    name: "cinaminnie",
    backdrop: "/images/hosts/cinaminnie.jpg",
    position: "right center",
  },
  {
    name: "meowlody_note",
    backdrop: "/images/hosts/meowlody_note_background.png",
    position: "center",
  },
];

const DEFAULT_INTERVAL = 30;

type Props = {
  hosts?: Host[];
  /// Секунды между сменой ведущих.
  /// Seconds between host changes.
  interval?: number;
};

const VtuberBackdrop = ({ hosts, interval }: Props) => {
  const { config } = useRemoteConfig();
  const [active, setActive] = useState(0);
  const [broken, setBroken] = useState<Record<string, boolean>>({});

  const list = useMemo(() => {
    const remote = Array.isArray(config.backdrops) ? config.backdrops : [];
    const usable = remote
      .filter((h): h is { name?: string; image: string; position?: string } =>
        Boolean(h && typeof h.image === "string" && h.image.startsWith("https://")))
      .filter((h) => !broken[h.image])
      .map((h) => ({
        name: String(h.name || h.image),
        backdrop: h.image,
        position: typeof h.position === "string" ? h.position : "center",
      }));
    if (usable.length) return usable;
    return hosts && hosts.length ? hosts : DEFAULT_HOSTS;
  }, [config.backdrops, hosts, broken]);

  const every = Math.max(
    5,
    interval ?? (Number(config.backdrop_interval) || DEFAULT_INTERVAL),
  );

  useEffect(() => {
    if (list.length < 2) return;
    setActive((i) => i % list.length);
    const id = setInterval(() => setActive((i) => (i + 1) % list.length), every * 1000);
    return () => clearInterval(id);
  }, [list.length, every]);

  useEffect(() => {
    for (const host of list) {
      const probe = new Image();
      probe.onerror = () => setBroken((was) => ({ ...was, [host.backdrop]: true }));
      probe.src = host.backdrop;
    }
  }, [list]);

  return (
    <div
      aria-hidden="true"
      className="absolute inset-0 overflow-hidden pointer-events-none"
    >
      {list.map((host, i) => (
        <div
          key={host.name}
          className="absolute inset-0 transition-opacity duration-[1400ms] ease-[cubic-bezier(0.22,1,0.36,1)]"
          style={{ opacity: i === active ? 1 : 0 }}
        >
          {/* Подложка: та же картинка, увеличенная и размытая. Насыщенность
              поднята — без неё размытие выглядит грязно-серым.
              The wash: the same picture, enlarged and blurred. Saturation is
              raised — without it the blur reads as dirty grey. */}
          <div
            className="absolute animate-[nb-drift_20s_ease-in-out_infinite_alternate]"
            style={{
              inset: "-12%",
              backgroundImage: `url('${host.backdrop}')`,
              backgroundSize: "cover",
              backgroundPosition: host.position,
              filter: "blur(64px) saturate(150%)",
              transform: "scale(1.15)",
            }}
          />
          {/* Чёткий артворк. Слева растворяется в подложке, чтобы граница
              картинки не читалась как шов.
              The crisp artwork. It dissolves into the wash on the left so its
              edge does not read as a seam. */}
          <div
            className="absolute inset-0"
            style={{
              backgroundImage: `url('${host.backdrop}')`,
              backgroundSize: "cover",
              backgroundPosition: host.position,
              backgroundRepeat: "no-repeat",
              maskImage:
                "linear-gradient(to right, transparent 0%, rgba(0,0,0,.35) 22%, #000 52%)",
              WebkitMaskImage:
                "linear-gradient(to right, transparent 0%, rgba(0,0,0,.35) 22%, #000 52%)",
            }}
          />
        </div>
      ))}

      {/* Защитные затемнения: слева под меню и новостями, снизу под панелью
          запуска. Градиенты здесь работают, а не украшают.
          Protection scrims: on the left under the menu and the news, at the
          bottom under the launch dock. The gradients work here, not decorate. */}
      <div
        className="absolute inset-0"
        style={{
          background:
            "linear-gradient(to right, rgba(9,10,15,.94) 0%, rgba(9,10,15,.80) 34%, rgba(9,10,15,.30) 62%, rgba(9,10,15,.10) 100%)",
        }}
      />
      <div
        className="absolute inset-x-0 bottom-0 h-1/3"
        style={{
          background:
            "linear-gradient(to top, rgba(9,10,15,.72), rgba(9,10,15,0))",
        }}
      />
    </div>
  );
};

export default VtuberBackdrop;
