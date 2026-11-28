import { Fragment, type ReactNode } from "react";
import "./markdown.css";

interface Props {
  content: string;
  onWikiLink?: (target: string) => void;
}

/** Sépare le frontmatter YAML d'une note Markdown en paires clé/valeur + corps. */
function splitFrontmatter(raw: string): { fm: [string, string][]; body: string } {
  const m = raw.match(/^---\r?\n([\s\S]*?)\r?\n---\r?\n?/);
  if (!m) return { fm: [], body: raw };
  const fm: [string, string][] = [];
  let curKey: string | null = null;
  let curList: string[] = [];
  const flush = () => {
    if (curKey) {
      fm.push([curKey, curList.length ? curList.join(", ") : ""]);
      curKey = null;
      curList = [];
    }
  };
  for (const line of m[1].split(/\r?\n/)) {
    const t = line.trim();
    if (!t || t.startsWith("#")) continue;
    if (curKey && t.startsWith("- ")) {
      curList.push(t.slice(2).trim().replace(/^["']|["']$/g, ""));
      continue;
    }
    flush();
    const kv = line.match(/^([A-Za-z_][\w-]*)\s*:\s*(.*)$/);
    if (kv) {
      const val = kv[2].trim();
      if (!val) curKey = kv[1];
      else fm.push([kv[1], val.replace(/^\[|\]$/g, "").replace(/^["']|["']$/g, "")]);
    }
  }
  flush();
  return { fm, body: raw.slice(m[0].length) };
}

/** Rendu inline sûr (zéro innerHTML) : wikilinks, code, gras, italique, tags. */
function renderInline(text: string, onWikiLink?: (target: string) => void): ReactNode[] {
  const tokens: ReactNode[] = [];
  const pattern = /(\[\[([^\]]+)\]\]|`([^`]+)`|\*\*([^*]+)\*\*|\*([^*]+)\*|(?<=^|[\s(])#([A-Za-zÀ-ÖØ-öø-ÿ][\wÀ-ÖØ-öø-ÿ/-]*))/g;
  let last = 0;
  let idx = 0;
  for (const m of text.matchAll(pattern)) {
    const at = m.index ?? 0;
    if (at > last) tokens.push(text.slice(last, at));
    if (m[2]) {
      const [target, alias] = m[2].split("|");
      const label = (alias ?? target).trim();
      const dest = target.trim();
      tokens.push(
        onWikiLink ? (
          <button key={idx++} type="button" className="md-wiki" onClick={() => onWikiLink(dest)} title={`Ouvrir ${dest}`}>
            {label}
          </button>
        ) : (
          <span key={idx++} className="md-wiki">
            {label}
          </span>
        ),
      );
    } else if (m[3]) {
      tokens.push(<code key={idx++}>{m[3]}</code>);
    } else if (m[4]) {
      tokens.push(<strong key={idx++}>{m[4]}</strong>);
    } else if (m[5]) {
      tokens.push(<em key={idx++}>{m[5]}</em>);
    } else if (m[6]) {
      tokens.push(
        <span key={idx++} className="md-tag">
          #{m[6]}
        </span>,
      );
    }
    last = at + m[0].length;
  }
  if (last < text.length) tokens.push(text.slice(last));
  return tokens;
}

/** Rendu Markdown Obsidian pur React (éléments JSX uniquement, zéro injection HTML brute). */
export function MarkdownView({ content, onWikiLink }: Props) {
  const { fm, body } = splitFrontmatter(content);
  const lines = body.split(/\r?\n/);
  const blocks: ReactNode[] = [];
  let i = 0;
  let k = 0;

  while (i < lines.length) {
    const line = lines[i];
    const trimmed = line.trim();

    if (!trimmed) {
      i++;
      continue;
    }

    // Bloc de code clôturé ```lang
    if (trimmed.startsWith("```")) {
      const lang = trimmed.slice(3).trim();
      const codeLines: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith("```")) {
        codeLines.push(lines[i]);
        i++;
      }
      i++;
      blocks.push(
        <pre key={k++} className="md-code" data-lang={lang || undefined}>
          <code>{codeLines.join("\n")}</code>
        </pre>,
      );
      continue;
    }

    // Séparateur horizontal
    if (/^(-{3,}|\*{3,}|_{3,})$/.test(trimmed)) {
      blocks.push(<hr key={k++} className="md-hr" />);
      i++;
      continue;
    }

    // Titres #..######
    const h = line.match(/^(#{1,6})\s+(.+)$/);
    if (h) {
      const lvl = h[1].length;
      const contentNode = renderInline(h[2].trim(), onWikiLink);
      if (lvl === 1) blocks.push(<h1 key={k++}>{contentNode}</h1>);
      else if (lvl === 2) blocks.push(<h2 key={k++}>{contentNode}</h2>);
      else if (lvl === 3) blocks.push(<h3 key={k++}>{contentNode}</h3>);
      else blocks.push(<h4 key={k++}>{contentNode}</h4>);
      i++;
      continue;
    }

    // Callout Obsidian > [!info] Titre ou citation >
    if (trimmed.startsWith(">")) {
      const qLines: string[] = [];
      while (i < lines.length && lines[i].trim().startsWith(">")) {
        qLines.push(lines[i].trim().replace(/^>\s?/, ""));
        i++;
      }
      const callout = qLines[0]?.match(/^\[!(\w+)\]\s*(.*)$/);
      if (callout) {
        const kind = callout[1].toLowerCase();
        const title = callout[2] || callout[1];
        blocks.push(
          <div key={k++} className={`md-callout md-callout-${kind}`}>
            <div className="md-callout-title">{title}</div>
            {qLines.slice(1).map((ql, qi) => (
              <p key={qi}>{renderInline(ql, onWikiLink)}</p>
            ))}
          </div>,
        );
      } else {
        blocks.push(
          <blockquote key={k++} className="md-quote">
            {qLines.map((ql, qi) => (
              <p key={qi}>{renderInline(ql, onWikiLink)}</p>
            ))}
          </blockquote>,
        );
      }
      continue;
    }

    // Tableau Markdown simple
    if (trimmed.includes("|") && i + 1 < lines.length && /^\s*\|?[\s:-]+\|[\s|:-]*$/.test(lines[i + 1])) {
      const parseRow = (r: string) =>
        r
          .trim()
          .replace(/^\||\|$/g, "")
          .split("|")
          .map((c) => c.trim());
      const headers = parseRow(line);
      i += 2;
      const rows: string[][] = [];
      while (i < lines.length && lines[i].includes("|") && lines[i].trim()) {
        rows.push(parseRow(lines[i]));
        i++;
      }
      blocks.push(
        <div key={k++} className="md-table-wrap">
          <table className="md-table">
            <thead>
              <tr>
                {headers.map((hc, ci) => (
                  <th key={ci}>{renderInline(hc, onWikiLink)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r, ri) => (
                <tr key={ri}>
                  {r.map((cell, ci) => (
                    <td key={ci}>{renderInline(cell, onWikiLink)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
      continue;
    }

    // Liste à puces ou cases à cocher
    if (/^\s*[-*+]\s+/.test(line)) {
      const items: { checked?: boolean; text: string }[] = [];
      while (i < lines.length && /^\s*[-*+]\s+/.test(lines[i])) {
        const rawItem = lines[i].replace(/^\s*[-*+]\s+/, "");
        const cb = rawItem.match(/^\[([ xX])\]\s+(.*)$/);
        if (cb) items.push({ checked: cb[1].toLowerCase() === "x", text: cb[2] });
        else items.push({ text: rawItem });
        i++;
      }
      blocks.push(
        <ul key={k++} className="md-list">
          {items.map((it, li) => (
            <li key={li} className={it.checked !== undefined ? "md-task" : undefined}>
              {it.checked !== undefined && (
                <input type="checkbox" checked={it.checked} readOnly tabIndex={-1} aria-hidden="true" />
              )}
              <span>{renderInline(it.text, onWikiLink)}</span>
            </li>
          ))}
        </ul>,
      );
      continue;
    }

    // Liste numérotée
    if (/^\s*\d+\.\s+/.test(line)) {
      const items: string[] = [];
      while (i < lines.length && /^\s*\d+\.\s+/.test(lines[i])) {
        items.push(lines[i].replace(/^\s*\d+\.\s+/, ""));
        i++;
      }
      blocks.push(
        <ol key={k++} className="md-olist">
          {items.map((it, li) => (
            <li key={li}>{renderInline(it, onWikiLink)}</li>
          ))}
        </ol>,
      );
      continue;
    }

    // Paragraphe standard
    const para: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^(#{1,6}\s|```|>|\s*[-*+]\s|\s*\d+\.\s|-{3,}$|\*{3,}$)/.test(lines[i])
    ) {
      para.push(lines[i]);
      i++;
    }
    blocks.push(
      <p key={k++} className="md-p">
        {para.map((pl, pi) => (
          <Fragment key={pi}>
            {pi > 0 && <br />}
            {renderInline(pl, onWikiLink)}
          </Fragment>
        ))}
      </p>,
    );
  }

  return (
    <article className="md-view">
      {fm.length > 0 && (
        <dl className="md-fm" aria-label="Métadonnées de la note">
          {fm
            .filter(([, v]) => v)
            .map(([key, val]) => (
              <div key={key} className="md-fm-row">
                <dt>{key}</dt>
                <dd>{val}</dd>
              </div>
            ))}
        </dl>
      )}
      <div className="md-body">{blocks}</div>
    </article>
  );
}
