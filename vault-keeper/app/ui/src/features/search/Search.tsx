import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { SearchHit } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import { EngravingBackground, type Tint } from "./EngravingBackground";
import { filterHits, highlight, parseSnippet, pushRecent, queryTerms, relevance, splitPath, stepIndex, toggleVault, vaultCounts, vaultOptions, type Segment } from "./logic";
import "./search.css";

interface Turn {
  id: number;
  query: string;
  hits: SearchHit[] | null; // null = en cours
  error?: string;
  ms?: number;
}

const EXAMPLES = ["sous-groupe distingué", "clé publique RSA", "rayon de convergence", "réindexation"];
const TINTS: [Tint, string][] = [
  ["theme", "Thème"],
  ["nuit", "Nuit"],
  ["sepia", "Sépia"],
  ["amethyste", "Améthyste"],
  ["ocre", "Ocre"],
];

function load<T>(k: string, d: T): T {
  try {
    const v = localStorage.getItem(k);
    return v ? (JSON.parse(v) as T) : d;
  } catch {
    return d;
  }
}

function save(k: string, v: unknown) {
  try {
    localStorage.setItem(k, JSON.stringify(v));
  } catch {
    /* stockage indisponible : sans conséquence */
  }
}

/** Texte segmenté : les termes trouvés sont des <mark>, tout reste du texte. */
function Marked({ segs }: { segs: Segment[] }) {
  return (
    <>
      {segs.map((s, i) => (s.hit ? <mark key={i}>{s.text}</mark> : <span key={i}>{s.text}</span>))}
    </>
  );
}

export function Search(_: ScreenProps) {
  const { b, status, toast } = useVk();
  const [q, setQ] = useState("");
  const [turns, setTurns] = useState<Turn[]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [recent, setRecent] = useState<string[]>(() => load("vk.search.recent", []));
  const [tint, setTint] = useState<Tint>(() => load<Tint>("vk.search.tint", "theme"));
  const [busy, setBusy] = useState(false);
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const thread = useRef<HTMLDivElement>(null);
  const seq = useRef(0);

  const profileVaults = useMemo(() => status?.vaults.map(([id]) => id) ?? [], [status]);
  const allHits = useMemo(() => turns.flatMap((t) => t.hits ?? []), [turns]);
  const vaults = useMemo(() => vaultOptions(profileVaults, allHits), [profileVaults, allHits]);

  useEffect(() => save("vk.search.tint", tint), [tint]);
  useEffect(() => save("vk.search.recent", recent), [recent]);
  const empty = turns.length === 0;
  // le composeur change de place (centre → bas) au premier tour : le champ est remonté, on lui rend le focus
  useEffect(() => {
    input.current?.focus();
  }, [empty]);
  // accolades obligatoires : scrollIntoView renvoie une promesse dans les Chromium récents,
  // et un effet qui renvoie autre chose qu'une fonction fait planter React au démontage
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end", behavior: "smooth" });
  }, [turns]);

  // « / » place le curseur dans le champ, où que l'on soit sur l'écran
  useEffect(() => {
    const k = (e: globalThis.KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (e.key === "/" && !e.metaKey && !e.ctrlKey && t?.tagName !== "INPUT" && t?.tagName !== "TEXTAREA") {
        e.preventDefault();
        input.current?.focus();
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, []);

  const run = useCallback(
    async (query: string) => {
      const text = query.trim();
      if (!b || !text) return;
      const id = ++seq.current;
      setTurns((ts) => [...ts.slice(-5), { id, query: text, hits: null }]);
      setRecent((r) => pushRecent(r, text));
      setQ("");
      setBusy(true);
      const t0 = performance.now();
      // un seul coffre filtré : le moteur restreint lui-même ; sinon tri côté UI
      const only = sel.size === 1 ? [...sel][0] : undefined;
      try {
        const hits = await b.searchNotes(text, only, 40);
        setTurns((ts) => ts.map((t) => (t.id === id ? { ...t, hits, ms: Math.round(performance.now() - t0) } : t)));
      } catch (e) {
        setTurns((ts) => ts.map((t) => (t.id === id ? { ...t, hits: [], error: String(e) } : t)));
      } finally {
        setBusy(false);
      }
    },
    [b, sel],
  );

  const open = async (h: SearchHit) => {
    try {
      await b?.openNote(h.vault, h.path);
      toast(`Ouverture dans Obsidian : ${splitPath(h.path).name}`, "ok");
    } catch (e) {
      toast(`Impossible d'ouvrir : ${String(e)}`, "error");
    }
  };

  const copyLink = async (h: SearchHit) => {
    const link = `[[${splitPath(h.path).name}]]`;
    try {
      await navigator.clipboard.writeText(link);
      toast(`Lien copié : ${link}`, "ok");
    } catch {
      toast("Presse-papiers indisponible", "warn");
    }
  };

  const reindex = async () => {
    if (!b) return;
    try {
      const n = await b.reindexNotes();
      toast(n ? `Index mis à jour : ${n} note${n > 1 ? "s" : ""}` : "Index déjà à jour", "ok");
    } catch (e) {
      toast(`Réindexation impossible : ${String(e)}`, "error");
    }
  };

  /** Résultats du dernier tour, dans l'ordre affiché. */
  const lastHits = () => Array.from(thread.current?.querySelectorAll<HTMLButtonElement>(".turn:last-of-type .hit-open") ?? []);

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void run(q);
    } else if (e.key === "Escape") {
      setQ("");
    } else if (e.key === "ArrowDown" && !q) {
      const first = lastHits()[0];
      if (first) {
        e.preventDefault();
        first.focus();
      }
    } else if (e.key === "ArrowUp" && !q && recent[0]) {
      e.preventDefault();
      setQ(recent[0]);
    }
  };

  // ↑↓ d'un résultat à l'autre ; Échap (ou ↑ sur le premier) rend la main au champ
  const onThreadKey = (e: KeyboardEvent<HTMLDivElement>) => {
    const t = e.target as HTMLElement;
    if (!t.classList.contains("hit-open")) return;
    const list = lastHits();
    const cur = list.indexOf(t as HTMLButtonElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const next = stepIndex(cur, e.key === "ArrowDown" ? 1 : -1, list.length);
      if (next < 0) input.current?.focus();
      else {
        list[next].focus();
        list[next].closest(".hit")?.scrollIntoView({ block: "nearest", behavior: "smooth" });
      }
    } else if (e.key === "Escape") {
      e.preventDefault();
      input.current?.focus();
    }
  };

  const typed = q.trim().toLowerCase();
  const suggestions = (typed ? recent.filter((r) => r.toLowerCase().includes(typed) && r.toLowerCase() !== typed) : [...recent, ...EXAMPLES.filter((x) => !recent.includes(x))]).slice(0, 6);

  const composer = (
    <form
      className="composer"
      onSubmit={(e) => {
        e.preventDefault();
        void run(q);
      }}
    >
      <label className="sr-only" htmlFor="search-q">
        Rechercher dans les coffres
      </label>
      <textarea
        id="search-q"
        ref={input}
        rows={1}
        value={q}
        placeholder="Cherche une idée, un terme, une note…"
        onChange={(e) => setQ(e.target.value)}
        onKeyDown={onKey}
        spellCheck={false}
        autoComplete="off"
      />
      <div className="composer-bar">
        <div className="vault-filter" role="group" aria-label="Filtrer par coffre">
          <button type="button" className={`vchip${sel.size === 0 ? " on" : ""}`} aria-pressed={sel.size === 0} onClick={() => setSel(new Set())}>
            Tous les coffres
          </button>
          {vaults.map((v) => (
            <button type="button" key={v} className={`vchip${sel.has(v) ? " on" : ""}`} aria-pressed={sel.has(v)} onClick={() => setSel((s) => toggleVault(s, v))}>
              ▣ {v}
            </button>
          ))}
        </div>
        <button type="submit" className="send" disabled={!q.trim() || busy} aria-label="Lancer la recherche" title="Entrée">
          {busy ? "◌" : "↑"}
        </button>
      </div>
    </form>
  );

  return (
    <div className={`search-screen${empty ? " is-empty" : ""}`} ref={setRoot}>
      <EngravingBackground anchor={root} tint={tint} focus={empty ? "center" : "column"} />

      <div className="search-tools">
        <div className="tint-pick" role="group" aria-label="Teinte de la gravure">
          {TINTS.map(([id, label]) => (
            <button key={id} type="button" data-tint={id} aria-pressed={tint === id} onClick={() => setTint(id)} title={label}>
              <i aria-hidden="true" />
              <span className="sr-only">{label}</span>
            </button>
          ))}
        </div>
        <button type="button" className="btn btn-sm ghost-btn" onClick={reindex} title="Relire les coffres et mettre l'index à jour">
          ↻ Réindexer
        </button>
      </div>

      {empty ? (
        <div className="search-hero">
          <h1>Que cherches-tu dans tes coffres ?</h1>
          <p>Plein texte sur toutes tes notes : titres, tags et contenu. Sans réseau, depuis l'index local.</p>
          {composer}
          <div className="suggest" aria-label="Suggestions">
            {suggestions.map((s) => (
              <button key={s} type="button" className="suggestion" onClick={() => void run(s)}>
                <span aria-hidden="true">{recent.includes(s) ? "↺" : "→"}</span> {s}
              </button>
            ))}
          </div>
          <div className="hint">
            <span className="kbd">/</span> chercher <span className="kbd">↵</span> lancer <span className="kbd">↑</span> dernière recherche
          </div>
        </div>
      ) : (
        <>
          <h1 className="sr-only">Recherche</h1>
          <div className="thread" aria-live="polite" ref={thread} onKeyDown={onThreadKey}>
            {turns.map((t) => (
              <TurnView key={t.id} t={t} sel={sel} onOpen={open} onCopy={copyLink} onFilter={(v) => setSel(new Set([v]))} />
            ))}
            <div ref={end} />
          </div>
          <div className="dock">
            {suggestions.length > 0 && typed && (
              <div className="suggest small">
                {suggestions.map((s) => (
                  <button key={s} type="button" className="suggestion" onClick={() => void run(s)}>
                    ↺ {s}
                  </button>
                ))}
              </div>
            )}
            {composer}
            <div className="hint dock-hint">
              <span className="kbd">↓</span> parcourir les résultats <span className="kbd">↵</span> ouvrir <span className="kbd">Échap</span> revenir au champ
            </div>
          </div>
        </>
      )}
    </div>
  );
}

function TurnView({ t, sel, onOpen, onCopy, onFilter }: { t: Turn; sel: Set<string>; onOpen: (h: SearchHit) => void; onCopy: (h: SearchHit) => void; onFilter: (v: string) => void }) {
  const terms = useMemo(() => queryTerms(t.query), [t.query]);
  const shown = t.hits ? filterHits(t.hits, sel) : [];
  const best = t.hits?.[0]?.score ?? 0;
  const counts = t.hits ? vaultCounts(t.hits) : [];
  return (
    <section className="turn">
      <div className="ask">
        <span>{t.query}</span>
      </div>
      <div className="answer">
        {t.hits === null ? (
          <div className="thinking">
            <span className="dots-run" aria-hidden="true">
              <i />
              <i />
              <i />
            </span>
            Recherche dans l'index…
          </div>
        ) : t.error ? (
          <div className="answer-meta err">Échec de la recherche : {t.error}</div>
        ) : (
          <>
            <div className="answer-meta">
              <b>{shown.length}</b> note{shown.length > 1 ? "s" : ""}
              {shown.length !== t.hits.length && <> sur {t.hits.length} (filtre)</>}
              {counts.length > 1 && (
                <span className="by-vault">
                  {counts.map(([v, n]) => (
                    <button key={v} type="button" className="vcount" onClick={() => onFilter(v)} title={`Ne garder que ${v}`}>
                      ▣ {v} <b>{n}</b>
                    </button>
                  ))}
                </span>
              )}
              {t.ms !== undefined && <span className="ms">{t.ms} ms</span>}
            </div>
            {shown.length === 0 ? (
              <p className="no-hit">Rien trouvé. Essaie un mot plus court (la recherche fonctionne par préfixe), un autre coffre, ou réindexe si la note est récente.</p>
            ) : (
              <ol className="hits">
                {shown.map((h, i) => {
                  const { folder, name } = splitPath(h.path);
                  return (
                    <li key={`${h.vault}/${h.path}`} className="hit" style={{ animationDelay: `${Math.min(i, 10) * 35}ms` }}>
                      <div className="hit-head">
                        <h3>
                          <button type="button" className="hit-open" onClick={() => onOpen(h)} title="Ouvrir dans Obsidian (Entrée)">
                            <Marked segs={highlight(h.title || name, terms)} />
                          </button>
                        </h3>
                        <span className="rel" title={`Pertinence ${h.score.toFixed(2)}`} aria-hidden="true">
                          <i style={{ transform: `scaleX(${relevance(h.score, best)})` }} />
                        </span>
                      </div>
                      <div className="hit-meta">
                        <span className="vault-tag">▣ {h.vault}</span>
                        <span className="path">
                          <Marked segs={highlight(folder ? `${folder}/${name}` : name, terms)} />
                        </span>
                      </div>
                      <p className="snippet">
                        <Marked segs={parseSnippet(h.snippet)} />
                      </p>
                      <div className="hit-actions">
                        <button type="button" className="btn btn-sm" onClick={() => onOpen(h)}>
                          ◆ Ouvrir dans Obsidian
                        </button>
                        <button type="button" className="btn btn-sm" onClick={() => onCopy(h)}>
                          [[ ]] Copier le lien
                        </button>
                      </div>
                    </li>
                  );
                })}
              </ol>
            )}
          </>
        )}
      </div>
    </section>
  );
}
