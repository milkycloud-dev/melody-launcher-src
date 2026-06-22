// =============================================================================
// Компонент шапки / Header Component
// =============================================================================
// Отображает:
// Displays:
//   - Twitch-чипы с статусом стримов / Twitch chips with stream status
//   - Кнопки социальных сетей (ссылки из remote config) / Social media buttons (links from remote config)
// =============================================================================

import { useEffect, useMemo, useState } from "react";
import { RiDiscordLine, RiTelegram2Fill } from "react-icons/ri";
import { invoke } from "@tauri-apps/api/core";
import { TwitchChip } from "./TwitchChip";
import { SocialIconGroup } from "./SocialIconGroup";

type SocialKind = "telegram" | "youtube" | "discord";
type SocialItem = { label: string; href: string };
type SocialGroup = {
  kind: SocialKind;
  icon: React.ComponentType<React.SVGProps<SVGSVGElement>>;
  items: SocialItem[];
};

// Базовые определения (ссылки подтянутся из remote config)
// Base definitions (links will be pulled from remote config)
const SOCIALS: SocialGroup[] = [
  {
    kind: "telegram",
    icon: RiTelegram2Fill,
    items: [],
  },
  {
    kind: "discord",
    icon: RiDiscordLine,
    items: [],
  },
];

// Twitch-каналы для отслеживания / Twitch channels to track
const TWITCH_CHANNELS = [
  {
    login: "cinaminnie",
    label: "cinaminnie",
    avatarUrl: "/images/cinaminnie_icon.png",
  },
  {
    login: "meowlody_note",
    label: "meowlody_note",
    avatarUrl: "/images/meowlody_note_icon.png",
  },
];

// Тип серверных настроек (read-only)
// Remote config type (read-only)
type RemoteConfig = {
  link_telegram: string;
  link_discord: string;
};

export default function Header() {
  const logins = useMemo(() => TWITCH_CHANNELS.map((c) => c.login), []);
  const [liveMap, setLiveMap] = useState<Record<string, boolean>>({});
  const [loading, setLoading] = useState(true);
  const [telegramLink, setTelegramLink] = useState("https://t.me/inflexus");
  const [discordLink, setDiscordLink] = useState("https://discord.gg/wH4Dz62fFD");

  // Загрузка ссылок из серверных настроек (remote config)
  // Load links from server settings (remote config)
  useEffect(() => {
    invoke<RemoteConfig>("get_remote_config").then((r) => {
      if (r.link_telegram) setTelegramLink(r.link_telegram);
      if (r.link_discord) setDiscordLink(r.link_discord);
    }).catch(console.error);
  }, []);

  // Опрос Twitch API каждые 30 сек / Poll Twitch API every 30 sec
  useEffect(() => {
    let cancelled = false;

    const tick = async () => {
      try {
        const result = await invoke<Record<string, boolean>>(
          "check_broadcast",
          { logins },
        );
        if (!cancelled) setLiveMap(result);
      } catch (err) {
        console.error("Failed to fetch Twitch status:", err);
      } finally {
        if (!cancelled) setLoading(false);
      }
    };

    tick();
    const id = setInterval(tick, 30_000);

    return () => {
      cancelled = true;
      clearInterval(id);
    };
  }, [logins]);

  return (
    <header className="flex items-center justify-between px-4 py-2 bg-black/30 backdrop-blur-sm border-b border-white/10 z-50 relative">
      {/* Twitch-чипы слева / Twitch chips on the left */}
      <div className="flex items-center gap-2">
        {TWITCH_CHANNELS.map((ch) => (
          <TwitchChip
            key={ch.login}
            {...ch}
            isLive={!!liveMap[ch.login]}
            isLoading={loading}
          />
        ))}
      </div>

      {/* Социальные иконки справа / Social icons on the right */}
      <div className="flex items-center gap-2">
        <SocialIconGroup group={{ ...SOCIALS[0], items: [{ label: "Telegram", href: telegramLink }] }} />
        <SocialIconGroup group={{ ...SOCIALS[1], items: [{ label: "Discord", href: discordLink }] }} />
      </div>
    </header>
  );
}
