import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Team } from "./tv";

type Headline = { title: string; source: string; date: string };
type Side = { id: string; name: string; logo: string | null; score: string | null };
type Game = { date: string; when: "before" | "live" | "over"; clock: string; home: Side; away: Side };

const MINUTE = 60_000;

/** Pasa de una cosa a la siguiente cada cierto tiempo, sin fin. */
function useTurn(count: number, seconds: number) {
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    if (count < 2) return;
    const id = setInterval(() => setTurn((t) => t + 1), seconds * 1000);
    return () => clearInterval(id);
  }, [count, seconds]);
  return count ? turn % count : 0;
}

/** Vuelve a pedir los datos según lo que diga `load`: los minutos hasta la próxima vez. */
function useReload(key: string, load: (live: () => boolean) => Promise<number>) {
  useEffect(() => {
    let live = true, timer = 0;
    const run = async () => {
      const wait = await load(() => live).catch((e) => { console.error(e); return 2; });
      if (live) timer = window.setTimeout(run, wait * MINUTE);
    };
    run();
    return () => { live = false; clearTimeout(timer); };
  }, [key]);
}

function Dots({ count, at }: { count: number; at: number }) {
  if (count < 2) return null;
  return <div className="dots" aria-hidden>{Array.from({ length: count }, (_, i) => <i key={i} className={i === at ? "on" : ""} />)}</div>;
}

function ago(date: string) {
  const minutes = Math.round((Date.now() - new Date(date).getTime()) / MINUTE);
  if (!Number.isFinite(minutes) || minutes < 0) return "";
  if (minutes < 60) return `hace ${Math.max(1, minutes)} min`;
  return minutes < 48 * 60 ? `hace ${Math.round(minutes / 60)} h` : `hace ${Math.round(minutes / 1440)} días`;
}

export function News({ topics }: { topics: string[] }) {
  const [lists, setLists] = useState<Record<string, Headline[]>>({});
  const [failed, setFailed] = useState(false);
  useReload(topics.join("\n"), async (live) => {
    if (!topics.length) return 60;
    const results = await Promise.allSettled(topics.map((topic) => invoke<Headline[]>("news", { topic })));
    if (!live()) return 60;
    // Un tema que falló conserva lo que ya tenía
    setLists((old) => Object.fromEntries(topics.map((t, i) => {
      const r = results[i];
      return [t, r.status === "fulfilled" ? r.value : old[t] ?? []];
    })));
    const wrong = results.some((r) => r.status === "rejected");
    setFailed(wrong);
    return wrong ? 3 : 25;
  });

  // Una de cada tema y luego la segunda de cada uno: así se alternan
  const most = Math.max(0, ...topics.map((t) => lists[t]?.length ?? 0));
  const items = Array.from({ length: most }, (_, i) => topics.flatMap((topic) => (lists[topic]?.[i] ? [{ topic, ...lists[topic][i] }] : []))).flat();
  const at = useTurn(items.length, 12);
  if (!topics.length) return <div className="card"><p>Elige tus temas desde el teléfono</p></div>;
  const item = items[at];
  if (!item) return <div className="card"><b>Noticias</b><p>{failed ? "Sin conexión con las noticias" : Object.keys(lists).length ? "Nada nuevo en estos días" : "Buscando noticias…"}</p></div>;
  return (
    <div className="card news">
      <div key={at} className="turn">
        <small>{item.topic}</small>
        <b>{item.title}</b>
        <p>{[item.source, ago(item.date)].filter(Boolean).join(" · ")}</p>
      </div>
      <Dots count={topics.length} at={topics.indexOf(item.topic)} />
    </div>
  );
}

function when(game: Game) {
  if (game.when === "live") return game.clock ? `En vivo · ${game.clock}` : "En vivo";
  const date = new Date(game.date), today = new Date();
  const days = Math.round((new Date(date).setHours(0, 0, 0, 0) - today.setHours(0, 0, 0, 0)) / 86_400_000);
  const day = { "-1": "Ayer", 0: "Hoy", 1: "Mañana" }[days] ?? date.toLocaleDateString("es", { weekday: "short", day: "numeric", month: "short" });
  return game.when === "over" ? `Final · ${day}` : `${day}, ${date.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}`;
}

function Badge({ side }: { side: Side }) {
  const [broken, setBroken] = useState(false);
  return (
    <div className="side">
      {side.logo && !broken ? <img alt="" src={side.logo} onError={() => setBroken(true)} /> : <i>{side.name.slice(0, 1)}</i>}
      <span>{side.name}</span>
    </div>
  );
}

export function Sports({ teams }: { teams: Team[] }) {
  const [games, setGames] = useState<Record<string, Game[]>>({});
  const [failed, setFailed] = useState(false);
  const keyOf = (t: Team) => `${t.league}/${t.id}`;
  useReload(teams.map(keyOf).join("\n"), async (live) => {
    if (!teams.length) return 60;
    // Un pedido por liga, aunque tenga varios equipos
    const leagues = [...new Set(teams.map((t) => t.league))];
    let wrong = false, near = false;
    const found: Record<string, Game[]> = {};
    await Promise.all(leagues.map(async (league) => {
      const mine = teams.filter((t) => t.league === league);
      try {
        const lists = await invoke<Game[][]>("games", { league, teams: mine.map((t) => t.id) });
        mine.forEach((t, i) => { found[keyOf(t)] = lists[i]; });
        near ||= lists.flat().some((g) => g.when === "live" || (g.when === "before" && new Date(g.date).getTime() - Date.now() < 10 * MINUTE));
      } catch (e) {
        console.error(e);
        wrong = true;
      }
    }));
    if (!live()) return 60;
    setGames((old) => ({ ...old, ...found }));
    setFailed(wrong);
    return wrong || near ? 2 : 30;
  });

  const items = teams.flatMap((team): { team: Team; game: Game | null }[] => {
    const list = games[keyOf(team)];
    if (!list) return [];
    return list.length ? list.map((game) => ({ team, game })) : [{ team, game: null }];
  });
  const at = useTurn(items.length, 9);
  if (!teams.length) return <div className="card"><p>Elige tus equipos desde el teléfono</p></div>;
  const item = items[at];
  if (!item) return <div className="card"><b>Deportes</b><p>{failed ? "Sin conexión con los resultados" : "Buscando partidos…"}</p></div>;
  const { team, game } = item;
  return (
    <div className="card sports">
      <div key={at} className="turn">
        {game ? (
          <>
            <small className={game.when}>{when(game)}</small>
            <div className="match">
              <Badge side={game.home} />
              <strong>{game.when === "before" ? "vs" : `${game.home.score ?? "–"} - ${game.away.score ?? "–"}`}</strong>
              <Badge side={game.away} />
            </div>
          </>
        ) : (
          <><b>{team.name}</b><p>Sin partidos en estos días</p></>
        )}
      </div>
      <Dots count={teams.length} at={teams.indexOf(team)} />
    </div>
  );
}

/** Refranes populares: no llevan autor porque nadie sabe quién los dijo primero. */
const SAYINGS = [
  "A quien madruga, Dios le ayuda.", "Más vale tarde que nunca.", "El que persevera, alcanza.", "Poco a poco se llega lejos.",
  "No hay mal que por bien no venga.", "Quien no arriesga, no gana.", "Más vale maña que fuerza.", "La práctica hace al maestro.",
  "Después de la tormenta llega la calma.", "Querer es poder.", "Roma no se hizo en un día.", "Más vale prevenir que lamentar.",
  "Obras son amores, y no buenas razones.", "Cada día trae su afán.", "Nunca es tarde si la dicha es buena.", "Grano a grano, llena la gallina el buche.",
  "El que busca, encuentra.", "A mal tiempo, buena cara.", "Haz bien y no mires a quién.", "La unión hace la fuerza.",
  "Quien siembra, cosecha.", "Lo que bien se aprende, nunca se olvida.", "Vísteme despacio, que tengo prisa.", "El que canta, su mal espanta.",
  "Más hace el que quiere que el que puede.", "Hoy por ti, mañana por mí.", "Al mal paso, darle prisa.", "Barriga llena, corazón contento.",
  "Cuentas claras, amistades largas.", "Donde hay voluntad, hay un camino.", "No dejes para mañana lo que puedas hacer hoy.",
];

export function Quote({ now }: { now: Date }) {
  const day = Math.floor((now.getTime() - now.getTimezoneOffset() * MINUTE) / 86_400_000);
  return <div className="card quote"><b>{SAYINGS[day % SAYINGS.length]}</b><p>Refrán popular</p></div>;
}
