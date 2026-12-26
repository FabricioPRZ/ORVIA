import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

const KEYS = { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", back: "Escape" };

export function useRemoteCommands() {
  useEffect(() => {
    const stop = listen<keyof typeof KEYS | "select">("remote-command", ({ payload }) => {
      if (payload === "select") {
        const el = document.activeElement as HTMLElement | null;
        // El teléfono no puede aprobar otros dispositivos
        if (!el?.closest("[data-local-only]")) el?.click();
        return;
      }
      window.dispatchEvent(new KeyboardEvent("keydown", { key: KEYS[payload] }));
    });
    return () => { stop.then((off) => off()); };
  }, []);
}