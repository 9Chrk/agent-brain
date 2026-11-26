import { useEffect, useRef, useState } from "react";
import { isTauri } from "../../ipc/api";
import { useVk } from "../../store";
import { StageBar, StateTag } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { Logo } from "../../brand/Logo";
import { fxRipple } from "../../ascii/bus";
import { recentDrops, splitPaths } from "./model";
import "./drop.css";

/** Déposer : fichiers (glisser-déposer ou chemins), texte collé, coffre cible, derniers dépôts. */
export function Drop({ go }: ScreenProps) {
  const { b, jobs, status, setHover, toast, globalPaused } = useVk();
  const [over, setOver] = useState(false);
  const [vault, setVault] = useState(""); // "" = laisser l'aiguillage décider
  const [paths, setPaths] = useState("");
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const zone = useRef<HTMLDivElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  const pathField = useRef<HTMLTextAreaElement>(null);
  const vaultRef = useRef(vault);
  vaultRef.current = vault;

  const vaults = status?.vaults ?? [];

  /** Le fond « avale » le dépôt : anneau qui se referme sur le point de chute. */
  const dropFx = (x?: number, y?: number) => {
    const r = zone.current?.getBoundingClientRect();
    fxRipple("drop", x ?? (r ? r.left + r.width / 2 : undefined), y ?? (r ? r.top + r.height / 2 : undefined));
  };

  const submit = async (list: string[], demo = false) => {
    if (!b || list.length === 0) return;
    setBusy(true);
    try {
      const js = await b.submitPaths(list, vaultRef.current || undefined);
      const where = vaultRef.current ? ` vers « ${vaultRef.current} »` : "";
      toast(`${js.length} fichier(s) ajouté(s) à la file${where}${demo ? " (démo)" : ""}`, "ok");
    } catch (e) {
      toast(`Dépôt refusé : ${String(e)}`, "error");
    } finally {
      setBusy(false);
    }
  };

  // Glisser-déposer natif (Tauri fournit les chemins réels des fichiers).
  useEffect(() => {
    if (!isTauri() || !b) return;
    let un: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") {
            setOver(true);
            setHover(true);
          } else if (p.type === "drop") {
            setOver(false);
            setHover(false);
            dropFx(p.position.x / devicePixelRatio, p.position.y / devicePixelRatio);
            submit(p.paths);
          } else {
            setOver(false);
            setHover(false);
          }
        })
        .then((u) => (gone ? u() : (un = u))),
    );
    return () => {
      gone = true;
      un?.();
      setHover(false);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [b, setHover, toast]);

  /** Clavier : Entrée / Espace ouvre le sélecteur (démo navigateur) ou le champ « chemins » (app). */
  const activate = () => {
    if (isTauri()) pathField.current?.focus();
    else picker.current?.click();
  };

  const sendText = async () => {
    if (!b || !text.trim()) return;
    setBusy(true);
    try {
      const t = title.trim() || `Note du ${new Date().toLocaleDateString("fr-FR")}`;
      await b.submitText(t, text);
      toast(`Texte « ${t} » ajouté à la file`, "ok");
      dropFx();
      setText("");
      setTitle("");
    } catch (e) {
      toast(`Texte refusé : ${String(e)}`, "error");
    } finally {
      setBusy(false);
    }
  };

  const recent = recentDrops(jobs, 12);

  return (
    <div className="dp">
      <div className="dp-target">
        <label htmlFor="dp-vault">Coffre cible</label>
        <select id="dp-vault" value={vault} onChange={(e) => setVault(e.target.value)}>
          <option value="">Automatique (règles d'aiguillage)</option>
          {vaults.map(([name, path, ok]) => (
            <option key={name} value={name} disabled={!ok}>
              {name} — {path}
              {ok ? "" : " (introuvable)"}
            </option>
          ))}
        </select>
        <button className="dp-link" onClick={() => go("routing")}>
          Voir les règles
        </button>
      </div>

      <div
        ref={zone}
        className={`dp-zone ${over ? "over" : ""}`}
        role="button"
        tabIndex={0}
        aria-label="Zone de dépôt : glisse des fichiers ici, ou appuie sur Entrée pour en choisir"
        aria-busy={busy}
        onKeyDown={(e) => {
          if (e.key === "Enter" || e.key === " ") {
            e.preventDefault();
            activate();
          }
        }}
        onClick={activate}
        onDragEnter={(e) => {
          e.preventDefault();
          setOver(true);
          setHover(true);
        }}
        onDragOver={(e) => e.preventDefault()}
        onDragLeave={() => {
          setOver(false);
          setHover(false);
        }}
        onDrop={(e) => {
          e.preventDefault();
          setOver(false);
          setHover(false);
          dropFx(e.clientX, e.clientY);
          // dans l'app, l'événement natif (chemins réels) prend le relais
          if (!isTauri()) submit(Array.from(e.dataTransfer.files).map((f) => f.name), true);
        }}
      >
        <Logo size={56} />
        <span className="dp-title">{over ? "Lâche, je m'en occupe" : "Glisse tes fichiers ici"}</span>
        <span className="dp-sub">PDF, Word, Markdown, HTML, exports ChatGPT / Claude… Rien n'est écrit dans un coffre sans plan révisable.</span>
        <span className="dp-keys">
          <span className="kbd">Entrée</span> choisir des fichiers
        </span>
        {globalPaused && <span className="dp-paused">En pause : conversion et masquage continuent, l'IA attend.</span>}
      </div>
      <input
        ref={picker}
        type="file"
        multiple
        hidden
        onChange={(e) => {
          const names = Array.from(e.target.files ?? []).map((f) => f.name);
          e.target.value = "";
          if (names.length) {
            dropFx();
            submit(names, true);
          }
        }}
      />

      <div className="dp-cols">
        <section className="dp-block" aria-labelledby="dp-paths-h">
          <h3 id="dp-paths-h">Par chemin</h3>
          <textarea
            ref={pathField}
            className="dp-input"
            rows={3}
            placeholder={"/Users/moi/Documents/cours.pdf\n~/Téléchargements/export.zip"}
            value={paths}
            onChange={(e) => setPaths(e.target.value)}
            aria-label="Chemins de fichiers, un par ligne"
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
                e.preventDefault();
                submit(splitPaths(paths)).then(() => setPaths(""));
              }
            }}
          />
          <div className="dp-actions">
            <span className="dp-hint">Un chemin par ligne · ⌘↵</span>
            <button className="btn btn-sm" disabled={busy || splitPaths(paths).length === 0} onClick={() => submit(splitPaths(paths)).then(() => setPaths(""))}>
              Ajouter {splitPaths(paths).length || ""}
            </button>
          </div>
        </section>

        <section className="dp-block" aria-labelledby="dp-text-h">
          <h3 id="dp-text-h">Coller du texte</h3>
          <input className="dp-input" placeholder="Titre (facultatif)" value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Titre du texte" />
          <textarea
            className="dp-input"
            rows={5}
            placeholder="Colle ici une conversation, des notes, un article…"
            value={text}
            onChange={(e) => setText(e.target.value)}
            aria-label="Texte à ingérer"
            onKeyDown={(e) => {
              if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
                e.preventDefault();
                sendText();
              }
            }}
          />
          <div className="dp-actions">
            <span className="dp-hint">{text ? `${text.length.toLocaleString("fr-FR")} caractères · ⌘↵` : "Le coffre est choisi par l'aiguillage"}</span>
            <button className="btn btn-sm" disabled={busy || !text.trim()} onClick={sendText}>
              Envoyer
            </button>
          </div>
        </section>
      </div>

      <section className="dp-recent" aria-labelledby="dp-recent-h">
        <h3 id="dp-recent-h">
          Derniers dépôts
          <button className="dp-link" onClick={() => go("queue")}>
            File complète →
          </button>
        </h3>
        {recent.length === 0 ? (
          <p className="dp-hint">Aucun dépôt pour l'instant.</p>
        ) : (
          <ul>
            {recent.map((j) => (
              <li key={j.id} className="dp-row">
                <span className="dp-name" title={j.source.path ?? j.source.name}>
                  {j.source.name}
                </span>
                <span className="dp-vault">{j.vault ?? "—"}</span>
                <StageBar job={j} />
                <StateTag job={j} />
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
