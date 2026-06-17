import { useEffect, useState } from "react";
import { RiDiscordLine, RiTelegram2Fill } from "react-icons/ri";
import { invoke } from "@tauri-apps/api/core";
import { SocialIconGroup } from "./SocialIconGroup";

type SocialKind = "telegram" | "youtube" | "discord";
type SocialItem = { label: string; href: string };
type SocialGroup = {
  kind: SocialKind;
  icon: React.ComponentType<React.SVGProps<SVGSVGElement>>;
  items: SocialItem[];
};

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

export default function Header() {
  const [telegramLink, setTelegramLink] = useState("https://t.me/inflexus");
  const [discordLink, setDiscordLink] = useState("https://discord.gg/wH4Dz62fFD");

  useEffect(() => {
    invoke<any>("get_config").then((c) => {
      if (c.link_telegram) setTelegramLink(c.link_telegram);
      if (c.link_discord) setDiscordLink(c.link_discord);
    }).catch(console.error);
  }, []);


  return (
    <header className="flex items-center justify-between px-4 py-2 bg-black/30 backdrop-blur-sm border-b border-white/10">
      <div className="flex items-center gap-2">
      </div>

      <div className="flex items-center gap-2">
        <SocialIconGroup group={{ ...SOCIALS[0], items: [{ label: "Telegram", href: telegramLink }] }} />
        <SocialIconGroup group={{ ...SOCIALS[1], items: [{ label: "Discord", href: discordLink }] }} />
      </div>
    </header>
  );
}
