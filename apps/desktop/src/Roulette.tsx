import { useEffect, useMemo, useState } from "react";

type Props = { options: string[]; canOpen: (name: string) => boolean; onOpen: (name: string) => void; onClose: () => void };

/** Sorteo a la vista de todos: recorre las opciones cada vez más despacio hasta la elegida. */
export function Roulette({ options, canOpen, onOpen, onClose }: Props) {
  const winner = useMemo(() => Math.floor(Math.random() * options.length), [options]);
  const [at, setAt] = useState(0);
  const [done, setDone] = useState(false);

  useEffect(() => {
    const turns = Math.max(2, Math.ceil(18 / options.length));
    const last = turns * options.length + winner;
    let step = 0, timer = 0;
    setAt(0);
    setDone(false);
    const next = () => {
      if (step === last) return setDone(true);
      step++;
      setAt(step % options.length);
      const left = last - step;
      timer = window.setTimeout(next, left > 12 ? 70 : 70 + (12 - left) ** 2 * 4);
    };
    timer = window.setTimeout(next, 500);
    return () => clearTimeout(timer);
  }, [options, winner]);

  const name = options[at];
  return (
    <section className={`roulette${done ? " done" : ""}`} aria-live="polite">
      <p>{done ? "Hoy toca" : "¿Qué vemos?"}</p>
      <h1>{name}</h1>
      <ul aria-hidden>{options.map((option, i) => <li key={i} className={i === at ? "on" : ""}>{option}</li>)}</ul>
      {done && (
        <div>
          {canOpen(name) && <button autoFocus onClick={() => onOpen(name)}>Abrir {name}</button>}
          <button autoFocus={!canOpen(name)} onClick={onClose}>Cerrar</button>
        </div>
      )}
    </section>
  );
}
