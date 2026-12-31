import { useMemo, type CSSProperties } from "react";
import { svg, type Effect } from "./tv";

/** Números que parecen al azar pero salen siempre iguales. */
function random(seed: number) {
  return () => { seed = (seed * 16807) % 2147483647; return seed / 2147483647; };
}

const SIZE = 480;
/** Cuadro que se repite por toda la pantalla: se dibuja una vez y solo se desplaza. */
function tile(count: number, seed: number, draw: (x: number, y: number, r: number) => string) {
  const next = random(seed);
  const shapes = Array.from({ length: count }, () => draw(20 + next() * (SIZE - 40), 20 + next() * (SIZE - 40), next())).join("");
  return `url("${svg(`<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" fill="#fff">${shapes}</svg>`)}")`;
}

const flake = (big: number) => (x: number, y: number, r: number) =>
  `<circle cx="${x}" cy="${y}" r="${big * (0.6 + r)}" opacity="${0.5 + r / 2}"/>`;
const drop = (long: number) => (x: number, y: number, r: number) =>
  `<path d="M${x} ${y}l-${long * 0.12} ${long}" stroke="#fff" stroke-width="1.4" stroke-linecap="round" opacity="${0.25 + r * 0.35}"/>`;

type Layer = { image: string; time: number; drift?: number };
const LAYERS: Record<"snow" | "rain" | "stars", () => Layer[]> = {
  snow: () => [
    { image: tile(26, 7, flake(1.3)), time: 34, drift: -1 },
    { image: tile(16, 99, flake(2.2)), time: 22, drift: 1 },
    { image: tile(8, 1234, flake(3.6)), time: 14, drift: 1 },
  ],
  rain: () => [
    { image: tile(34, 5, drop(20)), time: 1.5 },
    { image: tile(20, 77, drop(34)), time: 0.9 },
  ],
  stars: () => [
    { image: tile(46, 3, flake(0.8)), time: 0 },
    { image: tile(16, 21, flake(1.2)), time: 5 },
    { image: tile(14, 42, flake(1.3)), time: 7 },
  ],
};

const GLOWS = ["#ffd9a0", "#8fe3d6", "#ffb3a1", "#a9d8ff", "#ffe9c4", "#b9f0c0"];

/** Movimiento suave sobre el fondo. Solo cambian posición y opacidad, que la tarjeta gráfica resuelve sola. */
export function Motion({ effect }: { effect: Effect }) {
  const layers = useMemo(() => (effect === "none" || effect === "lights" ? [] : LAYERS[effect]()), [effect]);
  if (effect === "none") return null;
  if (effect === "lights") {
    const next = random(11);
    return (
      <div className="motion lights" aria-hidden>
        {GLOWS.map((color, i) => (
          <i key={i} style={{
            left: `${next() * 90}%`, top: `${next() * 80}%`, width: `${14 + next() * 16}vw`,
            background: `radial-gradient(closest-side, ${color}, transparent)`,
            animationDuration: `${14 + next() * 14}s`, animationDelay: `${-next() * 20}s`,
          } as CSSProperties} />
        ))}
      </div>
    );
  }
  return (
    <div className={`motion ${effect}`} aria-hidden>
      {layers.map(({ image, time, drift = 0 }, i) => (
        <i key={i} style={{ backgroundImage: image, animationDuration: `${time}s`, "--drift": `${drift * SIZE}px` } as CSSProperties} />
      ))}
    </div>
  );
}
