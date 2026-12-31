import { Tile } from "./Tile";
import type { AppEntry, CatalogEntry } from "./tv";

const GEAR = "M12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7Zm7.4-2.5c.1-.6.1-1.4 0-2l2.1-1.6-2-3.5-2.5 1a8 8 0 0 0-1.7-1L14.9 3h-4l-.4 2.9a8 8 0 0 0-1.7 1l-2.5-1-2 3.5L4.5 11a8 8 0 0 0 0 2l-2.2 1.6 2 3.5 2.5-1a8 8 0 0 0 1.7 1l.4 2.9h4l.4-2.9a8 8 0 0 0 1.7-1l2.5 1 2-3.5L19.4 13Z";

const CLOCK = "M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19Zm0 2a7.5 7.5 0 1 1 0 15 7.5 7.5 0 0 1 0-15Zm-1 2.7v5.3l4.3 2.6 1-1.6-3.4-2.1V7.2Z";

type Props = {
  apps: AppEntry[];
  catalog: CatalogEntry[];
  inert: boolean;
  onOpen: (id: string, name: string) => void;
  onRecents: (() => void) | null;
  onSettings: () => void;
};

export function Dock({ apps, catalog, inert, onOpen, onRecents, onSettings }: Props) {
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
      {onRecents && <Tile name="Seguir viendo" icon={CLOCK} onOpen={onRecents} />}
      <Tile name="Ajustes" icon={GEAR} first={!apps.length} onOpen={onSettings} />
    </nav>
  );
}
