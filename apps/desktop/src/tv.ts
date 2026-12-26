import { invoke } from "@tauri-apps/api/core";

export type AppEntry = { id: string; name: string; target: { web: string } | { program: string } };
export type WidgetKind = "clock" | "weather" | "note" | "photos";
export type City = { name: string; latitude: number; longitude: number };
export type Home = {
  apps: AppEntry[];
  widgets: WidgetKind[];
  city: City | null;
  note: string;
  own_network: boolean;
};
export type CatalogEntry = { id: string; name: string; flatpak: string | null; icon: string | null };
export type TvState = {
  home: Home;
  catalog: CatalogEntry[];
  browser: { name: string; drm: boolean } | null;
  open: { name: string } | null;
  wifi: boolean;
  message: string | null;
};
export type RemoteInfo = {
  url: string;
  qr: string | null;
  network: { ssid: string; password: string; qr: string | null } | null;
};

/** Pide una imagen a Rust y la convierte en una dirección utilizable; `""` si no existe. */
export async function image(command: string, args?: Record<string, unknown>) {
  const bytes = await invoke<ArrayBuffer>(command, args);
  return bytes.byteLength ? URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" })) : "";
}

export const svg = (code: string) => `data:image/svg+xml;utf8,${encodeURIComponent(code)}`;
