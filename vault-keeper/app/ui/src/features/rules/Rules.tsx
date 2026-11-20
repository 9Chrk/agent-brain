import { useEffect, useState } from "react";
import type { ProfileJson, RouteDecision, RoutingRule } from "../../ipc/api";
import { useVk } from "../../store";
import { Panel } from "../../components/ui";

/** Règles de routage déterministes (premier match gagne) + test « où irait ce fichier ? ». */
export function Rules() {
  const { b, toast } = useVk();
  const [p, setP] = useState<ProfileJson | null>(null);
  const [name, setName] = useState("");
  const [content, setContent] = useState("");
  const [res, setRes] = useState<RouteDecision | null>(null);
  useEffect(() => {
    b?.profileJson().then(setP);
  }, [b]);
  if (!p) return null;
  const rules = p.routing.rules;
  const upd = (i: number, r: Partial<RoutingRule>) => setP({ ...p, routing: { rules: rules.map((x, k) => (k === i ? { ...x, ...r } : x)) } });
  const move = (i: number, d: number) => {
    const r = [...rules];
    const [x] = r.splice(i, 1);
    r.splice(Math.max(0, Math.min(r.length, i + d)), 0, x);
    setP({ ...p, routing: { rules: r } });
  };

  return (
    <div className="stack">
      <Panel title="Où irait ce fichier ?">
        <form
          className="row"
          onSubmit={(e) => {
            e.preventDefault();
            b!.routeTest(name, content).then(setRes).catch((er) => toast(String(er), "error"));
          }}
        >
          <input value={name} onChange={(e) => setName(e.target.value)} placeholder="facture-edf-2026.pdf" aria-label="Nom de fichier" />
          <input value={content} onChange={(e) => setContent(e.target.value)} placeholder="début du contenu (optionnel)" aria-label="Contenu" />
          <button className="btn">Tester</button>
        </form>
        {res && (
          <p className="result">
            {res.decision === "route" && `→ ${res.vault} / ${res.folder} (règle « ${res.rule} »)`}
            {res.decision === "skip" && `→ ignoré (${res.reason})`}
            {res.decision === "inbox" && `→ ${res.vault} / Inbox (${res.reason})`}
            {res.decision === "archive_only" && `→ archivé seulement (${res.vault})`}
            {res.decision === "needs_llm" && `→ aucune règle : l'IA choisira le dossier dans ${res.vault}`}
          </p>
        )}
      </Panel>
      <Panel
        title="Règles (la première qui correspond gagne)"
        actions={
          <>
            <button className="btn btn-sm" onClick={() => setP({ ...p, routing: { rules: [...rules, { pattern: "", on: "name", action: "route", vault: p.vaults[0]?.id }] } })}>
              + Règle
            </button>
            <button
              className="btn btn-sm btn-primary"
              onClick={() =>
                b!
                  .saveProfileJson(p)
                  .then(() => toast("Règles enregistrées", "ok"))
                  .catch((e) => toast(String(e), "error"))
              }
            >
              Enregistrer
            </button>
          </>
        }
      >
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
              return (
                <tr key={i}>
                  <td>
                    <input value={r.pattern} onChange={(e) => upd(i, { pattern: e.target.value })} aria-label="Regex" />
                  </td>
                  <td>
                    <select value={r.on} onChange={(e) => upd(i, { on: e.target.value as RoutingRule["on"] })}>
                      <option value="name">nom</option>
                      <option value="content">contenu</option>
                    </select>
                  </td>
                  <td>
                    <select value={r.action} onChange={(e) => upd(i, { action: e.target.value as RoutingRule["action"] })}>
                      <option value="route">ranger</option>
                      <option value="inbox">inbox</option>
                      <option value="skip">ignorer</option>
                      <option value="archive_only">archiver seulement</option>
                    </select>
                  </td>
                  <td>
                    <select value={r.vault ?? ""} onChange={(e) => upd(i, { vault: e.target.value || undefined })}>
                      <option value="" />
                      {p.vaults.map((x) => (
                        <option key={x.id}>{x.id}</option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <select value={r.folder ?? ""} onChange={(e) => upd(i, { folder: e.target.value || undefined })} disabled={r.action !== "route"}>
                      <option value="" />
                      {Object.keys(v?.folders ?? {}).map((f) => (
                        <option key={f}>{f}</option>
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
                    <button className="btn btn-sm btn-danger" onClick={() => setP({ ...p, routing: { rules: rules.filter((_, k) => k !== i) } })}>
                      ✕
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Panel>
    </div>
  );
}
