import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cinema } from "./Cinema";
import { Dock } from "./Dock";
import { RemoteCard } from "./RemoteCard";
import { Settings, Updating } from "./Settings";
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
  const [updating, setUpdating] = useState("");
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
    invoke<{ version: string }>("app_info").then((i) => {
      setVersion(i.version);
      const last = localStorage.getItem("version");
      if (last && last !== i.version) setNotice(`ORVIA se actualizó a la versión ${i.version}`);
      localStorage.setItem("version", i.version);
    }).catch(console.error);
    const tick = () => {
      // Sin cambios no se vuelve a dibujar nada
      setNow((old) => { const next = new Date(); return next.getMinutes() === old.getMinutes() ? old : next; });
      invoke<RemoteInfo>("remote_info")
        .then((next) => setRemote((old) => JSON.stringify(old) === JSON.stringify(next) ? old : next))
        .catch(() => setRemote(null));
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

  const install = (next: string) => {
    setPanel(null);
    setUpdating(next);
    // Si sale bien, ORVIA se reinicia y no hay respuesta
    invoke("install_update").catch((e) => { setUpdating(""); setNotice(String(e)); });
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

  if (updating) return <Updating version={updating} />;

  return (
    <main className={panel === "cine" ? "dimmed" : ""} style={wallpaper ? { "--photo": `url(${wallpaper})` } as CSSProperties : undefined}>
      {panel !== "cine" && <RemoteCard remote={remote} waiting={!!tv?.wifi && tv.home.own_network} message={tv?.message ?? null} />}
      {tv && panel !== "cine" && <Widgets home={tv.home} now={now} music={tv.music} inert={!!panel} />}
      {tv && panel === "cine" && <Cinema catalog={tv.catalog} onOpen={open} />}
      {panel === "settings" && tv && (
        <Settings tv={tv} version={version} onUpdate={install} onError={setNotice} onClose={() => setPanel(null)} />
      )}
      {notice && <div className="glass notice" role="status">{notice}</div>}
      {tv && panel !== "cine" && (
        <Dock apps={tv.home.apps} catalog={tv.catalog} inert={!!panel} onOpen={open} onSettings={() => setPanel("settings")} />
      )}
    </main>
  );
}
