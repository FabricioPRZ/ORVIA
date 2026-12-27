import { Tile } from "./Tile";
import type { CatalogEntry } from "./tv";

type Props = { catalog: CatalogEntry[]; onOpen: (id: string, name: string) => void };

export function Cinema({ catalog, onOpen }: Props) {
  return (
    <section className="cinema">
      <h1>Cine</h1>
      <p>Películas y series gratis, con anuncios o de dominio público. La oferta cambia según el país.</p>
      <div className="grid">
        {catalog.filter((e) => e.kind === "free").map((e, i) => (
          <Tile key={e.id} name={e.name} icon={e.icon} color={e.color} first={i === 0} onOpen={() => onOpen(e.id, e.name)} />
        ))}
      </div>
    </section>
  );
}
