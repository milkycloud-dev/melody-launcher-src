// =============================================================================
// Фон окна: ведущие / Window backdrop: the hosts
// =============================================================================
//
// Плоский скриншот игры на фоне заменён на артворки ведущих. На каждого
// приходится два слоя: размытая подложка, растянутая за края и медленно
// плывущая, и поверх неё чёткая картинка, левый край которой растворяется в
// подложке. Иначе прямоугольник артворка резал бы окно пополам.
//
// Картинки берутся только из live.json (раздел backdrops), встроенных нет.
// Каждая появляется, когда загрузилась, и они плавно сменяют друг друга.
//
// Затемнение слева нужно для защиты, а не для красоты: под ним лежат боковое меню и
// новости, и без него текст читался бы поверх светлой части картинки.
//
// The flat game screenshot behind the window is replaced by host artwork. Each
// host gets two layers: a blurred wash stretched past the edges and drifting
// slowly, and the crisp artwork on top whose left edge dissolves into that wash.
// Otherwise the rectangle of the artwork would cut the window in half.
//
// Pictures come only from live.json (the backdrops section); none are built in.
// Each fades in once loaded, and they cross-fade into one another.
//
// The scrim on the left is protection rather than decoration: the sidebar and
// the news live under it, and without it the text would sit on the bright part
// of the picture.
// =============================================================================

import { useEffect, useMemo, useState } from "react";
import { useLive } from "../../context/LiveContext";
import { readBackdrops } from "../../live/schema";

export type Host = {
  name: string;
  backdrop: string;
  /// Куда смещать кадрирование: у Минечки персонаж справа, у Мелоди по центру.
  /// Where to bias the crop: Minechka's character sits right, Melody's centred.
  position: string;
};


const DEFAULT_INTERVAL = 30;

type Props = {
  hosts?: Host[];
  /// Секунды между сменой ведущих.
  /// Seconds between host changes.
  interval?: number;
};

const VtuberBackdrop = ({ hosts, interval }: Props) => {
  const live = useLive();
  const remote = useMemo(() => readBackdrops(live), [live]);
  const [active, setActive] = useState(0);
  const [broken, setBroken] = useState<Record<string, boolean>>({});
  const [loaded, setLoaded] = useState<Record<string, boolean>>({});

  const list = useMemo(() => {
    const usable = remote.list
      .filter((h) => !broken[h.image])
      .map((h) => ({ name: h.name, backdrop: h.image, position: h.position }));
    if (usable.length) return usable;
    return hosts ?? [];
  }, [remote, hosts, broken]);

  const every = Math.max(5, interval ?? (live ? remote.interval : DEFAULT_INTERVAL));

  useEffect(() => {
    if (list.length < 2) return;
    setActive((i) => i % list.length);
    const step = () =>
      setActive((i) => {
        if (!remote.shuffle) return (i + 1) % list.length;
        const next = Math.floor(Math.random() * (list.length - 1));
        return next >= i ? next + 1 : next;
      });
    const id = setInterval(step, every * 1000);
    return () => clearInterval(id);
  }, [list.length, every, remote.shuffle]);

  useEffect(() => {
    for (const host of list) {
      const probe = new Image();
      probe.onload = () => setLoaded((was) => ({ ...was, [host.backdrop]: true }));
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
          style={{ opacity: i === active && loaded[host.backdrop] ? 1 : 0 }}
        >
          {/* Подложка: та же картинка, увеличенная и размытая. Насыщенность
              поднята: без неё размытие выглядит грязно-серым.
              The wash: the same picture, enlarged and blurred. Saturation is
              raised: without it the blur reads as dirty grey. */}
          <div
            className="absolute animate-[nb-drift_20s_ease-in-out_infinite_alternate]"
            data-wash=""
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
