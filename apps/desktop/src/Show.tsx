import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { image } from "./tv";

const EACH = 7000;

/** Miniatura que, ampliada a toda la pantalla, queda desenfocada sin usar filtros. */
function blurred(img: HTMLImageElement) {
  const canvas = document.createElement("canvas");
  canvas.width = 32;
  canvas.height = 18;
  const scale = Math.max(32 / img.naturalWidth, 18 / img.naturalHeight);
  const w = img.naturalWidth * scale, h = img.naturalHeight * scale;
  canvas.getContext("2d")?.drawImage(img, (32 - w) / 2, (18 - h) / 2, w, h);
  return canvas.toDataURL();
}

/** Fotos enviadas desde el teléfono, una por una a pantalla completa. */
export function Show({ count }: { count: number }) {
  const [at, setAt] = useState(0);
  const [photo, setPhoto] = useState({ url: "", back: "" });
  const known = useRef(count);
  const seen = useRef(0);
  const since = useRef(Date.now());

  // Si ya se vieron todas, la recién llegada sale enseguida; en un envío de varias, cada una espera su turno
  useEffect(() => {
    if (count > known.current && seen.current >= known.current - 1 && Date.now() - since.current > 3000) setAt(known.current);
    known.current = count;
  }, [count]);

  useEffect(() => {
    let live = true, url = "";
    since.current = Date.now();
    seen.current = Math.max(seen.current, at);
    image("shown", { index: at }).then((next) => {
      if (!next) return;
      const img = new Image();
      img.onload = () => {
        if (live) setPhoto({ url: next, back: blurred(img) });
        else URL.revokeObjectURL(next);
      };
      url = next;
      img.src = next;
    }).catch(console.error);
    return () => { live = false; if (url) setTimeout(() => URL.revokeObjectURL(url), 2000); };
  }, [at]);

  useEffect(() => {
    const move = (step: number) => setAt((i) => (i + step + known.current) % known.current);
    const timer = count > 1 ? setInterval(() => move(1), EACH) : 0;
    const onKey = (e: KeyboardEvent) => {
      const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
      if (step && known.current > 1) move(step);
      if (e.key === "Escape") invoke("end_show").catch(console.error);
      // Que no se mueva el foco del inicio, que está detrás
      e.stopImmediatePropagation();
      if (step) e.preventDefault();
    };
    window.addEventListener("keydown", onKey, true);
    return () => { clearInterval(timer); window.removeEventListener("keydown", onKey, true); };
  }, [count, at]);

  return (
    <div className="show">
      {photo.url && (
        <figure key={photo.url} style={{ backgroundImage: `url(${photo.back})` }}>
          <img alt="" src={photo.url} />
        </figure>
      )}
      {count > 1 && <p>{at + 1} de {count}</p>}
    </div>
  );
}
