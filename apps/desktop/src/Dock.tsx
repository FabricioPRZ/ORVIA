import { Tile } from "./Tile";
import type { AppEntry, CatalogEntry } from "./tv";

const GEAR = "M12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7Zm7.4-2.5c.1-.6.1-1.4 0-2l2.1-1.6-2-3.5-2.5 1a8 8 0 0 0-1.7-1L14.9 3h-4l-.4 2.9a8 8 0 0 0-1.7 1l-2.5-1-2 3.5L4.5 11a8 8 0 0 0 0 2l-2.2 1.6 2 3.5 2.5-1a8 8 0 0 0 1.7 1l.4 2.9h4l.4-2.9a8 8 0 0 0 1.7-1l2.5 1 2-3.5L19.4 13Z";

type Props = {
  apps: AppEntry[];
  catalog: CatalogEntry[];
  inert: boolean;
  onOpen: (id: string, name: string) => void;
  onSettings: () => void;
};

export function Dock({ apps, catalog, inert, onOpen, onSettings }: Props) {
  const find = (app: AppEntry) =>
    catalog.find((e) => e.id === app.id || ("program" in app.target && e.flatpak === app.target.program));
  return (
    <nav className="glass dock" inert={inert}>
      {apps.map((app, i) => {
        const entry = find(app);
        return (
          <Tile key={app.id} name={app.name} icon={entry?.icon} color={entry?.color} first={i === 0}
            onOpen={() => onOpen(app.id, app.name)} />
        );
      })}
      <Tile name="Ajustes" icon={GEAR} first={!apps.length} onOpen={onSettings} />
    </nav>
  );
}
