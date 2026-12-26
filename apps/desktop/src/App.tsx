import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

const THEMES = ["midnight", "minimal"] as const;
type Theme = (typeof THEMES)[number];
type AppInfo = { name: string; version: string };

export default function App() {
  const [info, setInfo] = useState<AppInfo>();
  const [theme, setTheme] = useState<Theme>("midnight");
  const [error, setError] = useState("");

  useEffect(() => {
    invoke<AppInfo>("app_info").then(setInfo).catch((e) => setError(String(e)));
    invoke<{ theme: Theme }>("get_preferences")
      .then((p) => setTheme(p.theme))
      .catch((e) => setError(String(e)));
  }, []);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  async function changeTheme(next: Theme) {
    try {
      await invoke("set_theme", { theme: next });
      setTheme(next);
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <main>
      <h1>{info?.name ?? "ORVIA"}</h1>
      <p>Versión {info?.version ?? "…"}</p>
      <div role="group" aria-label="Tema">
        {THEMES.map((t) => (
          <button key={t} aria-pressed={t === theme} onClick={() => changeTheme(t)}>
            {t}
          </button>
        ))}
      </div>
      {error && <p role="alert">{error}</p>}
    </main>
  );
}