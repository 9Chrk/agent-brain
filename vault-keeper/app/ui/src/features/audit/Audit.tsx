import { useEffect, useState } from "react";
import type { EgressRecord } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, Panel } from "../../components/ui";
import type { ScreenProps } from "../../nav";

/** Audit & Sécurité : chaque sortie réseau (jamais le contenu), hôtes autorisés, trousseau, exceptions. */
export function Audit({ go }: ScreenProps) {
  const { b, status } = useVk();
  const [rows, setRows] = useState<EgressRecord[]>([]);
  const [updates, setUpdates] = useState(false);
  useEffect(() => {
    b?.audit(500).then(setRows);
    b?.profileJson().then((p) => setUpdates(p.app.updates));
  }, [b, status]);
  return (
    <div className="stack stagger">
      <Panel title="Garanties">
        <ul className="checks">
          <li>✓ Aucune télémétrie, aucune police ni script distant (CSP : connexions IPC uniquement).</li>
          <li>✓ Seul le module réseau peut ouvrir une connexion, et seulement vers les hôtes ci-dessous (HTTPS, sans redirection).</li>
          <li>✓ Clés API dans le trousseau de l'OS, jamais relisibles par l'interface.</li>
          <li>✓ Secrets masqués avant tout envoi ; dossiers « secret » réservés aux modèles locaux.</li>
          <li>{updates ? "⚠ Mises à jour automatiques activées : seule exception réseau (signées)." : "✓ Mises à jour automatiques désactivées."}</li>
          <li>⚠ Un agent CLI gère lui-même son réseau : l'app ne peut pas le filtrer.</li>
        </ul>
      </Panel>
      <Panel title="Hôtes autorisés">
        {status?.allowed_hosts.length ? (
          <ul className="list">
            {status.allowed_hosts.map(([p, h]) => (
              <li key={p + h}>
                <b>{p}</b> → <code>{h}</code>
              </li>
            ))}
          </ul>
        ) : (
          <Empty kind="hosts" go={go} />
        )}
      </Panel>
      <Panel title={`Journal des sorties réseau (${rows.length})`}>
        {rows.length === 0 && <Empty kind="audit" go={go} />}
        <table className="table">
          <thead>
            <tr>
              <th>Heure</th>
              <th />
              <th>Fournisseur</th>
              <th>Hôte</th>
              <th>↑ octets</th>
              <th>↓ octets</th>
              <th>Empreinte du contenu</th>
              <th>Motif</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr key={i} className={r.allowed ? "" : "row-danger"}>
                <td>{r.at}</td>
                <td>{r.allowed ? "OK" : "REFUS"}</td>
                <td>{r.provider}</td>
                <td>{r.host}</td>
                <td>{r.bytes_out}</td>
                <td>{r.bytes_in}</td>
                <td>
                  <code title={r.payload_sha256}>{r.payload_sha256.slice(0, 12)}…</code>
                </td>
                <td>{r.reason}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Panel>
    </div>
  );
}
