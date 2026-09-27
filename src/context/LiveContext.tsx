import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { readEffects, readTheme, readTimings, type Live } from "../live/schema";

const LiveCtx = createContext<Live | null>(null);

function applyTheme(vars: Record<string, string>, applied: Set<string>) {
  const root = document.documentElement;
  const defined = getComputedStyle(root);
  for (const name of applied) {
    if (!(name in vars)) root.style.removeProperty(name);
  }
  applied.clear();
  for (const [name, value] of Object.entries(vars)) {
    if (!defined.getPropertyValue(name).trim() && !root.style.getPropertyValue(name)) continue;
    root.style.setProperty(name, value);
    applied.add(name);
  }
}

export function LiveProvider({ children }: { children: ReactNode }) {
  const [live, setLive] = useState<Live | null>(null);
  const applied = useRef(new Set<string>());

  useEffect(() => {
    let alive = true;
    const take = (value: unknown) => {
      if (alive && value && typeof value === "object" && !Array.isArray(value)) {
        setLive(value as Live);
      }
    };
    invoke("get_live").then(take).catch(() => {});
    invoke("refresh_live").then(take).catch(() => {});
    return () => {
      alive = false;
    };
  }, []);

  const refreshMin = readTimings(live).liveRefreshMin;
  useEffect(() => {
    let alive = true;
    const id = window.setInterval(() => {
      invoke("refresh_live")
        .then((value) => {
          if (alive && value && typeof value === "object" && !Array.isArray(value)) {
            setLive(value as Live);
          }
        })
        .catch(() => {});
    }, refreshMin * 60 * 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [refreshMin]);

  useEffect(() => {
    applyTheme(readTheme(live), applied.current);
    const effects = readEffects(live);
    document.documentElement.classList.toggle("nb-calm", !effects.animations);
    document.documentElement.classList.toggle("nb-flat", !effects.blur);
  }, [live]);

  return <LiveCtx.Provider value={live}>{children}</LiveCtx.Provider>;
}

export function useLive(): Live | null {
  return useContext(LiveCtx);
}
