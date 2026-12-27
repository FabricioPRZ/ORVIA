import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Ambient } from "./Ambient";
import { Cinema } from "./Cinema";
import { Dock } from "./Dock";
import { RemoteCard } from "./RemoteCard";
import { Roulette } from "./Roulette";
import { Settings, Updating } from "./Settings";
import { image, type RemoteInfo, type TvState } from "./tv";
import { useAdaptiveGlass } from "./useAdaptiveGlass";
import { useSpatialNavigation } from "./useSpatialNavigation";
import { useChanged, useIdle, useRemoteCommands, useSection, useSpin } from "./useTvEvents";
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
  const [ambient, setAmbient] = useState(false);
  const [options, setOptions] = useState<string[] | null>(null);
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
  useSection(useCallback((name: string) => {
    setOptions(null);
    if (name === "cine") setPanel("cine");
    if (name === "ambient") { setPanel(null); setAmbient(true); }
  }, []));
  useSpin(useCallback((next: string[]) => { setPanel(null); setOptions(next); }, []));
  // Con una app delante no se vería, y sin red hace falta el código para conectarse
  const free = !!tv && !tv.open && !panel && !options && !updating;
  useIdle(free && (ambient || (tv.home.ambient && !!remote?.url && !remote.network)), ambient, 5, setAmbient);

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
  const ending = tv?.offIn != null && tv.offIn <= 60;
  useEffect(() => { if (ending) setNotice("La TV se apagará en un minuto. Puedes cancelarlo desde el teléfono."); }, [ending]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => setNotice(""), 8000);
    return () => clearTimeout(id);
  }, [notice]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { setPanel(null); setOptions(null); }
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

  const named = (name: string) => tv?.home.apps.find((a) => a.name === name);
  const covered = !!panel || !!options;

  // Al cerrar un panel, el foco vuelve a la app desde la que se abrió
  const origin = useRef<HTMLElement | null>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    if (!covered && wasOpen.current) (origin.current ?? document.querySelector<HTMLElement>(".dock .tile"))?.focus();
    wasOpen.current = covered;
  }, [covered]);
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
    <main className={panel === "cine" || options ? "dimmed" : ""} style={wallpaper ? { "--photo": `url(${wallpaper})` } as CSSProperties : undefined}>
      {panel !== "cine" && !options && <RemoteCard remote={remote} waiting={!!tv?.wifi && tv.home.own_network} message={tv?.message ?? null} />}
      {tv && panel !== "cine" && !options && <Widgets home={tv.home} now={now} music={tv.music} inert={!!panel} />}
      {tv && panel === "cine" && <Cinema catalog={tv.catalog} onOpen={open} />}
      {panel === "settings" && tv && (
        <Settings tv={tv} version={version} onUpdate={install} onError={setNotice} onClose={() => setPanel(null)} />
      )}
      {notice && <div className="glass notice" role="status">{notice}</div>}
      {tv && panel !== "cine" && !options && (
        <Dock apps={tv.home.apps} catalog={tv.catalog} inert={!!panel} onOpen={open} onSettings={() => setPanel("settings")} />
      )}
      {options && (
        <Roulette
          options={options}
          canOpen={(name) => !!named(name)}
          onOpen={(name) => { const app = named(name); setOptions(null); if (app) open(app.id, app.name); }}
          onClose={() => setOptions(null)}
        />
      )}
      {ambient && tv && <Ambient now={now} music={tv.music} />}
    </main>
  );
}
