import { memo, useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { SearchHit } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import { EngravingBackground, type Tint } from "./EngravingBackground";
import { Icon } from "../../components/Icon";
import { Decode } from "../../components/Decode";
import { NoteDrawer, type NoteTarget } from "../../components/NoteDrawer";
import { filterHits, highlight, parseSnippet, pushRecent, queryTerms, relevance, splitPath, stepIndex, vaultCounts, vaultOptions, type Segment } from "./logic";
import "./search.css";

interface Turn {
  id: number;
  query: string;
  scopeKey: string;
  hits: SearchHit[] | null; // null = en cours
  aborted?: boolean;
  error?: string;
  ms?: number;
}

/** Teintes de la gravure (choisies dans Réglages › Apparence, mémorisées sous `vk.search.tint`). */
export const TINTS: [Tint, string][] = [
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

export function Search({ ascii, active = true, visitKey }: ScreenProps) {
  const { b, status, toast } = useVk();
  const [q, setQ] = useState("");
  const [turns, setTurns] = useState<Turn[]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [recent, setRecent] = useState<string[]>(() => load("vk.search.recent", []));
  const [tint, setTint] = useState<Tint>(() => load<Tint>("vk.search.tint", "theme"));
  const [busy, setBusy] = useState(false);
  const [previewNote, setPreviewNote] = useState<NoteTarget | null>(null);
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const input = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const thread = useRef<HTMLDivElement>(null);
  const seq = useRef(0);
  const lastSubmitted = useRef<{ text: string; scopeKey: string } | null>(null);
  const scopeKey = useMemo(() => [...sel].sort().join("\0"), [sel]);

  const profileVaults = useMemo(() => status?.vaults.map(([id]) => id) ?? [], [status]);
  const allHits = useMemo(() => turns.flatMap((t) => t.hits ?? []), [turns]);
  const vaults = useMemo(() => vaultOptions(profileVaults, allHits), [profileVaults, allHits]);

  useEffect(() => save("vk.search.recent", recent), [recent]);
  const empty = turns.length === 0;
  useEffect(() => {
    if (!active) return;
    setTint(load<Tint>("vk.search.tint", "theme"));
    input.current?.focus();
  }, [active, empty]);
  useEffect(() => {
    if (!active) return;
    end.current?.scrollIntoView?.({ block: "end", behavior: "smooth" });
  }, [active, turns]);

  useEffect(() => {
    if (!active) return;
    const k = (e: globalThis.KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (e.key === "/" && !e.metaKey && !e.ctrlKey && t?.tagName !== "INPUT" && t?.tagName !== "TEXTAREA") {
        e.preventDefault();
        input.current?.focus();
      }
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [active]);

  const run = useCallback(
    async (query: string, opts?: { live?: boolean }) => {
      const text = query.trim();
      if (!b || !text) return;
      const id = ++seq.current;
      lastSubmitted.current = { text, scopeKey };
      setTurns((ts) => {
        const settled = ts.map((t) => (t.hits === null ? { ...t, hits: [], aborted: true } : t));
        const next: Turn = { id, query: text, scopeKey, hits: null };
        if (opts?.live && settled.length > 0) {
          return [...settled.slice(0, -1), next];
        }
        return [...settled.slice(-5), next];
      });
      if (!opts?.live) {
        setRecent((r) => pushRecent(r, text));
        setQ(text);
      }
      setBusy(true);
      const t0 = performance.now();
      const only = sel.size === 1 ? [...sel][0] : undefined;
      try {
        const hits = await b.searchNotes(text, only, 40);
        if (id !== seq.current) {
          setTurns((ts) => ts.map((t) => (t.id === id && t.hits === null ? { ...t, hits: [], aborted: true } : t)));
          return;
        }
        setTurns((ts) => ts.map((t) => (t.id === id ? { ...t, hits, aborted: false, ms: Math.round(performance.now() - t0) } : t)));
      } catch (e) {
        if (id !== seq.current) {
          setTurns((ts) => ts.map((t) => (t.id === id && t.hits === null ? { ...t, hits: [], aborted: true } : t)));
          return;
        }
        setTurns((ts) => ts.map((t) => (t.id === id ? { ...t, hits: [], aborted: false, error: String(e) } : t)));
      } finally {
        if (id === seq.current) setBusy(false);
      }
    },
    [b, sel, scopeKey],
  );

  // Recherche en direct (débouncée à 280 ms) dès 2 caractères, et relance immédiate si le filtre de coffre change.
  useEffect(() => {
    const text = q.trim();
    if (!b || !text) return;
    const prev = lastSubmitted.current;
    if (prev && prev.text === text && prev.scopeKey === scopeKey) return;
    if (prev && prev.text === text && prev.scopeKey !== scopeKey) {
      void run(text, { live: true });
      return;
    }
    if (text.length < 2) return;
    const t = setTimeout(() => {
      void run(text, { live: true });
    }, 280);
    return () => clearTimeout(t);
  }, [b, q, scopeKey, run]);

  const open = useCallback(
    async (h: SearchHit) => {
      try {
        await b?.openNote(h.vault, h.path);
        toast(`Ouverture dans Obsidian : ${splitPath(h.path).name}`, "ok");
      } catch (e) {
        toast(`Impossible d'ouvrir : ${String(e)}`, "error");
      }
    },
    [b, toast],
  );

  const copyLink = useCallback(
    async (h: SearchHit) => {
      const cleanPath = h.path.replace(/\.md$/, "");
      const link = `[[${cleanPath}]]`;
      try {
        await navigator.clipboard.writeText(link);
        toast(`Lien copié : ${link}`, "ok");
      } catch {
        toast("Presse-papiers indisponible", "warn");
      }
    },
    [toast],
  );

  const onPreviewHit = useCallback((h: SearchHit) => {
    setPreviewNote({ vault: h.vault, path: h.path, title: h.title });
  }, []);

  const onFilterVault = useCallback((v: string) => {
    setSel(new Set([v]));
  }, []);

  const reindex = async () => {
    if (!b) return;
    try {
      const n = await b.reindexNotes();
      toast(n ? `Index mis à jour : ${n} note${n > 1 ? "s" : ""}` : "Index déjà à jour", "ok");
    } catch (e) {
      toast(`Réindexation impossible : ${String(e)}`, "error");
    }
  };

  const insertFacet = (snippet: string) => {
    setQ((cur) => {
      const base = cur.trim();
      return base ? `${base} ${snippet}` : snippet;
    });
    input.current?.focus();
  };

  const lastHits = () => Array.from(thread.current?.querySelectorAll<HTMLButtonElement>(".turn:last-of-type .hit-open") ?? []);

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void run(q);
    } else if (e.key === "Escape") {
      setQ("");
      lastSubmitted.current = null;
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
  const suggestions = (typed ? recent.filter((r) => r.toLowerCase().includes(typed) && r.toLowerCase() !== typed) : recent).slice(0, 3);
  const only = sel.size === 1 ? [...sel][0] : "";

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
        placeholder='Titres, tags, contenu… (ex. tag:maths folder:01-Cours "phrase exacte" -brouillon)'
        onChange={(e) => setQ(e.target.value)}
        onKeyDown={onKey}
        spellCheck={false}
        autoComplete="off"
      />
      <div className="composer-bar">
        <label className="vault-select">
          <span className="sr-only">Coffre</span>
          <select value={only} onChange={(e) => setSel(e.target.value ? new Set([e.target.value]) : new Set())}>
            <option value="">Tous les coffres</option>
            {vaults.map((v) => (
              <option key={v} value={v}>
                {v}
              </option>
            ))}
          </select>
          <Icon name="chevron" size={12} />
        </label>
        <div className="row" style={{ gap: 6, marginLeft: "auto" }}>
          <button type="button" className="btn btn-sm btn-ghost" onClick={() => insertFacet("tag:")} title="Filtrer par tag">
            tag:
          </button>
          <button type="button" className="btn btn-sm btn-ghost" onClick={() => insertFacet("folder:")} title="Filtrer par dossier">
            folder:
          </button>
          {q && (
            <button
              type="button"
              className="btn btn-sm btn-ghost"
              onClick={() => {
                setQ("");
                lastSubmitted.current = null;
                input.current?.focus();
              }}
              aria-label="Effacer la requête"
              title="Effacer (Échap)"
            >
              ✕
            </button>
          )}
          <button type="submit" className="send" disabled={!q.trim() || busy} aria-label="Lancer la recherche" title="Entrée">
            {busy ? "◌" : <Icon name="send" size={15} />}
          </button>
        </div>
      </div>
    </form>
  );

  return (
    <div className={`search-screen${empty ? " is-empty" : ""}`} ref={setRoot}>
      {ascii && <EngravingBackground anchor={root} tint={tint} focus={empty ? "center" : "column"} active={active} />}

      <div className="search-tools">
        <button type="button" className="btn btn-sm btn-ghost" onClick={reindex} title="Relire les coffres et mettre l'index à jour">
          <Icon name="refresh" size={14} />
          Réindexer
        </button>
      </div>

      {empty ? (
        <div className="search-hero">
          {active ? (
            <h1 className="search-title">
              <Decode text="Que cherches-tu dans tes coffres ?" trigger={visitKey} />
            </h1>
          ) : (
            <span className="search-title" aria-hidden="true">
              Que cherches-tu dans tes coffres ?
            </span>
          )}
          {composer}
          {suggestions.length > 0 && (
            <div className="recent" aria-label="Recherches récentes">
              <span className="recent-l">Récentes</span>
              {suggestions.map((s) => (
                <button key={s} type="button" className="recent-q" onClick={() => void run(s)}>
                  {s}
                </button>
              ))}
            </div>
          )}
        </div>
      ) : (
        <>
          {active && <h1 className="sr-only">Recherche</h1>}
          <div className="thread" aria-live="polite" ref={thread} onKeyDown={onThreadKey}>
            {turns.map((t) => (
              <TurnView
                key={t.id}
                t={t}
                sel={sel}
                onOpen={open}
                onPreview={onPreviewHit}
                onCopy={copyLink}
                onFilter={onFilterVault}
              />
            ))}
            <div ref={end} />
          </div>
          <div className="dock">
            {composer}
            {suggestions.length > 0 && typed && (
              <div className="recent" aria-label="Recherches récentes">
                {suggestions.map((s) => (
                  <button key={s} type="button" className="recent-q" onClick={() => void run(s)}>
                    {s}
                  </button>
                ))}
              </div>
            )}
          </div>
        </>
      )}

      <NoteDrawer note={previewNote} onClose={() => setPreviewNote(null)} onNavigate={setPreviewNote} />
    </div>
  );
}

const TurnView = memo(function TurnView({
  t,
  sel,
  onOpen,
  onPreview,
  onCopy,
  onFilter,
}: {
  t: Turn;
  sel: Set<string>;
  onOpen: (h: SearchHit) => void;
  onPreview: (h: SearchHit) => void;
  onCopy: (h: SearchHit) => void;
  onFilter: (v: string) => void;
}) {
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
        ) : t.aborted ? (
          <div className="answer-meta">Recherche interrompue</div>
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
                      {v} <b>{n}</b>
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
                          <button type="button" className="hit-open" onClick={() => onPreview(h)} title="Lire l'aperçu (Entrée)">
                            <Marked segs={highlight(h.title || name, terms)} />
                          </button>
                        </h3>
                        <span className="rel" title={`Pertinence ${h.score.toFixed(2)}`} aria-hidden="true">
                          <i style={{ transform: `scaleX(${relevance(h.score, best)})` }} />
                        </span>
                      </div>
                      <div className="hit-meta">
                        <span className="vault-tag">{h.vault}</span>
                        <span className="path">
                          <Marked segs={highlight(folder ? `${folder}/${name}` : name, terms)} />
                        </span>
                      </div>
                      <p className="snippet">
                        <Marked segs={parseSnippet(h.snippet)} />
                      </p>
                      <div className="hit-actions">
                        <button type="button" className="btn btn-sm" onClick={() => onPreview(h)}>
                          <Icon name="search" size={14} />
                          Aperçu
                        </button>
                        <button type="button" className="btn btn-sm" onClick={() => onOpen(h)}>
                          <Icon name="open" size={14} />
                          Ouvrir dans Obsidian
                        </button>
                        <button type="button" className="btn btn-sm" onClick={() => onCopy(h)}>
                          <Icon name="link" size={14} />
                          Copier le lien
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
});
