import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

const KEYS = { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", back: "Escape" };

export function useRemoteCommands(onWallpaper: () => void) {
  useEffect(() => {
    const stop = listen<keyof typeof KEYS | "select" | "wallpaper">("remote-command", ({ payload }) => {
      if (payload === "wallpaper") onWallpaper();
      else if (payload === "select") (document.activeElement as HTMLElement | null)?.click();
      else window.dispatchEvent(new KeyboardEvent("keydown", { key: KEYS[payload] }));
    });
    return () => { stop.then((off) => off()); };
  }, [onWallpaper]);
}
