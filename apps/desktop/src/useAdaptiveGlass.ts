import { useEffect, useRef } from "react";

const W = 64, H = 36;

/** Luz media (0 a 1) del fondo bajo un rectángulo, dado en fracciones de pantalla. */
function light(pixels: Uint8ClampedArray, x0: number, y0: number, x1: number, y1: number) {
  let sum = 0, count = 0;
  for (let y = Math.max(0, Math.floor(y0 * H)); y < Math.min(H, Math.ceil(y1 * H)); y++)
    for (let x = Math.max(0, Math.floor(x0 * W)); x < Math.min(W, Math.ceil(x1 * W)); x++) {
      const i = (y * W + x) * 4;
      sum += 0.2126 * pixels[i] + 0.7152 * pixels[i + 1] + 0.0722 * pixels[i + 2];
      count++;
    }
  return count ? sum / count / 255 : 0;
}

/** Cada cristal elige texto claro u oscuro según la parte de la foto que tiene detrás. */
export function useAdaptiveGlass(wallpaper: string) {
  const pixels = useRef<Uint8ClampedArray | null>(null);

  const apply = () => {
    for (const el of document.querySelectorAll<HTMLElement>(".glass")) {
      const r = el.getBoundingClientRect();
      const value = pixels.current
        ? light(pixels.current, r.left / innerWidth, r.top / innerHeight, r.right / innerWidth, r.bottom / innerHeight)
        : 0;
      el.dataset.tone = value > 0.58 ? "light" : "dark";
    }
  };

  useEffect(() => {
    pixels.current = null;
    if (!wallpaper) return apply();
    const img = new Image();
    const sample = () => {
      const canvas = document.createElement("canvas");
      canvas.width = W;
      canvas.height = H;
      const ctx = canvas.getContext("2d");
      if (!ctx || !img.width) return;
      // Mismo recorte que `background-size: cover`
      const scale = Math.max(innerWidth / img.width, innerHeight / img.height);
      const w = innerWidth / scale, h = innerHeight / scale;
      ctx.drawImage(img, (img.width - w) / 2, (img.height - h) / 2, w, h, 0, 0, W, H);
      pixels.current = ctx.getImageData(0, 0, W, H).data;
      apply();
    };
    img.onload = sample;
    img.src = wallpaper;
    window.addEventListener("resize", sample);
    return () => {
      img.onload = null;
      window.removeEventListener("resize", sample);
    };
  }, [wallpaper]);

  // Sin dependencias: los widgets cambian de sitio con cada edición
  useEffect(apply);
}
