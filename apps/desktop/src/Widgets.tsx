import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { image, type City, type Home } from "./tv";
import { useChanged } from "./useTvEvents";

function Clock({ now }: { now: Date }) {
  return (
    <aside className="glass widget clock">
      <strong>{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</strong>
      <p>{now.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</p>
    </aside>
  );
}

const CLOUD = "M7 17h10a4 4 0 0 0 .6-8A6 6 0 0 0 6 10.5 3.3 3.3 0 0 0 7 17Z";
const SKY = {
  sun: "M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10ZM12 1v2.5M12 20.5V23M1 12h2.5M20.5 12H23M4.2 4.2 6 6M18 18l1.8 1.8M4.2 19.8 6 18M18 6l1.8-1.8",
  cloud: CLOUD,
  fog: `${CLOUD}M5 21h14`,
  rain: `${CLOUD}M8 20l-1 2.5M12.5 20l-1 2.5M17 20l-1 2.5`,
  snow: `${CLOUD}M8 21h.01M12 22.5h.01M16 21h.01`,
  storm: `${CLOUD}M13 14l-2.5 4h3l-2 4.5`,
};

/** Códigos WMO que devuelve Open-Meteo. */
function sky(code: number): [keyof typeof SKY, string] {
  if (code === 0) return ["sun", "Despejado"];
  if (code <= 2) return ["sun", "Algo nublado"];
  if (code === 3) return ["cloud", "Nublado"];
  if (code <= 48) return ["fog", "Niebla"];
  if (code <= 57) return ["rain", "Llovizna"];
  if (code <= 67) return ["rain", "Lluvia"];
  if (code <= 77) return ["snow", "Nieve"];
  if (code <= 82) return ["rain", "Chubascos"];
  if (code <= 86) return ["snow", "Nieve"];
  return ["storm", "Tormenta"];
}

type Forecast = { now: number; code: number; max: number; min: number };

function Weather({ city }: { city: City | null }) {
  const [forecast, setForecast] = useState<Forecast | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setForecast(null);
    if (!city) return;
    let live = true;
    const url = `https://api.open-meteo.com/v1/forecast?latitude=${city.latitude}&longitude=${city.longitude}`
      + "&current=temperature_2m,weather_code&daily=temperature_2m_max,temperature_2m_min&forecast_days=1&timezone=auto";
    let timer = 0;
    const load = async () => {
      let next = 30 * 60_000;
      try {
        const r = await fetch(url);
        if (!r.ok) throw new Error(`clima: ${r.status}`);
        const d = await r.json();
        if (!live) return;
        setForecast({
          now: d.current.temperature_2m, code: d.current.weather_code,
          max: d.daily.temperature_2m_max[0], min: d.daily.temperature_2m_min[0],
        });
        setFailed(false);
      } catch (e) {
        console.error(e);
        if (!live) return;
        setFailed(true); // se conserva el último dato
        next = 60_000;
      }
      timer = window.setTimeout(load, next);
    };
    load();
    return () => { live = false; clearTimeout(timer); };
  }, [city?.latitude, city?.longitude]);

  if (!city) return <aside className="glass widget"><p>Elige tu ciudad desde el teléfono</p></aside>;
  if (!forecast)
    return <aside className="glass widget"><b>{city.name}</b><p>{failed ? "Sin datos del clima" : "Cargando clima…"}</p></aside>;
  const [icon, label] = sky(forecast.code);
  return (
    <aside className="glass widget weather">
      <svg viewBox="0 0 24 24" aria-hidden><path d={SKY[icon]} /></svg>
      <strong>{Math.round(forecast.now)}°</strong>
      <div>
        <b>{city.name}</b>
        <p>{label} · {Math.round(forecast.max)}° / {Math.round(forecast.min)}°</p>
      </div>
    </aside>
  );
}

function Photos() {
  const [ids, setIds] = useState<number[]>([]);
  const [index, setIndex] = useState(0);
  const [url, setUrl] = useState("");
  const load = useCallback(() => { invoke<number[]>("photos").then(setIds).catch(console.error); }, []);
  useChanged("photos", load);
  useEffect(load, [load]);

  useEffect(() => {
    if (ids.length < 2) return;
    const timer = setInterval(() => setIndex((i) => i + 1), 12_000);
    return () => clearInterval(timer);
  }, [ids.length]);

  const id = ids.length ? ids[index % ids.length] : null;
  useEffect(() => {
    if (id === null) return setUrl("");
    let live = true, current = "";
    image("photo", { id }).then((next) => {
      current = next;
      if (live) setUrl(next);
      else URL.revokeObjectURL(next);
    }).catch(console.error);
    return () => { live = false; if (current) setTimeout(() => URL.revokeObjectURL(current), 2000); };
  }, [id]);

  if (!url) return <aside className="glass widget"><p>Añade fotos desde el teléfono</p></aside>;
  return <aside className="glass widget photos"><img alt="" src={url} /></aside>;
}

export function Widgets({ home, now }: { home: Home; now: Date }) {
  return (
    <div className="widgets">
      {home.widgets.map((kind) => {
        if (kind === "clock") return <Clock key={kind} now={now} />;
        if (kind === "weather") return <Weather key={kind} city={home.city} />;
        if (kind === "photos") return <Photos key={kind} />;
        return <aside key={kind} className="glass widget note"><p>{home.note || "Escribe una nota desde el teléfono"}</p></aside>;
      })}
    </div>
  );
}
