import type { CSSProperties } from "react";

type Props = {
  name: string;
  icon?: string | null;
  color?: string | null;
  first?: boolean;
  onOpen: () => void;
};

/** Icono de una app. Al enfocarla se ilumina con su color de marca. */
export function Tile({ name, icon, color, first, onOpen }: Props) {
  return (
    <button
      className="tile"
      autoFocus={first}
      aria-label={name}
      data-brand={color ? "" : undefined}
      style={color ? ({ "--brand": color } as CSSProperties) : undefined}
      onClick={onOpen}
      onFocus={(e) => {
        // Después del foco: el desplazamiento propio del navegador anularía este
        const tile = e.currentTarget;
        requestAnimationFrame(() => tile.scrollIntoView({ inline: "center", block: "nearest", behavior: "smooth" }));
      }}
    >
      <span className="face">
        {icon ? <svg viewBox="0 0 24 24" aria-hidden><path d={icon} fillRule="evenodd" /></svg> : <b>{name}</b>}
      </span>
      <small>{name}</small>
    </button>
  );
}
