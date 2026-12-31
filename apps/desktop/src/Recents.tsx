import { invoke } from "@tauri-apps/api/core";
import { Tile } from "./Tile";
import type { TvState } from "./tv";

/** App del catálogo a la que pertenece algo abierto antes, para poner su icono. */
export function entryOf(tv: TvState, id: string) {
  const url = id.startsWith("url:") ? id.slice(4) : "";
  if (!url) return tv.catalog.find((e) => e.id === id);
  const host = (text: string) => { try { return new URL(text).hostname.replace(/^www\./, ""); } catch { return ""; } };
  return tv.catalog.find((e) => e.url && host(e.url) === host(url).replace(/^youtu\.be$/, "youtube.com"));
}

type Props = { tv: TvState; onOpen: (id: string, name: string) => void; onClose: () => void };

export function Recents({ tv, onOpen, onClose }: Props) {
  return (
    <section className="cinema recents">
      <h1>Seguir viendo</h1>
      <p>Lo último que abriste en esta TV.</p>
      <div className="grid">
        {tv.recents.map((r, i) => {
          const entry = entryOf(tv, r.id);
          return <Tile key={r.id} name={r.name} icon={entry?.icon} color={entry?.color} first={i === 0} onOpen={() => onOpen(r.id, r.name)} />;
        })}
      </div>
      <button className="plain" onClick={() => { invoke("clear_recents").catch(console.error); onClose(); }}>Borrar la lista</button>
    </section>
  );
}
