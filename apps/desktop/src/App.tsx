import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Ambient } from "./Ambient";
import { Cinema } from "./Cinema";
import { Dock } from "./Dock";
import { RemoteCard } from "./RemoteCard";
import { Motion } from "./Motion";
import { Party, useParty } from "./Party";
import { Recents } from "./Recents";
import { Settings, Updating } from "./Settings";
import { Show } from "./Show";
import { image, lookOf, type RemoteInfo, type TvState } from "./tv";
import { useAdaptiveGlass } from "./useAdaptiveGlass";
import { useSpatialNavigation } from "./useSpatialNavigation";
import { useChanged, useIdle, useRemoteCommands, useSection } from "./useTvEvents";
import { Widgets } from "./Widgets";
import "./App.css";

/** El texto va oscuro sobre un color claro. */
function bright(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return 0.299 * r + 0.587 * g + 0.114 * b > 150;
}

export default function App() {
  const [now, setNow] = useState(new Date());
  const [tv, setTv] = useState<TvState | null>(null);
  const [remote, setRemote] = useState<RemoteInfo | null>(null);
  const [wallpaper, setWallpaper] = useState("");
  const [version, setVersion] = useState("");
  const [panel, setPanel] = useState<"settings" | "cine" | "recents" | null>(null);
  const [notice, setNotice] = useState("");
  const [updating, setUpdating] = useState("");
  const [ambient, setAmbient] = useState(false);
  useSpatialNavigation();
  useRemoteCommands();
  useAdaptiveGlass(wallpaper);

  const loadState = useCallback(() => { invoke<TvState>("tv_state").then(setTv).catch(console.error); }, []);
  const loadWallpaper = useCallback(() => {
    image("wallpaper")
      .then((url) => setWallpaper((old) => { if (old) URL.revokeObjectURL(old); return url; }))
      .catch(console.error);
  }, []);
  // Con una app delante no se vería, y no debe interrumpirla
  const [party, setParty] = useParty(tv?.home.countdown ?? null, !!tv && !tv.open);
  const endParty = useCallback(() => setParty(null), [setParty]);
  useChanged("state", loadState);
  useChanged("wallpaper", loadWallpaper);
  useSection(useCallback((name: string) => {
    if (name === "cine") setPanel("cine");
    if (name === "ambient") { setPanel(null); setAmbient(true); }
    if (name === "countdown") { setAmbient(false); setPanel(null); setParty(Date.now() + 10_000); }
  }, []));
  // Con una app delante no se vería, y sin red hace falta el código para conectarse
  const free = !!tv && !tv.open && !panel && !updating && !tv.show && !party;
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

  const who = tv?.profiles.find((p) => p.id === tv.profile);
  const lastWho = useRef<number | null>(null);
  useEffect(() => {
    if (!who) return;
    if (lastWho.current !== null && lastWho.current !== who.id) { setPanel((p) => (p === "settings" ? p : null)); setNotice(`Perfil: ${who.name}`); }
    lastWho.current = who.id;
  }, [who?.id]);

  const message = tv?.message;
  useEffect(() => { if (message) setNotice(message); }, [message]);
  useEffect(() => {
    if (!notice) return;
    const id = setTimeout(() => setNotice(""), 8000);
    return () => clearTimeout(id);
  }, [notice]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") { setPanel(null); endParty(); }
      if (e.key === "F11" && !e.repeat) {
        e.preventDefault();
        invoke("toggle_fullscreen").catch(console.error);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [endParty]);

  const open = (id: string, name: string) => {
    if (id !== "cine") setNotice(`Abriendo ${name}…`);
    if (id !== "cine") setPanel(null);
    invoke("launch", { id }).catch((e) => setNotice(String(e)));
  };

  const install = (next: string) => {
    setPanel(null);
    setUpdating(next);
    // Si sale bien, ORVIA se reinicia y no hay respuesta
    invoke("install_update").catch((e) => { setUpdating(""); setNotice(String(e)); });
  };

  const covered = !!panel;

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

  const full = panel === "cine" || panel === "recents";
  const style = tv?.home.style;
  const vars = {
    ...(wallpaper && { "--photo": `url(${wallpaper})` }),
    ...(style?.accent && { "--accent": style.accent, "--on-accent": bright(style.accent) ? "#101416" : "#fff" }),
  } as CSSProperties;
  return (
    <main className={full ? "dimmed" : ""} style={vars} data-accent={style?.accent ? "" : undefined} data-icons={style?.icons} data-shape={style?.shape}>
      {tv && !tv.open && !ambient && !tv.show && !party && <Motion effect={lookOf(tv.home).effect} />}
      {!full && <RemoteCard remote={remote} waiting={!!tv?.wifi && tv.home.own_network} message={tv?.message ?? null} />}
      {tv && !full && <Widgets home={tv.home} now={now} music={tv.music} inert={!!panel} />}
      {tv && panel === "cine" && <Cinema catalog={tv.catalog} onOpen={open} />}
      {tv && panel === "recents" && <Recents tv={tv} onOpen={open} onClose={() => setPanel(null)} />}
      {panel === "settings" && tv && (
        <Settings tv={tv} version={version} onUpdate={install} onError={setNotice} onClose={() => setPanel(null)} />
      )}
      {notice && <div className="glass notice" role="status">{notice}</div>}
      {tv && !full && (
        <Dock apps={tv.home.apps} catalog={tv.catalog} inert={!!panel} onOpen={open}
          onRecents={tv.recents.length ? () => setPanel("recents") : null} onSettings={() => setPanel("settings")} />
      )}
      {ambient && tv && <Ambient now={now} music={tv.music} />}
      {!!tv?.show && <Show count={tv.show} />}
      {party && <Party event={tv?.home.countdown ?? null} target={party} onClose={endParty} />}
    </main>
  );
}
