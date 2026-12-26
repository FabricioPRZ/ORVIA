import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

type Status = { url: string; code: string | null; qr: string | null; pending: string | null };

export default function Remote() {
  const [status, setStatus] = useState<Status | null>(null);
  const [error, setError] = useState("");

  const run = (command: string, args?: Record<string, unknown>) =>
    invoke<Status | null>(command, args)
      .then((next) => { setStatus(next); setError(""); })
      .catch((e) => setError(String(e)));

  useEffect(() => {
    run("remote_status");
    const id = setInterval(() => run("remote_status"), 1000);
    return () => clearInterval(id);
  }, []);

  return (
    <div>
      <button aria-pressed={status !== null} onClick={() => run("toggle_remote")}>
        Control remoto
      </button>
      {status && (
        <>
          <p>{status.url}</p>
          {status.qr && (
            <>
              <img alt="QR de vinculación" src={`data:image/svg+xml;utf8,${encodeURIComponent(status.qr)}`} />
              <p>Código: <strong>{status.code}</strong></p>
            </>
          )}
          {status.pending && (
            <div role="alert">
              <p>¿Permitir a “{status.pending}”?</p>
              <button onClick={() => run("decide_pairing", { accept: true })}>Aceptar</button>
              <button onClick={() => run("decide_pairing", { accept: false })}>Rechazar</button>
            </div>
          )}
          <button onClick={() => run("new_pairing_code")}>Nuevo código</button>
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}