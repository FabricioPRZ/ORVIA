import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Dock } from "./Dock";
import { RemoteCard } from "./RemoteCard";
import { image, type AppEntry, type RemoteInfo, type TvState } from "./tv";
import { useAdaptiveGlass } from "./useAdaptiveGlass";
import { useSpatialNavigation } from "./useSpatialNavigation";
import { useChanged, useRemoteCommands } from "./useTvEvents";
import { Widgets } from "./Widgets";
import "./App.css";

export default function App() {
  const [now, setNow] = useState(new Date());
  const [tv, setTv] = useState<TvState | null>(null);
  const [remote, setRemote] = useState<RemoteInfo | null>(null);
  const [wallpaper, setWallpaper] = useState("");
  const [version, setVersion] = useState("");
  const [settings, setSettings] = useState(false);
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
      if (e.key === "Escape") setSettings(false);
      if (e.key === "F11" && !e.repeat) {
        e.preventDefault();
        invoke("toggle_fullscreen").catch(console.error);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const open = (app: AppEntry) => {
    setNotice(`Abriendo ${app.name}…`);
    invoke("launch", { id: app.id }).catch((e) => setNotice(String(e)));
  };
  const closeSettings = () => setSettings(false);

  // Al cerrar Ajustes, el foco vuelve a su botón
  const opened = useRef(false);
  useEffect(() => {
    if (opened.current && !settings) document.querySelector<HTMLElement>(".dock .tile:last-child")?.focus();
    opened.current = settings;
  }, [settings]);

  return (
    <main style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
      <RemoteCard remote={remote} waiting={!!tv?.wifi && tv.home.own_network} />
      {tv && <Widgets home={tv.home} now={now} />}
      {settings && (
        <section className="glass panel">
          <h2>Ajustes</h2>
          <p>Versión {version}</p>
          <p>
            {tv?.browser
              ? `Las apps web se abren en ${tv.browser.name}${tv.browser.drm ? "" : ", que no admite Netflix ni similares"}`
              : "Instala Google Chrome o Edge para abrir apps web"}
          </p>
          <button autoFocus onClick={() => invoke("toggle_fullscreen").catch(console.error)}>Pantalla completa</button>
          <button onClick={closeSettings}>Cerrar</button>
        </section>
      )}
      {notice && <div className="glass notice" role="status">{notice}</div>}
      {tv && (
        <Dock apps={tv.home.apps} catalog={tv.catalog} inert={settings} onOpen={open} onSettings={() => setSettings(true)} />
      )}
    </main>
  );
}
