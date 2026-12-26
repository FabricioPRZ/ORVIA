import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Home, { type Section } from "./Home";
import { useSpatialNavigation } from "./useSpatialNavigation";
import Remote from "./Remote";
import "./App.css";

const toggleFullscreen = () => invoke<boolean>("toggle_fullscreen");

export default function App() {
  const [version, setVersion] = useState("…");
  const [section, setSection] = useState<Section | null>(null);
  const [last, setLast] = useState<Section>("Películas");
  const [tv, setTv] = useState(false);
  useSpatialNavigation();

  const toggleTv = () => toggleFullscreen().then(setTv).catch(console.error);

  useEffect(() => {
    invoke<{ version: string }>("app_info")
      .then((i) => setVersion(i.version))
      .catch(console.error);
    invoke<boolean>("get_fullscreen").then(setTv).catch(console.error);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setSection(null);
      if (e.key === "F11" && !e.repeat) {
        e.preventDefault();
        toggleFullscreen().then(setTv).catch(console.error);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    document.documentElement.dataset.mode = tv ? "tv" : "desktop";
  }, [tv]);

  function open(next: Section) {
    setLast(next);
    setSection(next);
  }

  return (
    <main>
      {section === null ? (
        <Home last={last} onOpen={open} />
      ) : (
        <section>
          <button autoFocus onClick={() => setSection(null)}>← Inicio</button>
          <h2>{section}</h2>
          <p>{section === "Ajustes" ? `Versión ${version}` : "Próximamente."}</p>
          {section === "Ajustes" && (
            <button aria-pressed={tv} onClick={toggleTv}>Modo TV (F11)</button>
          )}
          {section === "Ajustes" && <Remote />} 
        </section>
      )}
    </main>
  );
}