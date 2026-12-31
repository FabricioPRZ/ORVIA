import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { TvState } from "./tv";

const LATEST = "https://api.github.com/repos/FabricioPRZ/ORVIA/releases/latest";

const newer = (a: string, b: string) => a.localeCompare(b, "en", { numeric: true }) > 0;

type Update =
  | { step: "idle" | "checking" | "current" | "failed" }
  | { step: "ask"; version: string; automatic: boolean };

type Props = {
  tv: TvState;
  version: string;
  onUpdate: (version: string) => void;
  onError: (message: string) => void;
  onClose: () => void;
};

export function Settings({ tv, version, onUpdate, onError, onClose }: Props) {
  const [update, setUpdate] = useState<Update>({ step: "idle" });

  const check = async () => {
    setUpdate({ step: "checking" });
    try {
      const r = await fetch(LATEST, { signal: AbortSignal.timeout(15_000) });
      if (!r.ok) throw new Error(`GitHub: ${r.status}`);
      const latest = ((await r.json()) as { tag_name: string }).tag_name.replace(/^v/, "");
      if (newer(latest, version)) setUpdate({ step: "ask", version: latest, automatic: await invoke<boolean>("can_update") });
      else setUpdate({ step: "current" });
    } catch (e) {
      console.error(e);
      setUpdate({ step: "failed" });
    }
  };

  // Las dos vistas comparten la misma <section>, sin `key`: conserva el foco y el tono del cristal
  if (update.step === "ask")
    return (
      <section className="glass panel">
        <h2>Hay una versión nueva</h2>
        <p>
          ORVIA {update.version}. Tienes la {version}.{" "}
          {update.automatic
            ? "Se cerrará lo que esté abierto y ORVIA se reiniciará. ¿Quieres actualizar ahora?"
            : "Descárgala e instálala encima; tus ajustes se conservan."}
        </p>
        <button autoFocus onClick={() => {
          if (update.automatic) return onUpdate(update.version);
          invoke("open_download").then(onClose, (e) => onError(String(e)));
        }}>
          {update.automatic ? "Sí, actualizar" : "Ir a la descarga"}
        </button>
        <button onClick={() => setUpdate({ step: "idle" })}>Ahora no</button>
      </section>
    );

  const { browser, home, profiles } = tv;
  const at = profiles.findIndex((p) => p.id === tv.profile);
  const label = {
    idle: "Buscar actualizaciones",
    checking: "Buscando…",
    current: "Ya tienes la última versión",
    failed: "No se pudo comprobar. Reintentar",
  }[update.step];
  return (
    <section className="glass panel">
      <h2>Ajustes</h2>
      <p>
        {browser
          ? `Las apps web se abren en ${browser.name}${browser.drm ? "" : ", que no admite Netflix ni similares"}.`
          : "Instala Brave para abrir apps web."}
        {" "}Lo demás se cambia desde el teléfono.
      </p>
      <button autoFocus onClick={() => { if (update.step !== "checking") check(); }}>{label}</button>
      <button role="switch" aria-checked={home.block_ads} onClick={() => invoke("set_block_ads", { on: !home.block_ads }).catch((e) => onError(String(e)))}>
        Bloquear anuncios: {home.block_ads ? "sí" : "no"}
      </button>
      {profiles.length > 1 && (
        <button onClick={() => invoke("use_profile", { id: profiles[(at + 1) % profiles.length].id }).catch((e) => onError(String(e)))}>
          Perfil: {profiles[at]?.name}
        </button>
      )}
      <button onClick={() => invoke("toggle_fullscreen").catch(console.error)}>Pantalla completa</button>
      <button onClick={onClose}>Cerrar</button>
      <p className="version">ORVIA {version}</p>
    </section>
  );
}

/** Cubre la pantalla hasta que ORVIA se reinicia con la versión nueva. */
export function Updating({ version }: { version: string }) {
  return (
    <div className="updating" role="status">
      <i />
      <h1>Actualizando ORVIA</h1>
      <p>Instalando la versión {version}. No apagues el equipo: ORVIA se abrirá sola al terminar.</p>
    </div>
  );
}
