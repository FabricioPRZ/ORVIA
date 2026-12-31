import { useEffect, useRef, useState } from "react";
import { startOf, type Event } from "./tv";

type Spark = { x: number; y: number; vx: number; vy: number; life: number; color: string };
const COLORS = ["#ffd166", "#ff6b5e", "#4fd1c5", "#7fd6ff", "#ffffff", "#9be564"];
/** El lienzo es más pequeño que la pantalla: un equipo modesto lo dibuja sin esfuerzo. */
const W = 640, H = 360;

function Fireworks() {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const ctx = ref.current?.getContext("2d");
    if (!ctx) return;
    let sparks: Spark[] = [], frame = 0, last = performance.now(), wait = 0;
    const burst = () => {
      const x = W * (0.12 + Math.random() * 0.76), y = H * (0.12 + Math.random() * 0.42);
      const color = COLORS[Math.floor(Math.random() * COLORS.length)], power = 60 + Math.random() * 70;
      for (let i = 0; i < 46; i++) {
        const angle = (i / 46) * Math.PI * 2, speed = power * (0.55 + Math.random() * 0.45);
        sparks.push({ x, y, vx: Math.cos(angle) * speed, vy: Math.sin(angle) * speed, life: 1, color: i % 5 ? color : "#fff" });
      }
    };
    const draw = (now: number) => {
      frame = requestAnimationFrame(draw);
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      if ((wait -= dt) <= 0) { burst(); wait = 0.15 + Math.random() * 0.4; }
      // Lo anterior se apaga poco a poco y deja estela
      ctx.globalCompositeOperation = "destination-out";
      ctx.fillStyle = `rgb(0 0 0 / ${Math.min(1, dt * 7)})`;
      ctx.fillRect(0, 0, W, H);
      ctx.globalCompositeOperation = "lighter";
      sparks = sparks.filter((s) => (s.life -= dt * 0.6) > 0);
      for (const s of sparks) {
        s.x += s.vx * dt;
        s.y += s.vy * dt;
        s.vx *= 1 - dt * 1.1;
        s.vy = s.vy * (1 - dt * 1.1) + 38 * dt;
        ctx.globalAlpha = Math.min(1, s.life * 1.6);
        ctx.fillStyle = s.color;
        ctx.fillRect(s.x, s.y, 2.2, 2.2);
      }
      ctx.globalAlpha = 1;
    };
    for (let i = 0; i < 3; i++) burst();
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, []);
  return <canvas ref={ref} width={W} height={H} aria-hidden />;
}

const AFTER = 45_000;

/** Último minuto de la cuenta regresiva a pantalla completa y fiesta al llegar a cero. */
export function Party({ event, target, onClose }: { event: Event | null; target: number; onClose: () => void }) {
  const [left, setLeft] = useState(target - Date.now());
  useEffect(() => {
    let timer = 0;
    const tick = () => {
      const now = target - Date.now();
      if (now < -AFTER) return onClose();
      setLeft(now);
      // El siguiente cambio de segundo, para que el número no se retrase
      timer = window.setTimeout(tick, now > 0 ? now % 1000 + 5 : 1000);
    };
    tick();
    return () => clearTimeout(timer);
  }, [target, onClose]);

  const seconds = Math.ceil(left / 1000);
  return (
    <div className={`party${seconds > 0 ? "" : " done"}`} role="status">
      {seconds > 0 ? (
        <>
          <p>{event?.name ?? "Cuenta regresiva"}</p>
          <strong key={seconds} className={seconds <= 10 ? "last" : ""}>{seconds}</strong>
        </>
      ) : (
        <>
          <Fireworks />
          <h1>{event?.message || event?.name || "¡Felicidades!"}</h1>
        </>
      )}
    </div>
  );
}

/** Momento de la fiesta: la hora de la cuenta regresiva cuando falta un minuto, o una prueba de diez segundos. */
export function useParty(event: Event | null, free: boolean) {
  const [target, setTarget] = useState<number | null>(null);
  useEffect(() => {
    if (!event?.show || !free) return;
    const at = startOf(event).getTime(), wait = at - 60_000 - Date.now();
    // Más de un día no cabe bien en un temporizador, y el equipo pudo dormirse: se mira cada poco
    if (at + AFTER < Date.now()) return;
    if (wait <= 0) return setTarget(at);
    const id = setInterval(() => { if (Date.now() >= at - 60_000) setTarget(at); }, 500);
    return () => clearInterval(id);
  }, [event?.show, event?.date, event?.time, free]);
  return [target, setTarget] as const;
}
