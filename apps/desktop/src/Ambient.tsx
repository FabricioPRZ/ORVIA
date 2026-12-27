import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { image, type Music } from "./tv";

const EACH = 20_000;

/** Fotos y hora a pantalla completa cuando nadie usa el inicio. Sin fotos, muestra el fondo. */
export function Ambient({ now, music }: { now: Date; music: Music | null }) {
  // Dos capas: la nueva aparece sobre la anterior
  const [layers, setLayers] = useState(["", ""]);
  const [top, setTop] = useState(0);

  useEffect(() => {
    let live = true, timer = 0, turn = 0;
    const urls = ["", ""];
    const show = async (ids: number[]) => {
      const layer = turn % 2;
      try {
        const url = await image("photo", { id: ids[turn % ids.length] });
        if (!live) return URL.revokeObjectURL(url);
        URL.revokeObjectURL(urls[layer]);
        urls[layer] = url;
        setLayers([...urls]);
        setTop(layer);
      } catch (e) { console.error(e); }
      turn++;
      if (live && ids.length > 1) timer = window.setTimeout(show, EACH, ids);
    };
    invoke<number[]>("photos").then((ids) => { if (live && ids.length) show(ids); }).catch(console.error);
    return () => { live = false; clearTimeout(timer); urls.forEach((url) => URL.revokeObjectURL(url)); };
  }, []);

  const song = music?.now?.playing ? music.now : null;
  return (
    <div className="ambient" data-side={Math.floor(now.getMinutes() / 5) % 2 ? "right" : "left"}>
      {layers.map((url, i) => url && <i key={i} className={i === top ? "on" : ""} style={{ backgroundImage: `url(${url})` }} />)}
      <div>
        <strong>{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</strong>
        <p>{now.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</p>
        {song && <p>♪ {song.title} · {song.artist}</p>}
      </div>
    </div>
  );
}
