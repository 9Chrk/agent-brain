#!/usr/bin/env python3
import datetime
import hashlib
import json
import os
import re
import subprocess
import tempfile
import urllib.parse

HOME = os.path.expanduser("~")
COURS_DIR = '/Users/Jawad/Documents/ULB - Sciences Informatiques'
ULB_VAULT = os.path.join(HOME, "Obsidian", "ULBVault")
TARGET_DIR = ULB_VAULT
INDEX_DIR = os.path.join(ULB_VAULT, "00-Index")
STATE_FILE = os.path.join(HOME, ".agents", "hooks", ".courses_state.json")
GARDENER = os.path.join(HOME, ".agents", "hooks", "auto_obsidian.py")


MAX_BODY = 300000  # caractères conservés par fiche (au-delà : avertissement + lien vers l'original)


def slugify(text):
    return re.sub(r"[^a-zA-Z0-9À-ÿ_-]+", "-", text.strip()).strip("-") or "note"


def write_if_changed(path, content):
    """N'écrit que si le contenu change (évite les commits de sauvegarde inutiles)."""
    try:
        with open(path, "r", encoding="utf-8") as f:
            if f.read() == content:
                return False
    except OSError:
        pass
    with open(path, "w", encoding="utf-8") as f:
        f.write(content)
    return True


def rewrite_internal_links(body, src_dir):
    """Les notes .md sont renommées par slugify : on réécrit leurs [[liens]] internes en conséquence.

    Les noms sur disque peuvent être en Unicode décomposé (NFD) alors que le texte des liens est
    composé (NFC) : on part du vrai nom de fichier voisin pour produire exactement le même slug.
    """
    import unicodedata
    siblings = {}
    for r, _, files in os.walk(src_dir):
        for f in files:
            stem = os.path.splitext(f)[0]
            siblings[unicodedata.normalize("NFC", stem).lower()] = stem

    def repl(m):
        target, anchor, alias = m.group(1), m.group(2) or "", m.group(3)
        if "/" in target or target.startswith("00-Index"):
            return m.group(0)
        label = alias if alias is not None else target
        real = siblings.get(unicodedata.normalize("NFC", target.strip()).lower(),
                            unicodedata.normalize("NFD", target.strip()))
        return f"[[{slugify(real)}{anchor}|{label}]]"
    return re.sub(r"\[\[([^\]|#]+?)(#[^\]|]*)?(?:\|([^\]]*))?\]\]", repl, body)


def parse_course_folder(theme, folder_name):
    cleaned = re.sub(r"\s+", " ", folder_name.strip())
    m = re.match(r"^([A-Za-z]\d{3})\s+(.+)$", cleaned)
    if m:
        short_code = m.group(1).upper()
        full_code = f"{theme.upper()}-{short_code}"
        title = m.group(2).strip()
        return short_code, full_code, title
    return "", "", cleaned


def prettify_extracted_text(raw_text):
    """Transforme le texte brut PDFKit en Markdown lisible et structuré."""
    # Supprimer les artefacts Word/PDF fréquents et recoller les césures
    text = raw_text.replace("[Document subtitle]", "")
    text = re.sub(r"(\w)-\n(\w)", r"\1\2", text)

    out_lines = []
    for line in text.splitlines():
        s = line.strip()
        if not s:
            if out_lines and out_lines[-1] != "":
                out_lines.append("")
            continue

        # Ignorer les numéros de page isolés ("Page 1 of 57", "12")
        if re.match(r"^(Page\s+\d+(\s*(of|sur|/)\s*\d+)?|\d{1,3})$", s, re.IGNORECASE):
            continue

        # Séparateur de page discret
        m_page = re.match(r"^---\s*Page\s+(\d+)\s*---$", s)
        if m_page:
            pnum = m_page.group(1)
            if pnum != "1":
                out_lines.append("")
                out_lines.append(f"---\n###### Page {pnum}")
            continue

        # Nettoyer les lignes de table des matières ("I. Introduction...... 4")
        s = re.sub(r"\.{4,}\s*(\d+)$", r" *(p. \1)*", s)

        # Détecter les grands chapitres (I., II., III., Chapitre 1...)
        if re.match(r"^([IVXLCDM]+\.|Chapitre\s+\d+|Partie\s+\d+)\s+\S+", s):
            out_lines.append("")
            out_lines.append(f"## {s}")
            continue

        # Détecter les sous-sections numérotées (1., 1.1., 2.3.1...)
        if re.match(r"^\d+(\.\d+){0,2}[\.\)]\s+[A-ZÀ-Ÿ]", s) and len(s) < 110:
            out_lines.append("")
            out_lines.append(f"### {s}")
            continue

        # Normaliser les puces PDF en vraies listes Markdown
        if re.match(r"^[•▪▸►◦‣–—]\s*", s):
            s = re.sub(r"^[•▪▸►◦‣–—]\s*", "- ", s)
            out_lines.append(s)
            continue

        out_lines.append(s)

    cleaned = "\n".join(out_lines)
    cleaned = re.sub(r"\n{3,}", "\n\n", cleaned).strip()
    return cleaned


def batch_extract_pdfs(pdf_list):
    if not pdf_list:
        return {}
    out_dir = tempfile.mkdtemp(prefix="ulb_pdf_")
    manifest_path = os.path.join(out_dir, "manifest.json")
    mapping = {str(i): p for i, p in enumerate(pdf_list)}
    with open(manifest_path, "w", encoding="utf-8") as f:
        json.dump(mapping, f)

    swift_code = """
import Foundation
import PDFKit

let manifestPath = CommandLine.arguments[1]
let outDir = CommandLine.arguments[2]
if let data = try? Data(contentsOf: URL(fileURLWithPath: manifestPath)),
   let dict = try? JSONSerialization.jsonObject(with: data) as? [String: String] {
    for (idx, path) in dict {
        let url = URL(fileURLWithPath: path)
        if let doc = PDFDocument(url: url) {
            var out = ""
            let maxPages = min(doc.pageCount, 400)
            for i in 0..<maxPages {
                if let page = doc.page(at: i), let txt = page.string {
                    out += "\\n--- Page \\(i + 1) ---\\n" + txt
                }
            }
            let outFile = URL(fileURLWithPath: outDir).appendingPathComponent("\\(idx).txt")
            try? out.write(to: outFile, atomically: true, encoding: .utf8)
        }
    }
}
"""
    subprocess.run(["swift", "-", manifest_path, out_dir], input=swift_code, text=True, capture_output=True)
    results = {}
    for idx_str, orig_path in mapping.items():
        txt_file = os.path.join(out_dir, f"{idx_str}.txt")
        if os.path.exists(txt_file):
            with open(txt_file, "r", encoding="utf-8", errors="ignore") as tf:
                results[orig_path] = tf.read().strip()
            os.remove(txt_file)
    if os.path.exists(manifest_path):
        os.remove(manifest_path)
    os.rmdir(out_dir)
    return results


def load_state():
    if os.path.exists(STATE_FILE):
        try:
            with open(STATE_FILE, "r", encoding="utf-8") as f:
                return json.load(f)
        except Exception:
            return {}
    return {}


def save_state(state):
    with open(STATE_FILE, "w", encoding="utf-8") as f:
        json.dump(state, f, indent=2)


def rebuild_hierarchy_mocs():
    os.makedirs(INDEX_DIR, exist_ok=True)
    years = {}

    for root, dirs, files in os.walk(TARGET_DIR):
        dirs[:] = sorted([d for d in dirs if not d.startswith(".") and d != "00-Index"])
        rel = os.path.relpath(root, TARGET_DIR)
        if rel == "." or rel.startswith("00-Index"):
            continue
        parts = rel.split(os.sep)
        year = parts[0]
        theme = parts[1] if len(parts) >= 2 else "General"
        course_dir = parts[2] if len(parts) >= 3 else "_General"

        md_files = sorted([f for f in files if f.endswith(".md") and not f.startswith("_INDEX")])
        years.setdefault(year, {}).setdefault(theme, {})
        if course_dir != "_General" or md_files:
            years[year][theme].setdefault(course_dir, [])
            for f in md_files:
                rel_note = os.path.relpath(os.path.join(root, f), ULB_VAULT)[:-3]
                years[year][theme][course_dir].append((f[:-3], rel_note))

    year_links = []
    for year in sorted(years.keys()):
        year_dir = os.path.join(TARGET_DIR, year)
        os.makedirs(year_dir, exist_ok=True)
        year_moc_rel = f"{year}/_INDEX-{year}"
        year_links.append(f"- [[{year_moc_rel}|{year}]]")

        theme_links = []
        for theme in sorted(years[year].keys()):
            theme_dir = os.path.join(year_dir, theme)
            os.makedirs(theme_dir, exist_ok=True)
            theme_moc_rel = f"{year}/{theme}/_INDEX-{year}-{theme}"
            theme_links.append(f"- [[{theme_moc_rel}|{theme} ({year})]]")

            course_links = []
            for course_dir in sorted(years[year][theme].keys()):
                notes_list = years[year][theme][course_dir]
                if course_dir == "_General":
                    for title, rel_note in notes_list:
                        course_links.append(f"- [[{rel_note}|{title}]]")
                    continue

                short_code, full_code, title = parse_course_folder(theme, course_dir)
                c_dir_path = os.path.join(theme_dir, course_dir)
                os.makedirs(c_dir_path, exist_ok=True)

                moc_name = f"{full_code} - {title}" if full_code else title
                moc_slug = slugify(moc_name)
                course_moc_path = os.path.join(c_dir_path, f"{moc_slug}.md")
                course_moc_rel = f"{year}/{theme}/{course_dir}/{moc_slug}"

                aliases = [x for x in [short_code, full_code, title] if x]
                alias_yaml = "[" + ", ".join(f'"{a}"' for a in aliases) + "]"

                c_lines = [
                    "---",
                    f"tags: [cours-moc, {year.lower()}, {theme.lower()}]",
                    f"annee: {year}",
                    f"theme: {theme}",
                    f"code: {full_code or 'N/A'}",
                    f"aliases: {alias_yaml}",
                    "---",
                    f"# {moc_name}",
                    f"> [!abstract] Navigation\n> [[{theme_moc_rel}|{theme}]] · [[{year_moc_rel}|{year}]] · [[00-Index/MEMORY|Accueil ULB]]",
                    "",
                    "## Documents & Supports",
                ]
                has_docs = False
                for n_title, n_rel in notes_list:
                    if n_rel == course_moc_rel:
                        continue
                    c_lines.append(f"- [[{n_rel}|{n_title}]]")
                    has_docs = True
                if not has_docs:
                    c_lines.append("- *Dossier synchronisé (en attente de téléchargement local iCloud).*")

                write_if_changed(course_moc_path, "\n".join(c_lines) + "\n")

                course_links.append(f"- [[{course_moc_rel}|{moc_name}]]")

            t_lines = [
                "---",
                f"tags: [theme-moc, {year.lower()}, {theme.lower()}]",
                "---",
                f"# {year} — {theme}",
                f"> [!abstract] Navigation\n> [[{year_moc_rel}|{year}]] · [[00-Index/MEMORY|Accueil ULB]]",
                "",
                "## Cours de la thématique",
                *course_links,
            ]
            write_if_changed(os.path.join(ULB_VAULT, theme_moc_rel + ".md"), "\n".join(t_lines) + "\n")

        y_lines = [
            "---",
            f"tags: [annee-moc, {year.lower()}]",
            "---",
            f"# Année {year}",
            "> [!abstract] Navigation\n> [[00-Index/MEMORY|Accueil ULB]]",
            "",
            "## Thématiques",
            *theme_links,
        ]
        write_if_changed(os.path.join(ULB_VAULT, year_moc_rel + ".md"), "\n".join(y_lines) + "\n")

    mem_lines = [
        "---",
        "tags: [index, ulb, root]",
        "---",
        "# ULB — Sciences Informatiques",
        "",
        "Architecture synchronisée automatiquement (`Année / Thème / Code + Cours`).",
        "",
        "## Années d'études",
        *year_links,
    ]
    write_if_changed(os.path.join(INDEX_DIR, "MEMORY.md"), "\n".join(mem_lines) + "\n")


def sync_courses():
    if not os.path.isdir(COURS_DIR):
        return

    state = load_state()
    to_process = []
    pdfs_to_extract = []
    icloud_pending = 0

    for root, dirs, files in os.walk(COURS_DIR):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        rel_dir = os.path.relpath(root, COURS_DIR)
        if rel_dir != ".":
            os.makedirs(os.path.join(TARGET_DIR, rel_dir), exist_ok=True)

        for fname in files:
            if fname.endswith(".icloud"):
                icloud_pending += 1
                continue
            if fname.startswith("."):
                continue
            ext = os.path.splitext(fname)[1].lower()
            if ext not in {".pdf", ".md", ".txt"}:
                continue

            src_path = os.path.join(root, fname)
            mtime = os.path.getmtime(src_path)
            key = hashlib.md5(src_path.encode()).hexdigest()
            if state.get(key) == mtime:
                continue

            to_process.append((root, rel_dir, fname, ext, src_path, mtime, key))
            if ext == ".pdf":
                pdfs_to_extract.append(src_path)

    pdf_texts = batch_extract_pdfs(pdfs_to_extract)
    converted = 0

    for root, rel_dir, fname, ext, src_path, mtime, key in to_process:
        parts = [] if rel_dir == "." else rel_dir.split(os.sep)
        year = parts[0] if len(parts) >= 1 else "Divers"
        theme = parts[1] if len(parts) >= 2 else "General"
        course_dir = parts[2] if len(parts) >= 3 else ""

        short_code, full_code, course_title = ("", "", "Général")
        course_moc_link = f"[[{year}/{theme}/_INDEX-{year}-{theme}|{theme}]]"
        if course_dir:
            short_code, full_code, course_title = parse_course_folder(theme, course_dir)
            moc_name = f"{full_code} - {course_title}" if full_code else course_title
            moc_slug = slugify(moc_name)
            course_moc_link = f"[[{year}/{theme}/{course_dir}/{moc_slug}|{moc_name}]]"

        dest_folder = TARGET_DIR if rel_dir == "." else os.path.join(TARGET_DIR, rel_dir)
        os.makedirs(dest_folder, exist_ok=True)

        stem = os.path.splitext(fname)[0]
        clean_stem = slugify(stem)
        dest_md = os.path.join(dest_folder, f"{clean_stem}.md")

        if ext == ".pdf":
            raw_body = pdf_texts.get(src_path, "")
            body = prettify_extracted_text(raw_body)
        else:
            with open(src_path, "r", encoding="utf-8", errors="ignore") as f:
                body = f.read().strip()
            # Retirer l'en-tête YAML d'origine (sinon double frontmatter)
            body = re.sub(r"\A---\n[\s\S]*?\n---\n?", "", body).strip()
            if ext == ".md":
                body = rewrite_internal_links(body, os.path.dirname(root) if os.path.basename(root) else root)

        if not body:
            continue

        # Deux sources de même nom (cours.pdf + cours.md) → ne pas s'écraser
        if ext != ".md" and any(os.path.exists(os.path.join(root, stem + e)) for e in (".md", ".txt", ".pdf") if e != ext):
            dest_md = os.path.join(dest_folder, f"{clean_stem}-{ext[1:]}.md")

        truncated = len(body) > MAX_BODY
        body = body[:MAX_BODY] + ("\n\n> [!warning] Texte tronqué — ouvrir le fichier original pour la suite." if truncated else "")

        file_uri = "file://" + urllib.parse.quote(src_path)
        now = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")

        md_content = (
            f"---\n"
            f"tags: [cours, {year.lower()}, {theme.lower()}]\n"
            f"annee: {year}\n"
            f"theme: {theme}\n"
            f"code_cours: {full_code or 'N/A'}\n"
            f"cours: \"{course_title}\"\n"
            f"synced_at: {now}\n"
            f"---\n"
            f"# {stem}\n\n"
            f"> [!info] Fiche support · {year} / {theme}\n"
            f"> **Cours :** {course_moc_link} · [[00-Index/MEMORY|Accueil ULB]]\n"
            f"> **Fichier original :** [Ouvrir `{fname}`]({file_uri})\n\n"
            f"{body}\n"
        )

        # Fiche retravaillée à la main / par un agent (kb_lock ou vk_lock: true) : ne jamais l'écraser
        try:
            with open(dest_md, "r", encoding="utf-8") as f:
                locked = re.search(r"^(?:kb_lock|vk_lock):\s*true\s*$", f.read(2000), re.M) is not None
        except OSError:
            locked = False
        if not locked:
            write_if_changed(dest_md, md_content)

        state[key] = mtime
        converted += 1

    rebuild_hierarchy_mocs()
    if converted > 0:
        save_state(state)

    print(f"Mise en page terminée : {converted} fiche(s) formatée(s).")
    # Le jardinage (liens, qualité, couleurs) est fait par `kb garden` toutes les heures (launchd).


if __name__ == "__main__":
    sync_courses()
