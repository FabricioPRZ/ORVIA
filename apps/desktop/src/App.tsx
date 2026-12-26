import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useSpatialNavigation } from "./useSpatialNavigation";
import { useRemoteCommands } from "./useRemoteCommands";
import "./App.css";

type Remote = { url: string; qr: string | null };

export default function App() {
  const [now, setNow] = useState(new Date());
  const [remote, setRemote] = useState<Remote | null>(null);
  const [wallpaper, setWallpaper] = useState("");
  const [version, setVersion] = useState("");
  const [settings, setSettings] = useState(false);
  useSpatialNavigation();

  const loadWallpaper = useCallback(() => {
    invoke<ArrayBuffer>("wallpaper")
      .then((bytes) => {
        if (!bytes.byteLength) return;
        const url = URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" }));
        setWallpaper((old) => { if (old) URL.revokeObjectURL(old); return url; });
      })
      .catch(console.error);
  }, []);
  useRemoteCommands(loadWallpaper);

  useEffect(() => {
    loadWallpaper();
    invoke<{ version: string }>("app_info").then((i) => setVersion(i.version)).catch(console.error);
    const tick = () => {
      setNow(new Date());
      invoke<Remote>("remote_info").then(setRemote).catch(() => setRemote(null));
    };
    tick();
    const id = setInterval(tick, 5000);
    return () => clearInterval(id);
  }, [loadWallpaper]);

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

  return (
    <main style={wallpaper ? { backgroundImage: `url(${wallpaper})` } : undefined}>
      <aside className="glass remote">
        {remote?.qr && <img alt="QR del control remoto" src={`data:image/svg+xml;utf8,${encodeURIComponent(remote.qr)}`} />}
        <div>
          <strong>Control desde tu teléfono</strong>
          <p>{remote?.url ?? "Sin red local"}</p>
        </div>
      </aside>
      <aside className="glass clock">
        <strong>{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</strong>
        <p>{now.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}</p>
      </aside>
      {settings && (
        <section className="glass panel">
          <h2>Ajustes</h2>
          <p>Versión {version}</p>
          <button autoFocus onClick={() => setSettings(false)}>Cerrar</button>
        </section>
      )}
      <nav className="glass dock">
        <button autoFocus onClick={() => setSettings(true)}>Ajustes</button>
        <button onClick={() => invoke("toggle_fullscreen").catch(console.error)}>Pantalla completa</button>
      </nav>
    </main>
  );
}
