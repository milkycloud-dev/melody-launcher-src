import { useEffect, useMemo, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Icon, SectionLabel } from "../../design/ds";
import { Portal } from "../Portal";
import { useLive } from "../../context/LiveContext";
import { uiText, useUiText } from "../../context/UiTextContext";
import { readSidebarSections, readTop, readTopChip, type TopChip } from "../../live/schema";

type TimeRow = { name: string; seconds: number };
type KillRow = { name: string; kills: number };
export type Top = {
  yesterdayDay: string;
  yesterday: TimeRow[];
  allTime: TimeRow[];
  kills: KillRow[];
};

const NICK = /^[A-Za-z0-9_]{2,16}$/;

function rows<T extends { name: string }>(value: unknown, field: string, exclude: Set<string>, limit: number): T[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((r): r is T => {
      if (!r || typeof r !== "object") return false;
      const row = r as Record<string, unknown>;
      return (
        typeof row.name === "string" &&
        NICK.test(row.name) &&
        typeof row[field] === "number" &&
        !exclude.has(row.name.toLowerCase())
      );
    })
    .slice(0, limit);
}

export function parseTop(value: unknown, excludeList: string[] = []): Top | null {
  if (!value || typeof value !== "object") return null;
  const v = value as Record<string, any>;
  const exclude = new Set(excludeList.map((n) => n.toLowerCase()));
  const y = v.yesterday && typeof v.yesterday === "object" ? v.yesterday : {};
  const yesterdaySource = Array.isArray(y.time_top) ? y.time_top : y.time ? [y.time] : [];
  return {
    yesterdayDay: typeof y.day === "string" ? y.day : "",
    yesterday: rows<TimeRow>(yesterdaySource, "seconds", exclude, 3),
    allTime: rows<TimeRow>(v.time?.all, "seconds", exclude, 5),
    kills: rows<KillRow>(v.kills?.all, "kills", exclude, 3),
  };
}

export function humanTime(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  const d = Math.floor(s / 86400);
  const h = Math.floor((s % 86400) / 3600);
  const m = Math.floor((s % 3600) / 60);
  if (d) return uiText("time.days_hours", "{d} д {h} ч", { d, h });
  if (h) return uiText("time.hours_minutes", "{h} ч {m} мин", { h, m });
  return uiText("time.minutes", "{m} мин", { m });
}

function shortDay(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  return m ? `${m[3]}.${m[2]}` : iso;
}

function Head({ name, size, border }: { name: string; size: number; border?: string }) {
  const [broken, setBroken] = useState(false);
  if (broken) {
    return <span className="shrink-0 bg-white/10" style={{ width: size, height: size, border }} />;
  }
  return (
    <img
      src={`https://minotar.net/helm/${encodeURIComponent(name)}/${Math.max(16, size * 2)}.png`}
      alt=""
      width={size}
      height={size}
      onError={() => setBroken(true)}
      className="shrink-0"
      style={{ imageRendering: "pixelated", borderRadius: 0, border }}
    />
  );
}

function Row({ place, name, value }: { place: number; name: string; value: string }) {
  return (
    <li className="flex items-center gap-2.5 text-[13px] py-1">
      <span className="w-4 text-right text-gray-500 tabular-nums">{place}</span>
      <Head name={name} size={20} />
      <span className="flex-1 min-w-0 truncate text-white">{name}</span>
      <span className="text-gray-300 tabular-nums">{value}</span>
    </li>
  );
}

function Heading({ children }: { children: string }) {
  return (
    <div className="text-[11px] font-semibold uppercase tracking-[.1em] text-gray-400 mt-1">{children}</div>
  );
}

function TopModal({ top, onClose }: { top: Top; onClose: () => void }) {
  const { t } = useUiText();
  const [first, ...rest] = top.yesterday;
  return (
    <Portal>
      <div
        className="fixed inset-0 z-[2000] flex items-center justify-center bg-black/75 backdrop-blur-md p-6"
        onClick={(e) => e.target === e.currentTarget && onClose()}
      >
        <div
          role="dialog"
          aria-modal="true"
          className="w-[30rem] max-w-full max-h-full overflow-y-auto rounded-3xl p-6 flex flex-col gap-3"
          style={{
            background: "var(--glass-tint-strong)",
            backdropFilter: "var(--glass-blur-thick)",
            WebkitBackdropFilter: "var(--glass-blur-thick)",
            border: "1px solid var(--glass-hairline-strong)",
            boxShadow: "var(--glass-shadow-window)",
          }}
        >
          <div className="flex items-center justify-between">
            <Heading>{`${t("top.day", "Топ за сутки")} · ${shortDay(top.yesterdayDay)}`}</Heading>
            <button
              onClick={onClose}
              className="w-8 h-8 grid place-items-center rounded-xl text-gray-400 hover:text-white hover:bg-white/10 cursor-pointer"
              title={t("common.close", "Закрыть")}
            >
              <Icon name="x" size={16} />
            </button>
          </div>

          {first ? (
            <div className="nb-gold-card flex items-center gap-4 rounded-2xl px-4 py-3">
              <span className="text-amber-300">
                <Icon name="crown" size={26} />
              </span>
              <Head name={first.name} size={56} />
              <div className="min-w-0">
                <div className="nb-gold-text text-xl font-bold truncate">{first.name}</div>
                <div className="text-[13px] text-amber-100/80">
                  {t("top.played", "в игре")} {humanTime(first.seconds)}
                </div>
              </div>
            </div>
          ) : (
            <div className="text-[13px] text-gray-400">{t("top.emptyDay", "Вчера на сервере никто не играл")}</div>
          )}
          {rest.length ? (
            <ol>
              {rest.map((r, i) => (
                <Row key={r.name} place={i + 2} name={r.name} value={humanTime(r.seconds)} />
              ))}
            </ol>
          ) : null}

          <Heading>{t("top.allTime", "Топ за всё время")}</Heading>
          <ol>
            {top.allTime.map((r, i) => (
              <Row key={r.name} place={i + 1} name={r.name} value={humanTime(r.seconds)} />
            ))}
          </ol>

          <Heading>{t("top.kills", "Больше всех монстров")}</Heading>
          <ol>
            {top.kills.map((r, i) => (
              <Row key={r.name} place={i + 1} name={r.name} value={String(r.kills)} />
            ))}
          </ol>
        </div>
      </div>
    </Portal>
  );
}

const GOLD = {
  border: "rgba(252, 211, 77, .55)",
  background: "linear-gradient(135deg, rgba(120, 82, 12, .42), rgba(52, 36, 8, .55))",
  text: "#fbbf24",
  shine: "#fffbeb",
  glow: "#fbbf24",
};

export function ChampionChip({
  name,
  title,
  compact,
  chip,
  onClick,
}: {
  name: string;
  title: string;
  compact: boolean;
  chip: TopChip;
  onClick: () => void;
}) {
  const [hover, setHover] = useState(false);
  const gold = !chip.streamerStyle;
  const borderColor = chip.border || (gold ? GOLD.border : "var(--border-subtle)");
  const border = chip.border === "none" ? "none" : `1px solid ${borderColor}`;
  const background =
    chip.background || (gold ? GOLD.background : hover ? "var(--veil-black-30)" : "var(--veil-black-20)");
  const textColor = chip.text || (gold ? GOLD.text : "var(--text-strong)");
  const vars = {
    "--nb-shine-base": textColor,
    "--nb-shine-peak": chip.shineColor || (gold ? GOLD.shine : "#ffffff"),
    "--nb-glow-color": chip.glowColor || (gold ? GOLD.glow : "#ffffff"),
  } as CSSProperties;
  const brighten = hover && (gold || chip.background) ? "brightness(1.12)" : undefined;
  const crown = (size: number) => (
    <span className="text-amber-300" style={{ flexShrink: 0, display: "inline-flex" }}>
      <Icon name="crown" size={size} />
    </span>
  );

  if (compact) {
    const headBorder =
      chip.border === "none" ? undefined : `2px solid ${chip.border || (gold ? GOLD.border : "rgba(255,255,255,.14)")}`;
    return (
      <button
        type="button"
        onClick={onClick}
        title={title}
        className={`relative w-9 h-9 mx-auto shrink-0 grid place-items-center cursor-pointer ${chip.glow ? "nb-glow" : ""}`}
        style={{
          ...vars,
          borderRadius: chip.head ? 0 : 10,
          background: chip.head ? undefined : background,
          border: chip.head ? undefined : border,
        }}
      >
        {chip.head ? (
          <Head name={name} size={36} border={headBorder} />
        ) : chip.crown ? (
          crown(16)
        ) : (
          <span style={{ font: "var(--type-label)", color: textColor }}>{name.slice(0, 1)}</span>
        )}
        {chip.head && chip.crown ? (
          <span className="absolute -bottom-1 -right-1 text-amber-300 drop-shadow">
            <Icon name="crown" size={12} />
          </span>
        ) : null}
      </button>
    );
  }

  return (
    <button
      type="button"
      onClick={onClick}
      title={title}
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      className={chip.glow ? "nb-glow" : undefined}
      style={{
        ...vars,
        display: "flex",
        alignItems: "center",
        gap: "var(--space-3)",
        width: "100%",
        minWidth: 0,
        minHeight: 34,
        boxSizing: "border-box",
        padding: chip.head ? "6px 10px 6px 6px" : "6px 12px",
        borderRadius: gold ? 12 : "var(--radius-pill)",
        border,
        background,
        overflow: "hidden",
        cursor: "pointer",
        filter: brighten,
        transition: "all var(--dur-base) var(--ease-out)",
      }}
    >
      {chip.head ? <Head name={name} size={20} /> : null}
      <span
        className={chip.shine ? "nb-shine-text" : undefined}
        style={{
          font: "var(--type-label)",
          fontWeight: gold ? 700 : undefined,
          color: chip.shine ? undefined : textColor,
          flex: 1,
          minWidth: 0,
          textAlign: "left",
          overflow: "hidden",
          textOverflow: "ellipsis",
          whiteSpace: "nowrap",
        }}
      >
        {name}
      </span>
      {chip.crown ? crown(13) : null}
    </button>
  );
}

export default function TopSidebar({ compact }: { compact: boolean }) {
  const live = useLive();
  const { t } = useUiText();
  const cfg = readTop(live);
  const chip = readTopChip(live);
  const sectionOn = readSidebarSections(live).top;
  const [raw, setRaw] = useState<unknown>(null);
  const [open, setOpen] = useState(false);
  const mirrorsKey = cfg.mirrors.join("|");
  const excludeKey = cfg.exclude.join("|");

  useEffect(() => {
    if (!cfg.enabled || !sectionOn) return;
    let alive = true;
    const load = () =>
      invoke("fetch_top", { mirrors: cfg.mirrors })
        .then((v) => {
          if (alive) setRaw(v);
        })
        .catch(() => {});
    load();
    const id = window.setInterval(load, cfg.refresh * 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [cfg.enabled, sectionOn, cfg.refresh, mirrorsKey]);

  const top = useMemo(() => parseTop(raw, cfg.exclude), [raw, excludeKey]);
  const champion = top?.yesterday[0];
  if (!cfg.enabled || !sectionOn || !top || !champion) return null;
  const title = `${t("sidebar.top", "Топ-игрок за вчера")}: ${champion.name}`;

  return (
    <section className={compact ? "flex flex-col gap-2.5 items-center" : "flex flex-col gap-2"}>
      {compact ? null : <SectionLabel>{t("sidebar.top", "Топ-игрок за вчера")}</SectionLabel>}
      <ChampionChip name={champion.name} title={title} compact={compact} chip={chip} onClick={() => setOpen(true)} />
      {open && top ? <TopModal top={top} onClose={() => setOpen(false)} /> : null}
    </section>
  );
}
