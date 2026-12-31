import { invoke } from "@tauri-apps/api/core";

export type Target = { web: string } | { program: string } | { section: string };
export type AppEntry = { id: string; name: string; target: Target };
export type WidgetKind = "clock" | "weather" | "note" | "photos" | "music" | "countdown" | "calendar" | "forecast" | "sun" | "clocks" | "tasks" | "news" | "sports" | "quote";
export type Widget = { kind: WidgetKind; x: number; y: number; size: "small" | "medium" | "large"; glass: boolean };
export type City = { name: string; latitude: number; longitude: number };
export type Effect = "none" | "snow" | "rain" | "lights" | "stars";
export type Style = { accent: string; icons: Widget["size"]; shape: "round" | "soft" | "square" };
export type Team = { league: string; id: string; name: string };
export type Scene = { id: number; name: string; widgets: Widget[]; effect: Effect; app: string | null };
export type Event = { name: string; date: string; time: string; message: string; show: boolean };
export type Home = {
  apps: AppEntry[];
  widgets: Widget[];
  city: City | null;
  note: string;
  countdown: Event | null;
  clocks: { name: string; zone: string }[];
  tasks: { text: string; done: boolean }[];
  own_network: boolean;
  block_ads: boolean;
  ambient: boolean;
  style: Style;
  effect: Effect;
  teams: Team[];
  topics: string[];
  scenes: Scene[];
  scene: number | null;
};
export type CatalogEntry = {
  id: string;
  name: string;
  url: string | null;
  flatpak: string | null;
  kind: "music" | "free" | null;
  color: string | null;
  icon: string | null;
};
export type Music = {
  id: string;
  app: string;
  now: { title: string; artist: string; artwork: string; playing: boolean } | null;
};
export type TvState = {
  home: Home;
  profile: number;
  profiles: { id: number; name: string }[];
  recents: { id: string; name: string }[];
  /** Fotos enviadas que se están viendo. */
  show: number;
  catalog: CatalogEntry[];
  browser: { name: string; drm: boolean } | null;
  open: { name: string } | null;
  music: Music | null;
  wifi: boolean;
  message: string | null;
};
export type RemoteInfo = {
  url: string;
  qr: string | null;
  network: { ssid: string; password: string; qr: string | null } | null;
};

/** Lo que se ve: lo de la escena puesta o, sin ninguna, lo propio. */
export function lookOf(home: Home) {
  return home.scenes.find((s) => s.id === home.scene) ?? home;
}

/** Momento de una fecha AAAA-MM-DD y una hora HH:MM en este equipo. */
export function startOf({ date, time }: Event) {
  const [y, m, d] = date.split("-").map(Number), [h, min] = time.split(":").map(Number);
  return new Date(y, m - 1, d, h, min);
}

/** Pide una imagen a Rust y la convierte en una dirección utilizable; `""` si no existe. */
export async function image(command: string, args?: Record<string, unknown>) {
  const bytes = await invoke<ArrayBuffer>(command, args);
  return bytes.byteLength ? URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" })) : "";
}

export const svg = (code: string) => `data:image/svg+xml;utf8,${encodeURIComponent(code)}`;
