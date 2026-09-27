export type Live = Record<string, unknown>;

export type SpriteSpec = { enabled: boolean; sprite: string; count: number };
export type NavEntryConfig = {
  id: string;
  label?: string;
  icon?: string;
  url?: string;
  page?: string;
  visible: boolean;
};
export type HostConfig = { login: string; name: string; avatar: string; url: string };
export type BackdropConfig = { name: string; image: string; position: string };
export type ShopMode = "external" | "embed";
export type Banner = { text: string; color: string; url: string };

export const BUILTIN_SPRITES: Record<string, string> = {
  pumpkin: "/images/decor/pumpkin.png",
};

export const BUILTIN_NAV = ["news", "shop", "rules", "settings", "changelog"] as const;
export const BUILTIN_COMMUNITY = ["site", "discord", "telegram"] as const;
export const DOCK_ITEMS = ["nickname", "status"] as const;
export const SETTINGS_ITEMS = [
  "fullscreen",
  "extra",
  "maintenance",
  "verify",
  "reset",
  "shortcut",
  "folder",
  "memory",
  "resolution",
  "crash_reports",
  "whitelist",
] as const;

export const DEFAULT_HOSTS: HostConfig[] = [
  {
    login: "meowlody_note",
    name: "meowlody_note",
    avatar: "/images/meowlody_note_icon.png",
    url: "https://twitch.tv/meowlody_note",
  },
  {
    login: "cinaminnie",
    name: "cinaminnie",
    avatar: "/images/cinaminnie_icon.png",
    url: "https://twitch.tv/cinaminnie",
  },
];

function obj(value: unknown): Record<string, unknown> | null {
  return value && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

function str(value: unknown, max = 200): string | null {
  return typeof value === "string" && value.trim() && value.length <= max ? value.trim() : null;
}

export function isHttpsUrl(value: unknown): value is string {
  if (typeof value !== "string" || value.length > 500) return false;
  try {
    return new URL(value).protocol === "https:";
  } catch {
    return false;
  }
}

function localOrHttps(value: unknown): string | null {
  if (isHttpsUrl(value)) return value;
  if (typeof value === "string" && /^\/images\/[a-z0-9_\-/]+\.(png|jpg|jpeg|webp|gif)$/i.test(value)) {
    return value;
  }
  return null;
}

function clampInt(value: unknown, min: number, max: number, fallback: number): number {
  const n = Number(value);
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, Math.round(n)));
}

export function section(live: Live | null, key: string): Record<string, unknown> {
  return obj(live?.[key]) ?? {};
}

export function spriteUrl(spec: string): string {
  if (BUILTIN_SPRITES[spec]) return BUILTIN_SPRITES[spec];
  if (isHttpsUrl(spec)) return spec;
  return BUILTIN_SPRITES.pumpkin;
}

const DECOR_DEFAULTS: Record<string, SpriteSpec> = {
  splash: { enabled: false, sprite: "pumpkin", count: 26 },
  play_button: { enabled: false, sprite: "pumpkin", count: 4 },
  click_burst: { enabled: false, sprite: "pumpkin", count: 60 },
};

const DECOR_LIMITS: Record<string, number> = { splash: 80, play_button: 8, click_burst: 150 };

export function readDecor(live: Live | null, key: keyof typeof DECOR_DEFAULTS & string): SpriteSpec {
  const base = DECOR_DEFAULTS[key];
  const raw = obj(section(live, "decor")[key]);
  if (!raw) return base;
  const sprite = str(raw.sprite, 500);
  return {
    enabled: raw.enabled === undefined ? base.enabled : raw.enabled === true,
    sprite: sprite && (BUILTIN_SPRITES[sprite] || isHttpsUrl(sprite)) ? sprite : base.sprite,
    count: clampInt(raw.count, 0, DECOR_LIMITS[key], base.count),
  };
}

const THEME_NAME = /^--[a-z0-9][a-z0-9-]{1,47}$/;
const THEME_VALUE = /^[#a-zA-Z0-9(),.%\s/-]{1,160}$/;

export function readTheme(live: Live | null): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [name, value] of Object.entries(section(live, "theme"))) {
    if (!THEME_NAME.test(name) || typeof value !== "string") continue;
    const v = value.trim();
    if (!THEME_VALUE.test(v) || /url|expression|image|attr|var\(/i.test(v)) continue;
    out[name] = v;
  }
  return out;
}

export function readSidebar(live: Live | null): NavEntryConfig[] {
  const raw = section(live, "layout").sidebar;
  const seen = new Set<string>();
  const out: NavEntryConfig[] = [];
  if (Array.isArray(raw)) {
    for (const item of raw) {
      const o = obj(item);
      const id = str(o?.id, 40);
      if (!o || !id || seen.has(id)) continue;
      const builtin = (BUILTIN_NAV as readonly string[]).includes(id);
      const url = isHttpsUrl(o.url) ? o.url : undefined;
      const page = !builtin && typeof o.page === "string" && /^[a-z0-9_-]{1,40}$/i.test(o.page) ? o.page : undefined;
      if (!builtin && !url && !page) continue;
      seen.add(id);
      out.push({
        id,
        label: str(o.label, 40) ?? undefined,
        icon: str(o.icon, 40) ?? undefined,
        url: builtin || page ? undefined : url,
        page,
        visible: id === "settings" || o.visible !== false,
      });
    }
  }
  BUILTIN_NAV.forEach((id, index) => {
    if (seen.has(id)) return;
    const positions = (ids: readonly string[]) =>
      ids.map((other) => out.findIndex((entry) => entry.id === other)).filter((at) => at >= 0);
    const before = positions(BUILTIN_NAV.slice(0, index));
    const after = positions(BUILTIN_NAV.slice(index + 1));
    const at = before.length ? Math.max(...before) + 1 : after.length ? Math.min(...after) : out.length;
    out.splice(at, 0, { id, visible: true });
    seen.add(id);
  });
  return out;
}

function orderedIds(raw: unknown, known: readonly string[]): { id: string; visible: boolean }[] {
  const seen = new Set<string>();
  const out: { id: string; visible: boolean }[] = [];
  if (Array.isArray(raw)) {
    for (const item of raw) {
      const o = obj(item);
      const id = typeof item === "string" ? item : str(o?.id, 40);
      if (!id || !known.includes(id) || seen.has(id)) continue;
      seen.add(id);
      out.push({ id, visible: o ? o.visible !== false : true });
    }
  }
  for (const id of known) if (!seen.has(id)) out.push({ id, visible: true });
  return out;
}

export function readCommunity(live: Live | null) {
  return orderedIds(section(live, "layout").community, BUILTIN_COMMUNITY);
}

export type Timings = {
  liveRefreshMin: number;
  streamCheckSec: number;
  serverStatusSec: number;
  newsRefreshSec: number;
  newsSlideSec: number;
  banRecheckSec: number;
  updatedToastSec: number;
};

export function readTimings(live: Live | null): Timings {
  const raw = section(live, "timings");
  return {
    liveRefreshMin: clampInt(raw.live_refresh_min, 2, 240, 10),
    streamCheckSec: clampInt(raw.stream_check_sec, 30, 3600, 120),
    serverStatusSec: clampInt(raw.server_status_sec, 10, 600, 30),
    newsRefreshSec: clampInt(raw.news_refresh_sec, 15, 3600, 60),
    newsSlideSec: clampInt(raw.news_slide_sec, 3, 120, 7),
    banRecheckSec: clampInt(raw.ban_recheck_sec, 15, 3600, 60),
    updatedToastSec: clampInt(raw.updated_toast_sec, 3, 60, 8),
  };
}

export type StateColors = { background: string; border: string; text: string; glow: string };

export type PlayButtonLook = {
  pulse: boolean;
  accent: string;
  idle: StateColors;
  launched: StateColors;
  banned: StateColors;
  disabled: StateColors;
  progress: string;
  hint: { normal: string; launched: string; banned: string };
  status: { online: string; maintenance: string; offline: string; checking: string };
};

function stateColors(value: unknown): StateColors {
  const raw = obj(value) ?? {};
  return {
    background: chipColor(raw.background),
    border: chipColor(raw.border),
    text: chipColor(raw.text),
    glow: chipColor(raw.glow),
  };
}

export function colorTriplet(value: string): string {
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(value.trim());
  if (hex) {
    const h = hex[1].length === 3 ? hex[1].split("").map((c) => c + c).join("") : hex[1];
    return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).join(", ");
  }
  const rgb = /^rgba?\(\s*(\d{1,3})\s*,\s*(\d{1,3})\s*,\s*(\d{1,3})/i.exec(value.trim());
  return rgb ? `${rgb[1]}, ${rgb[2]}, ${rgb[3]}` : "";
}

export function readPlayButton(live: Live | null): PlayButtonLook {
  const raw = obj(section(live, "colors").play_button) ?? {};
  const hint = obj(raw.hint) ?? {};
  const status = obj(section(live, "colors").status) ?? {};
  return {
    pulse: raw.pulse !== false,
    accent: colorTriplet(chipColor(raw.accent)),
    idle: stateColors(raw.idle),
    launched: stateColors(raw.launched),
    banned: stateColors(raw.banned),
    disabled: stateColors(raw.disabled),
    progress: chipColor(raw.progress),
    hint: { normal: chipColor(hint.normal), launched: chipColor(hint.launched), banned: chipColor(hint.banned) },
    status: {
      online: chipColor(status.online),
      maintenance: chipColor(status.maintenance),
      offline: chipColor(status.offline),
      checking: chipColor(status.checking),
    },
  };
}

export type NickRules = { min: number; max: number; chars: string };

export const DEFAULT_NICK_RULES: NickRules = { min: 3, max: 16, chars: "A-Za-z0-9_" };

export type LaunchSettings = {
  blocked: boolean;
  allowNicks: string[];
  emergencyStart: boolean;
  nick: NickRules;
  blocksNick: (nick: string) => boolean;
};

export function readLaunch(live: Live | null, now = Date.now()): LaunchSettings {
  const raw = section(live, "launch");
  const until = typeof raw.block_until === "string" ? Date.parse(raw.block_until) : NaN;
  const blocked = raw.blocked === true && (!Number.isFinite(until) || now < until);
  const allowNicks = Array.isArray(raw.allow_nicks)
    ? raw.allow_nicks.filter((n): n is string => typeof n === "string" && n.trim().length > 0)
    : [];
  const min = clampInt(raw.nick_min, 1, 16, DEFAULT_NICK_RULES.min);
  const max = clampInt(raw.nick_max, min, 32, Math.max(min, DEFAULT_NICK_RULES.max));
  const chars =
    typeof raw.nick_chars === "string" && /^[A-Za-z0-9_-]{1,40}$/.test(raw.nick_chars)
      ? raw.nick_chars
      : DEFAULT_NICK_RULES.chars;
  return {
    blocked,
    allowNicks,
    emergencyStart: raw.emergency_start === true,
    nick: { min, max, chars },
    blocksNick: (nick: string) =>
      blocked && !allowNicks.some((n) => n.toLowerCase() === nick.trim().toLowerCase()),
  };
}

export type MemoryUi = {
  steps: number[];
  secretSteps: number[];
  marks: number[];
  secretMarks: number[];
  secretClicks: number;
  criticalBelow: number;
  recommendedGb: number;
};

const MEMORY_STEPS = [4096, 4608, 5120, 5632, 6144, 6656, 7168, 7680, 8192, 9216, 10240, 11264, 12288];

function mbList(value: unknown, fallback: number[]): number[] {
  if (!Array.isArray(value)) return fallback;
  const list = value
    .filter((v): v is number => typeof v === "number" && Number.isInteger(v) && v >= 1024 && v <= 65536)
    .sort((a, b) => a - b)
    .filter((v, i, all) => all.indexOf(v) === i)
    .slice(0, 40);
  return list.length >= 2 ? list : fallback;
}

export function readMemoryUi(live: Live | null): MemoryUi {
  const raw = section(live, "memory");
  const steps = mbList(raw.steps, MEMORY_STEPS);
  const secretSteps = mbList(raw.secret_steps, [3584, ...MEMORY_STEPS]);
  const onSteps = (list: number[], all: number[]) => list.filter((v) => all.includes(v));
  const marks = onSteps(mbList(raw.marks, [4096, 5120, 6144, 8192, 12288]), steps);
  const secretMarks = onSteps(mbList(raw.secret_marks, [3584, 4096, 5120, 6144, 8192, 12288]), secretSteps);
  return {
    steps,
    secretSteps,
    marks: marks.length ? marks : [steps[0], steps[steps.length - 1]],
    secretMarks: secretMarks.length ? secretMarks : [secretSteps[0], secretSteps[secretSteps.length - 1]],
    secretClicks: clampInt(raw.secret_clicks, 0, 50, 8),
    criticalBelow: clampInt(raw.critical_below_mb, 0, 65536, 5120),
    recommendedGb: clampInt(raw.recommended_gb, 1, 64, 5),
  };
}

export type Announcement = {
  id: string;
  title: string;
  text: string;
  level: "info" | "warning" | "critical";
  everyStart: boolean;
  button: string;
  url: string;
  urlLabel: string;
};

export function readAnnouncements(live: Live | null, nick: string, now = Date.now()): Announcement[] {
  const raw = live?.announcements;
  if (!Array.isArray(raw)) return [];
  const me = nick.trim().toLowerCase();
  const out: Announcement[] = [];
  for (const item of raw) {
    const o = obj(item);
    const id = str(o?.id, 60);
    const text = str(o?.text, 2000);
    if (!o || !id || !text || o.enabled === false) continue;
    const until = typeof o.until === "string" ? Date.parse(o.until) : NaN;
    if (Number.isFinite(until) && now > until) continue;
    const from = typeof o.from === "string" ? Date.parse(o.from) : NaN;
    if (Number.isFinite(from) && now < from) continue;
    const players = Array.isArray(o.players)
      ? o.players.filter((n): n is string => typeof n === "string" && n.trim().length > 0).map((n) => n.trim().toLowerCase())
      : [];
    if (players.length && !players.includes(me)) continue;
    const level = o.level === "warning" || o.level === "critical" ? o.level : "info";
    out.push({
      id,
      title: str(o.title, 120) ?? "",
      text,
      level,
      everyStart: o.every_start !== false,
      button: str(o.button, 40) ?? "",
      url: isHttpsUrl(o.url) ? o.url : "",
      urlLabel: str(o.url_label, 40) ?? "",
    });
  }
  return out.slice(0, 10);
}

export type ShowFlags = {
  offlineNotice: boolean;
  updatedToast: boolean;
  accessNotice: boolean;
  anticheatModal: boolean;
  kickModal: boolean;
  banModal: boolean;
  crashDialog: boolean;
};

export function readShow(live: Live | null): ShowFlags {
  const raw = obj(section(live, "features").show) ?? {};
  const on = (key: string) => raw[key] !== false;
  return {
    offlineNotice: on("offline_notice"),
    updatedToast: on("updated_toast"),
    accessNotice: on("access_notice"),
    anticheatModal: on("anticheat_modal"),
    kickModal: on("kick_modal"),
    banModal: on("ban_modal"),
    crashDialog: on("crash_dialog"),
  };
}

export function readEffects(live: Live | null): { animations: boolean; blur: boolean } {
  const raw = section(live, "features");
  return { animations: raw.animations !== false, blur: raw.blur !== false };
}

export type PageBlock = { type: "heading" | "text" | "link"; text: string; url: string };
export type CustomPage = { id: string; title: string; blocks: PageBlock[] };

export function readPages(live: Live | null): Record<string, CustomPage> {
  const raw = live?.pages;
  const out: Record<string, CustomPage> = {};
  if (!Array.isArray(raw)) return out;
  for (const item of raw.slice(0, 20)) {
    const o = obj(item);
    const id = str(o?.id, 40);
    if (!o || !id || !/^[a-z0-9_-]+$/i.test(id)) continue;
    const blocks: PageBlock[] = [];
    for (const b of Array.isArray(o.blocks) ? o.blocks.slice(0, 100) : []) {
      const bo = obj(b);
      const text = str(bo?.text, 4000);
      if (!bo || !text) continue;
      const type = bo.type === "heading" || bo.type === "link" ? bo.type : "text";
      const url = isHttpsUrl(bo.url) ? bo.url : "";
      if (type === "link" && !url) continue;
      blocks.push({ type, text, url });
    }
    out[id] = { id, title: str(o.title, 120) ?? id, blocks };
  }
  return out;
}

export type LayoutFlags = {
  logo: boolean;
  title: boolean;
  collapse: boolean;
  newsToggle: boolean;
  editorButton: boolean;
  dockHint: boolean;
};

export function readLayoutFlags(live: Live | null): LayoutFlags {
  const raw = section(live, "layout");
  const header = obj(raw.header) ?? {};
  return {
    logo: header.logo !== false,
    title: header.title !== false,
    collapse: header.collapse !== false,
    newsToggle: raw.news_toggle !== false,
    editorButton: raw.editor_button !== false,
    dockHint: raw.dock_hint !== false,
  };
}

export type VersionPlace = "header" | "changelog" | "hidden";

export function readVersionPlace(live: Live | null): VersionPlace {
  const raw = section(live, "layout").version;
  return raw === "changelog" || raw === "hidden" ? raw : "header";
}

export function readDock(live: Live | null) {
  return orderedIds(section(live, "layout").dock, DOCK_ITEMS);
}

export function readHiddenSettings(live: Live | null): Set<string> {
  const raw = section(live, "layout").settings_hidden;
  return new Set(
    Array.isArray(raw)
      ? raw.filter((v): v is string => typeof v === "string" && (SETTINGS_ITEMS as readonly string[]).includes(v))
      : [],
  );
}

export function readSidebarSections(live: Live | null): {
  vtubers: boolean;
  top: boolean;
  community: boolean;
} {
  const raw = obj(section(live, "layout").sidebar_sections) ?? {};
  return {
    vtubers: raw.vtubers !== false && raw.streamers !== false,
    top: raw.top !== false,
    community: raw.community !== false,
  };
}

export function readHosts(live: Live | null): HostConfig[] {
  const raw = section(live, "features").hosts;
  if (!Array.isArray(raw)) return DEFAULT_HOSTS;
  const out: HostConfig[] = [];
  for (const item of raw) {
    const o = obj(item);
    const login = str(o?.login, 40);
    if (!o || !login || !/^[a-z0-9_]{3,25}$/i.test(login) || o.visible === false) continue;
    out.push({
      login: login.toLowerCase(),
      name: str(o.name, 40) ?? login,
      avatar: localOrHttps(o.avatar) ?? "/images/notebuns_icon_64.png",
      url: isHttpsUrl(o.url) ? o.url : `https://twitch.tv/${login.toLowerCase()}`,
    });
  }
  return out.slice(0, 12);
}

export function readBackdrops(live: Live | null): {
  list: BackdropConfig[];
  interval: number;
  shuffle: boolean;
} {
  const settings = section(live, "settings");
  const raw = live?.backdrops;
  const list: BackdropConfig[] = [];
  if (Array.isArray(raw)) {
    for (const item of raw) {
      const o = obj(item);
      if (!o || !isHttpsUrl(o.image)) continue;
      list.push({
        name: str(o.name, 60) ?? o.image,
        image: o.image,
        position: str(o.position, 40) ?? "center",
      });
    }
  }
  return {
    list: list.slice(0, 20),
    interval: clampInt(settings.backdrop_interval, 5, 3600, 30),
    shuffle: settings.backdrop_shuffle === true,
  };
}

export function readShopMode(live: Live | null): ShopMode {
  return section(live, "features").shop_mode === "embed" ? "embed" : "external";
}

export function readTop(live: Live | null): {
  enabled: boolean;
  mirrors: string[];
  refresh: number;
  exclude: string[];
} {
  const features = section(live, "features");
  const mirrors = section(live, "mirrors").top;
  const exclude = features.top_exclude;
  return {
    enabled: features.top !== false,
    mirrors: Array.isArray(mirrors) ? mirrors.filter(isHttpsUrl) : [],
    refresh: clampInt(features.top_refresh, 60, 3600, 300),
    exclude: Array.isArray(exclude)
      ? exclude.filter((n): n is string => typeof n === "string" && /^[A-Za-z0-9_]{2,16}$/.test(n))
      : [],
  };
}

export type TopChip = {
  streamerStyle: boolean;
  head: boolean;
  crown: boolean;
  border: string;
  background: string;
  text: string;
  shine: boolean;
  shineColor: string;
  glow: boolean;
  glowColor: string;
};

const CHIP_COLOR =
  /^(#[0-9a-f]{3,8}|rgba?\(\s*\d{1,3}\s*,\s*\d{1,3}\s*,\s*\d{1,3}\s*(,\s*(0|1|0?\.\d+)\s*)?\))$/i;

function chipColor(value: unknown, allowNone = false): string {
  if (typeof value !== "string") return "";
  const v = value.trim();
  if (allowNone && v === "none") return v;
  return CHIP_COLOR.test(v) ? v : "";
}

export function readTopChip(live: Live | null): TopChip {
  const raw = obj(section(live, "features").top_chip) ?? {};
  const streamerStyle = raw.streamer_style !== false;
  const flag = (value: unknown, fallback: boolean) => (typeof value === "boolean" ? value : fallback);
  return {
    streamerStyle,
    head: flag(raw.head, true),
    crown: flag(raw.crown, true),
    border: chipColor(raw.border, true),
    background: chipColor(raw.background),
    text: chipColor(raw.text),
    shine: flag(raw.shine, !streamerStyle),
    shineColor: chipColor(raw.shine_color),
    glow: flag(raw.glow, !streamerStyle),
    glowColor: chipColor(raw.glow_color),
  };
}

const BANNER_COLOR = /^#[0-9a-f]{3,8}$/i;

export function readBanner(live: Live | null, now = Date.now()): Banner | null {
  const raw = obj(live?.banner);
  const text = str(raw?.text, 300);
  if (!raw || !text || raw.enabled === false) return null;
  const until = typeof raw.until === "string" ? Date.parse(raw.until) : NaN;
  if (Number.isFinite(until) && now > until) return null;
  return {
    text,
    color: typeof raw.color === "string" && BANNER_COLOR.test(raw.color) ? raw.color : "#38bdf8",
    url: isHttpsUrl(raw.url) ? raw.url : "",
  };
}
