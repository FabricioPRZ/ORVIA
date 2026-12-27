import { svg, type RemoteInfo } from "./tv";

type Props = { remote: RemoteInfo | null; waiting: boolean; message: string | null };

function Step({ qr, title, children }: { qr: string | null; title: string; children: React.ReactNode }) {
  return (
    <div className="step">
      {qr && <img alt="" src={svg(qr)} />}
      <div>
        <strong>{title}</strong>
        {children}
      </div>
    </div>
  );
}

export function RemoteCard({ remote, waiting, message }: Props) {
  if (!remote)
    return (
      <aside className="glass remote">
        <div className="step">
          <div>
            <strong>Sin conexión</strong>
            <p>{message || (waiting ? "En un momento crearé una red para tu teléfono" : "Conecta este equipo a una red")}</p>
          </div>
        </div>
      </aside>
    );
  const { network } = remote;
  return (
    <aside className="glass remote">
      {network && (
        <Step qr={network.qr} title={`1. Conéctate al Wi-Fi ${network.ssid}`}>
          <p>Contraseña: {network.password}</p>
        </Step>
      )}
      <Step qr={remote.qr} title={network ? "2. Abre el control" : "Control desde tu teléfono"}>
        <p>{remote.url.replace("http://", "")}</p>
      </Step>
    </aside>
  );
}
