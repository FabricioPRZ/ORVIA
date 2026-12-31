import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { News, Quote, Sports } from "./Feeds";
import { image, lookOf, startOf, type City, type Home, type Music, type Widget } from "./tv";
import { useChanged } from "./useTvEvents";

function Clock({ now }: { now: Date }) {
  return (
    <div className="card clock">
      <strong>{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</strong>
      <p>{now.toLocaleDateString("es", { weekday: "long", day: "numeric", month: "long" })}</p>
    </div>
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

type Day = { date: string; code: number; max: number; min: number; rise: string; set: string };
type Forecast = { now: number; code: number; days: Day[] };
type Sky = { city: City | null; forecast: Forecast | null; failed: boolean };

/** Un solo pedido para todos los widgets que usan el clima. */
function useSky(city: City | null, wanted: boolean): Sky {
  const [forecast, setForecast] = useState<Forecast | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setForecast(null);
    if (!city || !wanted) return;
    let live = true;
    const url = `https://api.open-meteo.com/v1/forecast?latitude=${city.latitude}&longitude=${city.longitude}`
      + "&current=temperature_2m,weather_code&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset"
      + "&forecast_days=5&timezone=auto";
    let timer = 0;
    const load = async () => {
      let next = 30 * 60_000;
      try {
        const r = await fetch(url);
        if (!r.ok) throw new Error(`clima: ${r.status}`);
        const { current, daily } = await r.json();
        if (!live) return;
        setForecast({
          now: current.temperature_2m, code: current.weather_code,
          days: daily.time.map((date: string, i: number) => ({
            date, code: daily.weather_code[i], max: daily.temperature_2m_max[i], min: daily.temperature_2m_min[i],
            rise: daily.sunrise[i], set: daily.sunset[i],
          })),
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
  }, [city?.latitude, city?.longitude, wanted]);

  return { city, forecast, failed };
}

function NoSky({ city, failed }: Sky) {
  if (!city) return <div className="card"><p>Elige tu ciudad desde el teléfono</p></div>;
  return <div className="card"><b>{city.name}</b><p>{failed ? "Sin datos del clima" : "Cargando clima…"}</p></div>;
}

function Weather(data: Sky) {
  const { city, forecast } = data;
  if (!city || !forecast) return <NoSky {...data} />;
  const [icon, label] = sky(forecast.code);
  const [today] = forecast.days;
  return (
    <div className="card weather">
      <svg viewBox="0 0 24 24" aria-hidden><path d={SKY[icon]} /></svg>
      <strong>{Math.round(forecast.now)}°</strong>
      <div>
        <b>{city.name}</b>
        <p>{label} · {Math.round(today.max)}° / {Math.round(today.min)}°</p>
      </div>
    </div>
  );
}

/** Fecha AAAA-MM-DD como día local, sin que la zona horaria la cambie. */
function day(date: string) {
  const [y, m, d] = date.split("-").map(Number);
  return new Date(y, m - 1, d);
}

function Days(data: Sky) {
  if (!data.city || !data.forecast) return <NoSky {...data} />;
  return (
    <div className="card forecast">
      {data.forecast.days.map(({ date, code, max, min }, i) => {
        const [icon, label] = sky(code);
        return (
          <div key={date}>
            <b>{i ? day(date).toLocaleDateString("es", { weekday: "short" }) : "hoy"}</b>
            <svg viewBox="0 0 24 24" role="img" aria-label={label}><path d={SKY[icon]} /></svg>
            <span>{Math.round(max)}°</span>
            <p>{Math.round(min)}°</p>
          </div>
        );
      })}
    </div>
  );
}

const MOONS = ["Luna nueva", "Luna creciente", "Cuarto creciente", "Gibosa creciente", "Luna llena", "Gibosa menguante", "Cuarto menguante", "Luna menguante"];

/** Edad de la Luna, de 0 a 1, desde una luna nueva conocida (6 de enero de 2000, 18:14 UTC). */
function moonAge(now: Date) {
  const cycles = (now.getTime() - Date.UTC(2000, 0, 6, 18, 14)) / 86_400_000 / 29.530588853;
  return cycles - Math.floor(cycles);
}

/** Parte iluminada vista desde el hemisferio norte: crece por la derecha. */
function moonShape(age: number) {
  const bulge = 9 * Math.cos(2 * Math.PI * age); // el borde de la sombra es media elipse
  const right = age < 0.5;
  return `M12 3A9 9 0 0 ${right ? 1 : 0} 12 21A${Math.abs(bulge)} 9 0 0 ${bulge > 0 === right ? 0 : 1} 12 3Z`;
}

function Sun({ sky: data, now }: { sky: Sky; now: Date }) {
  if (!data.city || !data.forecast) return <NoSky {...data} />;
  const [today] = data.forecast.days;
  const age = moonAge(now);
  // Open-Meteo da la hora de la ciudad: se muestra tal cual, sin convertirla
  const hour = (text: string) => { const [h, m] = text.slice(11).split(":").map(Number); return new Date(2000, 0, 1, h, m).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }); };
  return (
    <div className="card sun">
      <svg viewBox="0 0 24 24" aria-hidden><path d="M7 17a5 5 0 0 1 10 0M2 20.5h20M12 3v5M9 5.5 12 2.5l3 3M4.5 10.5 6 12M19.5 10.5 18 12" /></svg>
      <div><p>Amanece</p><b>{hour(today.rise)}</b></div>
      <svg viewBox="0 0 24 24" aria-hidden><path d="M7 17a5 5 0 0 1 10 0M2 20.5h20M12 2.5v5M9 5 12 8l3-3M4.5 10.5 6 12M19.5 10.5 18 12" /></svg>
      <div><p>Anochece</p><b>{hour(today.set)}</b></div>
      <svg className="moon" viewBox="0 0 24 24" aria-hidden><circle cx="12" cy="12" r="9" /><path d={moonShape(age)} /></svg>
      <div><p>Esta noche</p><b>{MOONS[Math.round(age * 8) % 8]}</b></div>
    </div>
  );
}

function Calendar({ now, event }: { now: Date; event: Home["countdown"] }) {
  const y = now.getFullYear(), m = now.getMonth();
  const before = (new Date(y, m, 1).getDay() + 6) % 7; // la semana empieza en lunes
  const total = new Date(y, m + 1, 0).getDate();
  const marked = event && day(event.date);
  return (
    <div className="card calendar">
      <b>{now.toLocaleDateString("es", { month: "long", year: "numeric" })}</b>
      <div>
        {["L", "M", "X", "J", "V", "S", "D"].map((d) => <small key={d}>{d}</small>)}
        {Array.from({ length: before }, (_, i) => <i key={`v${i}`} />)}
        {Array.from({ length: total }, (_, i) => {
          const special = marked && marked.getFullYear() === y && marked.getMonth() === m && marked.getDate() === i + 1;
          return <span key={i} className={i + 1 === now.getDate() ? "today" : special ? "marked" : ""}>{i + 1}</span>;
        })}
      </div>
    </div>
  );
}

function Clocks({ now, clocks }: { now: Date; clocks: Home["clocks"] }) {
  if (!clocks.length) return <div className="card"><p>Elige las ciudades desde el teléfono</p></div>;
  const read = (zone: string) => {
    try {
      const today = now.toLocaleDateString("es", { weekday: "long" }), there = now.toLocaleDateString("es", { weekday: "long", timeZone: zone });
      return [now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", timeZone: zone }), there === today ? "hoy" : there];
    } catch { return ["--:--", "zona desconocida"]; }
  };
  return (
    <div className="card clocks">
      {clocks.map(({ name, zone }) => {
        const [time, when] = read(zone);
        return <div key={zone + name}><p>{name}</p><b>{time}</b><p>{when}</p></div>;
      })}
    </div>
  );
}

function Tasks({ tasks }: { tasks: Home["tasks"] }) {
  if (!tasks.length) return <div className="card"><p>Escribe tu lista desde el teléfono</p></div>;
  const left = tasks.filter((t) => !t.done).length;
  return (
    <div className="card tasks">
      <b>{left ? `Pendientes: ${left}` : "Todo listo"}</b>
      <ul>
        {tasks.map((t, i) => (
          <li key={i} className={t.done ? "done" : ""}>
            <svg viewBox="0 0 24 24" aria-hidden><circle cx="12" cy="12" r="9" />{t.done && <path d="M8 12.2l2.8 2.8L16 9.5" />}</svg>
            <span>{t.text}</span>
          </li>
        ))}
      </ul>
    </div>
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

  if (!url) return <div className="card"><p>Añade fotos desde el teléfono</p></div>;
  return <div className="card photos"><img alt="" src={url} /></div>;
}

function Player({ music }: { music: Music | null }) {
  const now = music?.now;
  if (!now) return <div className="card"><p>{music ? `${music.app} está abierto` : "Abre Spotify para ver aquí tu música"}</p></div>;
  const act = (action: string) => () => { invoke("media", { action }).catch(console.error); };
  return (
    <div className="card music">
      {now.artwork && <img alt="" src={now.artwork} />}
      <div className="song">
        <b>{now.title}</b>
        <p>{now.artist}</p>
        <div className="keys">
          <button aria-label="Anterior" onClick={act("previous")}><svg viewBox="0 0 24 24"><path d="M7 6v12M18 6.5v11L9.5 12Z" /></svg></button>
          <button data-main aria-label={now.playing ? "Pausar" : "Reproducir"} onClick={act("toggle")}>
            <svg viewBox="0 0 24 24"><path d={now.playing ? "M9 6v12M15 6v12" : "M8 5.5v13L18.5 12Z"} /></svg>
          </button>
          <button aria-label="Siguiente" onClick={act("next")}><svg viewBox="0 0 24 24"><path d="M17 6v12M6 6.5v11L14.5 12Z" /></svg></button>
        </div>
      </div>
    </div>
  );
}

function Countdown({ event, now }: { event: Home["countdown"]; now: Date }) {
  if (!event) return <div className="card"><p>Elige una fecha desde el teléfono</p></div>;
  const left = startOf(event).getTime() - now.getTime();
  const [y, m, d] = event.date.split("-").map(Number);
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  const days = Math.round((Date.UTC(y, m - 1, d) - today) / 86_400_000);
  // El último día cuenta en horas y minutos
  if (left > 0 && left <= 86_400_000) {
    const minutes = Math.ceil(left / 60_000), h = Math.floor(minutes / 60);
    return (
      <div className="card countdown">
        <strong>{h}:{String(minutes % 60).padStart(2, "0")}</strong>
        <div><b>{h ? "horas" : "minutos"}</b><p>para {event.name}</p></div>
      </div>
    );
  }
  const label = days === 0 ? "¡Es hoy!" : Math.abs(days) === 1 ? "día" : "días";
  return (
    <div className="card countdown">
      {days !== 0 && <strong>{Math.abs(days)}</strong>}
      <div><b>{label}</b><p>{days < 0 ? "desde" : days ? "para" : ""} {event.name}</p></div>
    </div>
  );
}

type Props = { home: Home; now: Date; music: Music | null; inert: boolean };

const FROM_SKY: Widget["kind"][] = ["weather", "forecast", "sun"];

export function Widgets({ home, now, music, inert }: Props) {
  const { widgets } = lookOf(home);
  const data = useSky(home.city, widgets.some((w) => FROM_SKY.includes(w.kind)));
  const content = (kind: Widget["kind"]) => {
    switch (kind) {
      case "clock": return <Clock now={now} />;
      case "weather": return <Weather {...data} />;
      case "forecast": return <Days {...data} />;
      case "sun": return <Sun sky={data} now={now} />;
      case "calendar": return <Calendar now={now} event={home.countdown} />;
      case "clocks": return <Clocks now={now} clocks={home.clocks} />;
      case "tasks": return <Tasks tasks={home.tasks} />;
      case "photos": return <Photos />;
      case "music": return <Player music={music} />;
      case "countdown": return <Countdown event={home.countdown} now={now} />;
      case "news": return <News topics={home.topics} />;
      case "sports": return <Sports teams={home.teams} />;
      case "quote": return <Quote now={now} />;
      case "note": return <div className="card note"><p>{home.note || "Escribe una nota desde el teléfono"}</p></div>;
    }
  };
  return (
    <div className="stage" inert={inert}>
      {widgets.map((w) => (
        <aside
          key={w.kind}
          className={`widget ${w.size} glass${w.glass ? "" : " bare"}`}
          // El mismo porcentaje como posición y desplazamiento: 1 pega el widget al borde sin salirse
          style={{ left: `${w.x * 100}%`, top: `${w.y * 100}%`, translate: `${-w.x * 100}% ${-w.y * 100}%` }}
        >
          {content(w.kind)}
        </aside>
      ))}
    </div>
  );
}
