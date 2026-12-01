import { Empty } from "../../components/ui";
import type { ProfileJson, RoutingRule, VaultCfg } from "../../ipc/api";

function vaultFolders(v: VaultCfg | undefined): string[] {
  if (!v) return [];
  const list = Object.keys(v.folders ?? {});
  const inbox = v.inbox_dir?.trim();
  if (inbox && !list.includes(inbox)) {
    list.push(inbox);
  }
  return list;
}

/** Règles de destination déterministes (la première qui correspond gagne). Édition locale ; l'écran parent enregistre. */
export function Destinations({ p, setP, go }: { p: ProfileJson; setP: (p: ProfileJson) => void; go: (page: string) => void }) {
  const rules = p.routing.rules;
  const upd = (i: number, r: Partial<RoutingRule>) => setP({ ...p, routing: { rules: rules.map((x, k) => (k === i ? { ...x, ...r } : x)) } });
  const move = (i: number, d: number) => {
    const r = [...rules];
    const [x] = r.splice(i, 1);
    r.splice(Math.max(0, Math.min(r.length, i + d)), 0, x);
    setP({ ...p, routing: { rules: r } });
  };
  const addRule = () => {
    const firstVault = p.vaults[0];
    const firstFolder = vaultFolders(firstVault)[0];
    setP({
      ...p,
      routing: {
        rules: [...rules, { pattern: "", on: "name", action: "route", vault: firstVault?.id, folder: firstFolder }],
      },
    });
  };

  return (
    <>
      <div className="row tab-actions">
        <span className="hint">Testées dans l'ordre sur le nom ou le contenu du fichier. Sans règle, le modèle choisit le dossier.</span>
        <span className="spacer" />
        <button className="btn btn-sm" onClick={addRule}>
          + Règle
        </button>
      </div>
      <table className="table">
        <thead>
          <tr>
            <th>Regex</th>
            <th>Sur</th>
            <th>Action</th>
            <th>Coffre</th>
            <th>Dossier</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {rules.map((r, i) => {
            const v = p.vaults.find((x) => x.id === r.vault);
            const folders = vaultFolders(v);
            let regexErr: string | null = null;
            if (r.pattern) {
              try {
                new RegExp(r.pattern);
              } catch (err) {
                regexErr = err instanceof Error ? err.message : "Regex invalide";
              }
            }
            return (
              <tr key={i}>
                <td>
                  <input
                    value={r.pattern}
                    onChange={(e) => upd(i, { pattern: e.target.value })}
                    aria-label="Regex"
                    aria-invalid={!!regexErr}
                    title={regexErr ?? r.pattern}
                  />
                  {regexErr && (
                    <div className="job-err" role="alert">
                      {regexErr}
                    </div>
                  )}
                </td>
                <td>
                  <select value={r.on} onChange={(e) => upd(i, { on: e.target.value as RoutingRule["on"] })} aria-label="Cible">
                    <option value="name">nom</option>
                    <option value="content">contenu</option>
                  </select>
                </td>
                <td>
                  <select
                    value={r.action}
                    onChange={(e) => {
                      const action = e.target.value as RoutingRule["action"];
                      upd(i, action === "route" ? { action, folder: r.folder ?? folders[0] } : { action, folder: undefined });
                    }}
                    aria-label="Action"
                  >
                    <option value="route">ranger</option>
                    <option value="inbox">inbox</option>
                    <option value="skip">ignorer</option>
                    <option value="archive_only">archiver seulement</option>
                  </select>
                </td>
                <td>
                  <select
                    value={r.vault ?? ""}
                    onChange={(e) => {
                      const vault = e.target.value || undefined;
                      const nextVault = p.vaults.find((x) => x.id === vault);
                      upd(i, {
                        vault,
                        folder: r.action === "route" ? vaultFolders(nextVault)[0] : undefined,
                      });
                    }}
                    aria-label="Coffre"
                  >
                    <option value="">(auto)</option>
                    {p.vaults.map((x) => (
                      <option key={x.id}>{x.id}</option>
                    ))}
                  </select>
                </td>
                <td>
                  <select value={r.folder ?? ""} onChange={(e) => upd(i, { folder: e.target.value || undefined })} disabled={r.action !== "route"} aria-label="Dossier">
                    <option value="">{r.action === "route" ? "(choisir un dossier)" : "(non applicable)"}</option>
                    {folders.map((f) => (
                      <option key={f} value={f}>
                        {f}
                      </option>
                    ))}
                  </select>
                </td>
                <td className="row">
                  <button className="btn btn-sm" onClick={() => move(i, -1)} aria-label="Monter">
                    ↑
                  </button>
                  <button className="btn btn-sm" onClick={() => move(i, 1)} aria-label="Descendre">
                    ↓
                  </button>
                  <button
                    className="btn btn-sm btn-danger"
                    aria-label="Supprimer la règle"
                    onClick={() => setP({ ...p, routing: { rules: rules.filter((_, k) => k !== i) } })}
                  >
                    ✕
                  </button>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {rules.length === 0 && <Empty kind="destinations" go={go} />}
    </>
  );
}
