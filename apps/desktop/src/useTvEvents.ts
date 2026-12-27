import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";

const KEYS: Record<string, string> = {
  up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight", back: "Escape", home: "Escape",
};

/** Botones del teléfono: se traducen a teclado para compartir la misma navegación.
    Antes avisa con `wake`; si alguien lo cancela, ese botón solo sirvió para despertar la pantalla. */
export function useRemoteCommands() {
  useEffect(() => {
    const stop = listen<unknown>("remote-command", ({ payload }) => {
      if (!window.dispatchEvent(new CustomEvent("wake", { cancelable: true }))) return;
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

/** Tras `minutes` sin tocar nada avisa con `true`; al volver a usar la TV, con `false`. */
export function useIdle(on: boolean, active: boolean, minutes: number, change: (idle: boolean) => void) {
  useEffect(() => {
    if (!on) return change(false);
    let timer = 0;
    const rest = () => {
      clearTimeout(timer);
      timer = window.setTimeout(() => change(true), minutes * 60_000);
    };
    const wake = (e: Event) => {
      rest();
      if (!active) return;
      change(false);
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    rest();
    const events = ["wake", "keydown", "pointerdown"];
    for (const name of events) window.addEventListener(name, wake, true);
    return () => {
      clearTimeout(timer);
      for (const name of events) window.removeEventListener(name, wake, true);
    };
  }, [on, active, minutes, change]);
}

/** Alguien pidió un sorteo desde el teléfono. */
export function useSpin(action: (options: string[]) => void) {
  useEffect(() => {
    const stop = listen<string[]>("spin", ({ payload }) => action(payload));
    return () => { stop.then((off) => off()); };
  }, [action]);
}

/** Alguien abrió una pantalla de ORVIA desde el teléfono. */
export function useSection(action: (name: string) => void) {
  useEffect(() => {
    const stop = listen<string>("section", ({ payload }) => action(payload));
    return () => { stop.then((off) => off()); };
  }, [action]);
}
