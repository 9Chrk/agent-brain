import { useEffect, useState } from "react";
import { useVk } from "../store";
import { Icon } from "./Icon";
import { MarkdownView } from "./MarkdownView";

export interface NoteTarget {
  vault: string;
  path: string;
  title?: string;
}

/** Tiroir latéral de lecture d'une note du coffre (lecture seule, wikilinks navigables). */
export function NoteDrawer({ note, onClose, onNavigate }: { note: NoteTarget | null; onClose: () => void; onNavigate?: (next: NoteTarget) => void }) {
  const { b, toast } = useVk();
  const [content, setContent] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    if (!note || !b) return;
    let alive = true;
    setContent(null);
    setErr(null);
    b.readNote(note.vault, note.path)
      .then((md) => {
        if (alive) setContent(md);
      })
      .catch((e) => {
        if (alive) setErr(String(e));
      });
    return () => {
      alive = false;
    };
  }, [b, note]);

  useEffect(() => {
    if (!note) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [note, onClose]);

  if (!note) return null;

  const cleanPath = note.path.replace(/\.md$/, "");
  const displayTitle = note.title || cleanPath.split("/").pop() || cleanPath;

  const openObsidian = () =>
    b
      ?.openNote(note.vault, note.path)
      .then(() => toast(`Ouverture dans Obsidian : ${displayTitle}`, "ok"))
      .catch((e) => toast(String(e), "error"));

  const copyLink = async () => {
    const link = `[[${cleanPath}]]`;
    try {
      await navigator.clipboard.writeText(link);
      toast(`Lien copié : ${link}`, "ok");
    } catch {
      toast("Presse-papiers indisponible", "warn");
    }
  };

  return (
    <div className="note-drawer-backdrop" onClick={onClose}>
      <aside className="note-drawer" role="dialog" aria-modal="true" aria-label={`Aperçu : ${displayTitle}`} onClick={(e) => e.stopPropagation()}>
        <header className="note-drawer-head">
          <div className="note-drawer-title">
            <h2>{displayTitle}</h2>
            <span className="muted">
              {note.vault} · {cleanPath}
            </span>
          </div>
          <div className="row" style={{ gap: 6, flexShrink: 0 }}>
            <button type="button" className="btn btn-sm" onClick={copyLink} title={`Copier [[${cleanPath}]]`}>
              <Icon name="link" size={14} />
              Lien
            </button>
            <button type="button" className="btn btn-sm btn-primary" onClick={openObsidian}>
              <Icon name="open" size={14} />
              Obsidian
            </button>
            <button type="button" className="btn btn-sm btn-ghost" onClick={onClose} aria-label="Fermer l'aperçu">
              ✕
            </button>
          </div>
        </header>
        <div className="note-drawer-body">
          {err ? (
            <p className="callout warn" role="alert">
              Impossible de lire la note : {err}
            </p>
          ) : content === null ? (
            <p className="muted">Chargement de la note…</p>
          ) : (
            <MarkdownView
              content={content}
              onWikiLink={(target) => {
                if (onNavigate) onNavigate({ vault: note.vault, path: target });
              }}
            />
          )}
        </div>
      </aside>
    </div>
  );
}
