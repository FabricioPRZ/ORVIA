import { useEffect, useRef } from "react";

const W = 64, H = 36;
/** Tamaño de la foto desenfocada: al ampliarla a toda la pantalla ya sale suave. */
const FW = 160, FH = 90;

/** Foto desenfocada y algo más viva, como la vería un cristal esmerilado. */
function frost(ctx: CanvasRenderingContext2D) {
  const picture = ctx.getImageData(0, 0, FW, FH);
  const { data } = picture;
  const radius = 2, line = new Float32Array(Math.max(FW, FH));
  // Tres pasadas de media en cada dirección equivalen a un desenfoque gaussiano
  const pass = (count: number, length: number, step: number, jump: number) => {
    for (let n = 0; n < count; n++)
      for (let c = 0; c < 3; c++) {
        const at = (i: number) => (n * jump + Math.min(length - 1, Math.max(0, i)) * step) * 4 + c;
        for (let i = 0; i < length; i++) {
          let sum = 0;
          for (let r = -radius; r <= radius; r++) sum += data[at(i + r)];
          line[i] = sum / (2 * radius + 1);
        }
        for (let i = 0; i < length; i++) data[at(i)] = line[i];
      }
  };
  for (let i = 0; i < 3; i++) {
    pass(FH, FW, 1, FW);
    pass(FW, FH, FW, 1);
  }
  for (let i = 0; i < data.length; i += 4) {
    const grey = 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
    for (let c = 0; c < 3; c++) data[i + c] = grey + (data[i + c] - grey) * 1.5;
  }
  ctx.putImageData(picture, 0, 0);
  return ctx.canvas.toDataURL();
}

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
      el.style.setProperty("--x", `${-r.left}px`);
      el.style.setProperty("--y", `${-r.top}px`);
      const value = pixels.current
        ? light(pixels.current, r.left / innerWidth, r.top / innerHeight, r.right / innerWidth, r.bottom / innerHeight)
        : 0;
      el.dataset.tone = value > 0.58 ? "light" : "dark";
    }
  };

  useEffect(() => {
    pixels.current = null;
    const root = document.documentElement.style;
    if (!wallpaper) {
      root.removeProperty("--frost");
      return apply();
    }
    const img = new Image();
    const sample = () => {
      if (!img.width) return;
      // Mismo recorte que `background-size: cover`
      const scale = Math.max(innerWidth / img.width, innerHeight / img.height);
      const w = innerWidth / scale, h = innerHeight / scale;
      const draw = (width: number, height: number) => {
        const canvas = document.createElement("canvas");
        canvas.width = width;
        canvas.height = height;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        ctx?.drawImage(img, (img.width - w) / 2, (img.height - h) / 2, w, h, 0, 0, width, height);
        return ctx;
      };
      pixels.current = draw(W, H)?.getImageData(0, 0, W, H).data ?? null;
      const small = draw(FW, FH);
      if (small) root.setProperty("--frost", `url(${frost(small)})`);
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
  const sizes = useRef<ResizeObserver | null>(null);
  useEffect(() => {
    apply();
    // Un widget también crece solo, al llegar sus datos
    sizes.current ??= new ResizeObserver(apply);
    for (const el of document.querySelectorAll(".glass")) sizes.current.observe(el);
  });
  useEffect(() => {
    // Un widget o panel que acaba de moverse
    const settle = (e: Event) => { if ((e.target as Element).matches?.(".glass")) apply(); };
    window.addEventListener("transitionend", settle);
    window.addEventListener("animationend", settle);
    return () => {
      sizes.current?.disconnect();
      sizes.current = null;
      window.removeEventListener("transitionend", settle);
      window.removeEventListener("animationend", settle);
    };
  }, []);
}
