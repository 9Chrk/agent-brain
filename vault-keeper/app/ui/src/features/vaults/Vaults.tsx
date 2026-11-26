import { useEffect, useState } from "react";
import type { LintReport, ProfileJson } from "../../ipc/api";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";

/** Coffres : dossiers autorisés + couleurs du graphe, sensibilité, rapport qualité, jardinage. */
export function Vaults() {
  const { b, toast, refresh } = useVk();
  const [p, setP] = useState<ProfileJson | null>(null);
  const [lint, setLint] = useState<Record<string, LintReport>>({});
  useEffect(() => {
    b?.profileJson().then(setP);
  }, [b]);
  if (!p) return null;

  const setFolder = (vi: number, name: string, k: string, v: string | undefined) => {
    const vaults = p.vaults.map((x, i) => (i === vi ? { ...x, folders: { ...x.folders, [name]: { ...x.folders[name], [k]: v || undefined } } } : x));
    setP({ ...p, vaults });
  };

  return (
    <div className="stack stagger">
      {p.vaults.map((v, vi) => (
        <Panel
          key={v.id}
          title={`Coffre ${v.id}`}
          help="coffre"
          actions={
            <>
              <button className="btn btn-sm" onClick={() => b!.lint(v.id).then((r) => setLint({ ...lint, [v.id]: r }))}>
                Rapport qualité
              </button>
              <button className="btn btn-sm" onClick={() => b!.garden(v.id).then((n) => toast(`${n} fichier(s) mis à jour (annulable)`, "ok"))}>
                Jardiner
              </button>
              <button
                className="btn btn-sm btn-primary"
                onClick={() =>
                  b!
                    .saveProfileJson(p)
                    .then(() => (toast("Coffre enregistré", "ok"), refresh()))
                    .catch((e) => toast(String(e), "error"))
                }
              >
                Enregistrer
              </button>
            </>
          }
        >
          <p className="muted">
            {v.path} · politique {v.policy} · seuil auto {v.auto_threshold} · sensibilité {v.sensitivity}
          </p>
          <table className="table">
            <thead>
              <tr>
                <th>Dossier autorisé</th>
                <th>Couleur</th>
                <th>Type par défaut</th>
                <th>Sensibilité</th>
              </tr>
            </thead>
            <tbody>
              {Object.entries(v.folders).map(([name, f]) => (
                <tr key={name}>
                  <td>{name}</td>
                  <td>
                    <input type="color" value={f.color ?? "#888888"} onChange={(e) => setFolder(vi, name, "color", e.target.value)} aria-label={`Couleur ${name}`} />
                  </td>
                  <td>
                    <input value={f.default_type ?? ""} onChange={(e) => setFolder(vi, name, "default_type", e.target.value)} />
                  </td>
                  <td>
                    <select value={f.sensitivity ?? ""} onChange={(e) => setFolder(vi, name, "sensitivity", e.target.value)}>
                      <option value="">(coffre)</option>
                      <option value="public">publique</option>
                      <option value="private">privée</option>
                      <option value="secret">secrète</option>
                    </select>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <AddFolder onAdd={(n) => setP({ ...p, vaults: p.vaults.map((x, i) => (i === vi ? { ...x, folders: { ...x.folders, [n]: {} } } : x)) })} />
          {lint[v.id] && (
            <div className="lint">
              <b>
                {lint[v.id].notes} notes —{" "}
                {lint[v.id].missing_fields.length + lint[v.id].broken_links.length + lint[v.id].orphans.length + lint[v.id].outside_allowed.length} problème(s)
              </b>
              <ul>
                {lint[v.id].missing_fields.map(([n, m]) => (
                  <li key={n}>
                    champs manquants · {n} : {m.join(", ")}
                  </li>
                ))}
                {lint[v.id].broken_links.map(([n, l]) => (
                  <li key={n + l}>
                    lien cassé · {n} → [[{l}]]
                  </li>
                ))}
                {lint[v.id].orphans.map((n) => (
                  <li key={n}>orpheline · {n}</li>
                ))}
                {lint[v.id].outside_allowed.map((n) => (
                  <li key={n}>hors dossiers autorisés · {n}</li>
                ))}
              </ul>
            </div>
          )}
        </Panel>
      ))}
    </div>
  );
}

function AddFolder({ onAdd }: { onAdd: (name: string) => void }) {
  const [n, setN] = useState("");
  return (
    <form
      className="row"
      onSubmit={(e) => {
        e.preventDefault();
        if (n.trim()) onAdd(n.trim());
        setN("");
      }}
    >
      <input value={n} onChange={(e) => setN(e.target.value)} placeholder="Nouveau dossier (ex. 05-Projets)" pattern="[^/\\.][^/\\\\]*" />
      <button className="btn btn-sm">+ Dossier</button>
    </form>
  );
}
