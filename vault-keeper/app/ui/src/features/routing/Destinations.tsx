import { memo, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Empty, LoadingBlock } from "../../components/ui";
import type { ProfileJson, RoutingRule, VaultCfg } from "../../ipc/api";

const PAGE_SIZE = 25;
const EMPTY_FOLDERS: string[] = [];

function vaultFolders(v: VaultCfg | undefined): string[] {
  if (!v) return [];
  const list = Object.keys(v.folders ?? {});
  const inbox = v.inbox_dir?.trim();
  if (inbox && !list.includes(inbox)) {
    list.push(inbox);
  }
  return list;
}

interface RuleRowProps {
  index: number;
  rule: RoutingRule;
  vaultIds: string[];
  folders: string[];
  onUpdate: (index: number, patch: Partial<RoutingRule>) => void;
  onVaultChange: (index: number, vault: string | undefined) => void;
  onActionChange: (index: number, action: RoutingRule["action"]) => void;
  onMove: (index: number, delta: number) => void;
  onRemove: (index: number) => void;
}

const RuleRow = memo(function RuleRow({
  index,
  rule,
  vaultIds,
  folders,
  onUpdate,
  onVaultChange,
  onActionChange,
  onMove,
  onRemove,
}: RuleRowProps) {
  const regexErr = useMemo(() => {
    if (!rule.pattern) return null;
    try {
      new RegExp(rule.pattern);
      return null;
    } catch (err) {
      return err instanceof Error ? err.message : "Regex invalide";
    }
  }, [rule.pattern]);

  return (
    <tr>
      <td>
        <input
          value={rule.pattern}
          onChange={(e) => onUpdate(index, { pattern: e.target.value })}
          aria-label="Regex"
          aria-invalid={!!regexErr}
          title={regexErr ?? rule.pattern}
        />
        {regexErr && (
          <div className="job-err" role="alert">
            {regexErr}
          </div>
        )}
      </td>
      <td>
        <select value={rule.on} onChange={(e) => onUpdate(index, { on: e.target.value as RoutingRule["on"] })} aria-label="Cible">
          <option value="name">nom</option>
          <option value="content">contenu</option>
        </select>
      </td>
      <td>
        <select value={rule.action} onChange={(e) => onActionChange(index, e.target.value as RoutingRule["action"])} aria-label="Action">
          <option value="route">ranger</option>
          <option value="inbox">inbox</option>
          <option value="skip">ignorer</option>
          <option value="archive_only">archiver seulement</option>
        </select>
      </td>
      <td>
        <select value={rule.vault ?? ""} onChange={(e) => onVaultChange(index, e.target.value || undefined)} aria-label="Coffre">
          <option value="">(auto)</option>
          {vaultIds.map((id) => (
            <option key={id}>{id}</option>
          ))}
        </select>
      </td>
      <td>
        <select value={rule.folder ?? ""} onChange={(e) => onUpdate(index, { folder: e.target.value || undefined })} disabled={rule.action !== "route"} aria-label="Dossier">
          <option value="">{rule.action === "route" ? "(choisir un dossier)" : "(non applicable)"}</option>
          {folders.map((f) => (
            <option key={f} value={f}>
              {f}
            </option>
          ))}
        </select>
      </td>
      <td className="row">
        <button className="btn btn-sm" onClick={() => onMove(index, -1)} aria-label="Monter">
          ↑
        </button>
        <button className="btn btn-sm" onClick={() => onMove(index, 1)} aria-label="Descendre">
          ↓
        </button>
        <button className="btn btn-sm btn-danger" aria-label="Supprimer la règle" onClick={() => onRemove(index)}>
          ✕
        </button>
      </td>
    </tr>
  );
});

/** Règles de destination déterministes (la première qui correspond gagne). Édition locale ; l'écran parent enregistre. */
export function Destinations({ p, setP, go }: { p: ProfileJson; setP: (p: ProfileJson) => void; go: (page: string) => void }) {
  const rules = p.routing.rules;
  const pRef = useRef(p);
  pRef.current = p;
  const setPRef = useRef(setP);
  setPRef.current = setP;

  // Quand il y a beaucoup de règles, on peint d'abord l'écran puis on monte le premier lot à l'image suivante.
  const [hydrated, setHydrated] = useState(() => rules.length <= PAGE_SIZE);
  const [visibleCount, setVisibleCount] = useState(PAGE_SIZE);
  const [filter, setFilter] = useState("");

  useEffect(() => {
    if (hydrated) return;
    const id = requestAnimationFrame(() => setHydrated(true));
    return () => cancelAnimationFrame(id);
  }, [hydrated]);

  const vaultIds = useMemo(() => p.vaults.map((v) => v.id), [p.vaults]);
  const foldersByVault = useMemo(() => {
    const map = new Map<string, string[]>();
    for (const v of p.vaults) map.set(v.id, vaultFolders(v));
    return map;
  }, [p.vaults]);
  const foldersRef = useRef(foldersByVault);
  foldersRef.current = foldersByVault;

  const upd = useCallback((i: number, patch: Partial<RoutingRule>) => {
    const cur = pRef.current;
    setPRef.current({ ...cur, routing: { rules: cur.routing.rules.map((x, k) => (k === i ? { ...x, ...patch } : x)) } });
  }, []);

  const onActionChange = useCallback((i: number, action: RoutingRule["action"]) => {
    const cur = pRef.current;
    const r = cur.routing.rules[i];
    if (!r) return;
    const folders = (r.vault ? foldersRef.current.get(r.vault) : undefined) ?? EMPTY_FOLDERS;
    const patch: Partial<RoutingRule> = action === "route" ? { action, folder: r.folder ?? folders[0] } : { action, folder: undefined };
    setPRef.current({ ...cur, routing: { rules: cur.routing.rules.map((x, k) => (k === i ? { ...x, ...patch } : x)) } });
  }, []);

  const onVaultChange = useCallback((i: number, vault: string | undefined) => {
    const cur = pRef.current;
    const r = cur.routing.rules[i];
    if (!r) return;
    const folders = (vault ? foldersRef.current.get(vault) : undefined) ?? EMPTY_FOLDERS;
    const patch: Partial<RoutingRule> = { vault, folder: r.action === "route" ? folders[0] : undefined };
    setPRef.current({ ...cur, routing: { rules: cur.routing.rules.map((x, k) => (k === i ? { ...x, ...patch } : x)) } });
  }, []);

  const move = useCallback((i: number, d: number) => {
    const cur = pRef.current;
    const r = [...cur.routing.rules];
    const [x] = r.splice(i, 1);
    r.splice(Math.max(0, Math.min(r.length, i + d)), 0, x);
    setPRef.current({ ...cur, routing: { rules: r } });
  }, []);

  const remove = useCallback((i: number) => {
    const cur = pRef.current;
    setPRef.current({ ...cur, routing: { rules: cur.routing.rules.filter((_, k) => k !== i) } });
  }, []);

  const addRule = () => {
    const firstVault = p.vaults[0];
    const firstFolder = firstVault ? foldersByVault.get(firstVault.id)?.[0] : undefined;
    const nextLen = rules.length + 1;
    setFilter("");
    setHydrated(true);
    setVisibleCount((n) => Math.max(n, nextLen));
    setP({
      ...p,
      routing: {
        rules: [...rules, { pattern: "", on: "name", action: "route", vault: firstVault?.id, folder: firstFolder }],
      },
    });
  };

  const indexed = useMemo(() => {
    const q = filter.trim().toLowerCase();
    const all = rules.map((rule, index) => ({ rule, index }));
    if (!q) return all;
    return all.filter(
      ({ rule }) =>
        rule.pattern.toLowerCase().includes(q) ||
        (rule.vault ?? "").toLowerCase().includes(q) ||
        (rule.folder ?? "").toLowerCase().includes(q) ||
        rule.action.toLowerCase().includes(q),
    );
  }, [rules, filter]);

  const shown = hydrated ? indexed.slice(0, visibleCount) : [];
  const remaining = indexed.length - shown.length;

  return (
    <>
      <div className="row tab-actions rules-toolbar">
        <span className="hint">Testées dans l'ordre sur le nom ou le contenu du fichier. Sans règle, le modèle choisit le dossier.</span>
        <span className="spacer" />
        {rules.length > 10 && (
          <input
            type="search"
            className="rules-filter"
            value={filter}
            onChange={(e) => {
              setFilter(e.target.value);
              setVisibleCount(PAGE_SIZE);
            }}
            placeholder={`Filtrer (${rules.length} règles)…`}
            aria-label="Filtrer les règles"
          />
        )}
        <button className="btn btn-sm" onClick={addRule}>
          + Règle
        </button>
      </div>
      {!hydrated ? (
        <LoadingBlock label={`Préparation des ${rules.length} règles…`} rows={3} />
      ) : (
        <>
          <table className="table rules-table">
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
              {shown.map(({ rule, index }) => (
                <RuleRow
                  key={index}
                  index={index}
                  rule={rule}
                  vaultIds={vaultIds}
                  folders={(rule.vault ? foldersByVault.get(rule.vault) : undefined) ?? EMPTY_FOLDERS}
                  onUpdate={upd}
                  onVaultChange={onVaultChange}
                  onActionChange={onActionChange}
                  onMove={move}
                  onRemove={remove}
                />
              ))}
            </tbody>
          </table>
          {rules.length === 0 && <Empty kind="destinations" go={go} />}
          {rules.length > 0 && indexed.length === 0 && (
            <p className="hint rules-empty">Aucune règle ne correspond à « {filter} ».</p>
          )}
          {remaining > 0 && (
            <div className="row rules-more">
              <span className="hint">
                {shown.length} sur {indexed.length} règles affichées
              </span>
              <span className="spacer" />
              <button type="button" className="btn btn-sm" onClick={() => setVisibleCount((n) => n + PAGE_SIZE)}>
                Afficher {Math.min(PAGE_SIZE, remaining)} de plus
              </button>
              <button type="button" className="btn btn-sm btn-ghost" onClick={() => setVisibleCount(indexed.length)}>
                Tout afficher ({indexed.length})
              </button>
            </div>
          )}
        </>
      )}
    </>
  );
}
