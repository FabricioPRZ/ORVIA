import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cinema } from "./Cinema";
import { Dock } from "./Dock";
import { RemoteCard } from "./RemoteCard";
import { image, type RemoteInfo, type TvState } from "./tv";
import { useAdaptiveGlass } from "./useAdaptiveGlass";
import { useSpatialNavigation } from "./useSpatialNavigation";
import { useChanged, useRemoteCommands, useSection } from "./useTvEvents";
import { Widgets } from "./Widgets";
import "./App.css";

export default function App() {
  const [now, setNow] = useState(new Date());
  const [tv, setTv] = useState<TvState | null>(null);
  const [remote, setRemote] = useState<RemoteInfo | null>(null);
  const [wallpaper, setWallpaper] = useState("");
  const [version, setVersion] = useState("");
  const [panel, setPanel] = useState<"settings" | "cine" | null>(null);
  const [notice, setNotice] = useState("");
  useSpatialNavigation();
  useRemoteCommands();
  useAdaptiveGlass(wallpaper);

  const loadState = useCallback(() => { invoke<TvState>("tv_state").then(setTv).catch(console.error); }, []);
  const loadWallpaper = useCallback(() => {
    image("wallpaper")
      .then((url) => setWallpaper((old) => { if (old) URL.revokeObjectURL(old); return url; }))
      .catch(console.error);
  }, []);
  useChanged("state", loadState);
  useChanged("wallpaper", loadWallpaper);
  useSection(useCallback((name: string) => { if (name === "cine") setPanel("cine"); }, []));

  useEffect(() => {
    loadState();
    loadWallpaper();
    invoke<{ version: string }>("app_info").then((i) => setVersion(i.version)).catch(console.error);
    const tick = () => {
      setNow(new Date());
      invoke<RemoteInfo>("remote_info").then(setRemote).catch(() => setRemote(null));
    };
    tick();
    const id = setInterval(tick, 5000);
    return () => clearInterval(id);
  }, [loadState, loadWallpaper]);

  const message = tv?.message;
  useEffect(() => { if (message) setNotice(message); }, [message]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => setNotice(""), 8000);
    return () => clearTimeout(id);
  }, [notice]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setPanel(null);
      if (e.key === "F11" && !e.repeat) {
        e.preventDefault();
        invoke("toggle_fullscreen").catch(console.error);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const open = (id: string, name: string) => {
    if (id !== "cine") setNotice(`Abriendo ${name}…`);
    invoke("launch", { id }).catch((e) => setNotice(String(e)));
  };

  // Al cerrar un panel, el foco vuelve a la app desde la que se abrió
  const origin = useRef<HTMLElement | null>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    if (!panel && wasOpen.current) (origin.current ?? document.querySelector<HTMLElement>(".dock .tile"))?.focus();
    wasOpen.current = !!panel;
  }, [panel]);
  useEffect(() => {
    const remember = (e: FocusEvent) => {
      const target = e.target as HTMLElement;
      if (target.closest(".dock")) origin.current = target;
    };
    document.addEventListener("focusin", remember);
    return () => document.removeEventListener("focusin", remember);
  }, []);

  return (
    <main className={panel === "cine" ? "dimmed" : ""} style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
      {panel !== "cine" && <RemoteCard remote={remote} waiting={!!tv?.wifi && tv.home.own_network} message={tv?.message ?? null} />}
      {tv && panel !== "cine" && <Widgets home={tv.home} now={now} music={tv.music} inert={!!panel} />}
      {tv && panel === "cine" && <Cinema catalog={tv.catalog} onOpen={open} />}
      {panel === "settings" && (
        <section className="glass panel">
          <h2>Ajustes</h2>
          <p>
            {tv?.browser
              ? `Las apps web se abren en ${tv.browser.name}${tv.browser.drm ? "" : ", que no admite Netflix ni similares"}.`
              : "Instala Brave para abrir apps web."}
            {" "}Lo demás se cambia desde el teléfono.
          </p>
          <button autoFocus onClick={() => invoke("toggle_fullscreen").catch(console.error)}>Pantalla completa</button>
          <button onClick={() => setPanel(null)}>Cerrar</button>
          <p className="version">ORVIA {version}</p>
        </section>
      )}
      {notice && <div className="glass notice" role="status">{notice}</div>}
      {tv && panel !== "cine" && (
        <Dock apps={tv.home.apps} catalog={tv.catalog} inert={!!panel} onOpen={open} onSettings={() => setPanel("settings")} />
      )}
    </main>
  );
}
