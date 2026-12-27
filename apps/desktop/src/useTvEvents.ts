import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

const KEYS: Record<string, string> = {
  up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", back: "Escape", home: "Escape",
};

/** Botones del teléfono: se traducen a teclado para compartir la misma navegación. */
export function useRemoteCommands() {
  useEffect(() => {
    const stop = listen<unknown>("remote-command", ({ payload }) => {
      if (payload === "select") (document.activeElement as HTMLElement | null)?.click();
      else if (typeof payload === "string" && KEYS[payload])
        window.dispatchEvent(new KeyboardEvent("keydown", { key: KEYS[payload] }));
    });
    return () => { stop.then((off) => off()); };
  }, []);
}

/** Avisa cuando cambia algo desde el teléfono o en el equipo. */
export function useChanged(what: "state" | "wallpaper" | "photos", action: () => void) {
  useEffect(() => {
    const stop = listen<string>("changed", ({ payload }) => { if (payload === what) action(); });
    return () => { stop.then((off) => off()); };
  }, [what, action]);
}

/** Alguien abrió una pantalla de ORVIA desde el teléfono. */
export function useSection(action: (name: string) => void) {
  useEffect(() => {
    const stop = listen<string>("section", ({ payload }) => action(payload));
    return () => { stop.then((off) => off()); };
  }, [action]);
}
