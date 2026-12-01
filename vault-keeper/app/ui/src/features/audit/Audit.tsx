import { useEffect, useState } from "react";
import type { EgressRecord } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, Panel } from "../../components/ui";
import type { ScreenProps } from "../../nav";

const PAGE = 50;

/** Audit & Sécurité : chaque sortie réseau (jamais le contenu), hôtes autorisés, trousseau, exceptions. */
export function Audit({ go }: ScreenProps) {
  const { b, status } = useVk();
  const [rows, setRows] = useState<EgressRecord[]>([]);
  const [updates, setUpdates] = useState(false);
  const [filter, setFilter] = useState<"all" | "ok" | "denied">("all");
  const [limit, setLimit] = useState(PAGE);
  useEffect(() => {
    b?.audit(500).then(setRows);
    b?.profileJson().then((p) => setUpdates(p.app.updates));
  }, [b, status]);
  const filtered = rows.filter((r) => (filter === "all" ? true : filter === "ok" ? r.allowed : !r.allowed));
  const shown = filtered.slice(0, limit);
  return (
    <div className="stack stagger">
      <Panel title="Garanties">
        <ul className="checks">
          <li>✓ Aucune télémétrie, aucune police ni script distant (CSP : connexions IPC uniquement).</li>
          <li>✓ Seul le module réseau peut ouvrir une connexion, et seulement vers les hôtes ci-dessous (HTTPS, sans redirection).</li>
          <li>✓ Clés API dans le trousseau de l'OS, jamais relisibles par l'interface.</li>
          <li>✓ Secrets masqués avant tout envoi ; dossiers « secret » réservés aux modèles locaux.</li>
          <li>
            {updates
              ? "✓ Mises à jour manuelles uniquement (GitHub Releases) — app.updates dans profile.toml est réservé et ne déclenche aucune vérification ni téléchargement réseau automatique."
              : "✓ Mises à jour manuelles uniquement (GitHub Releases) — aucune vérification ni téléchargement réseau automatique."}
          </li>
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
      <Panel
        title={`Journal des sorties réseau (${filtered.length})`}
        actions={
          <div className="chips" role="tablist" aria-label="Filtrer les sorties réseau">
            {(
              [
                ["all", "Toutes"],
                ["ok", "Autorisées"],
                ["denied", "Refusées"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                role="tab"
                aria-selected={filter === id}
                className={`chip ${filter === id ? "on" : ""}`}
                onClick={() => {
                  setFilter(id);
                  setLimit(PAGE);
                }}
              >
                {label}
              </button>
            ))}
          </div>
        }
      >
        {filtered.length === 0 ? (
          rows.length === 0 ? <Empty kind="audit" go={go} /> : <Empty>Aucune sortie réseau dans cet état.</Empty>
        ) : (
          <>
            <div style={{ overflowX: "auto" }}>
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
                  {shown.map((r, i) => (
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
            </div>
            {filtered.length > limit && (
              <div className="row" style={{ marginTop: 12, justifyContent: "space-between" }}>
                <span className="muted">
                  {shown.length} affichées sur {filtered.length}
                </span>
                <button className="btn btn-sm" onClick={() => setLimit((n) => n + PAGE)}>
                  Afficher {Math.min(PAGE, filtered.length - limit)} de plus
                </button>
              </div>
            )}
          </>
        )}
      </Panel>
    </div>
  );
}
