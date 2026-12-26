import { useEffect, useState } from "react";

export const SECTIONS = ["Películas", "Series", "Música", "Biblioteca", "Ajustes"] as const;
export type Section = (typeof SECTIONS)[number];

type Props = { last: Section; onOpen: (section: Section) => void };

export default function Home({ last, onOpen }: Props) {
  const [now, setNow] = useState(new Date());

  useEffect(() => {
    const id = setInterval(() => setNow(new Date()), 5000);
    return () => clearInterval(id);
  }, []);

  return (
    <>
      <header>
        <h1>ORVIA</h1>
        <time>{now.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}</time>
      </header>
      <nav className="cards" aria-label="Secciones">
        {SECTIONS.map((s) => (
          <button key={s} className="card" autoFocus={s === last} onClick={() => onOpen(s)}>
            {s}
          </button>
        ))}
      </nav>
    </>
  );
}