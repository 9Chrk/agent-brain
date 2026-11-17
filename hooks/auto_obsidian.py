#!/usr/bin/env python3
import datetime
import os
import re
import subprocess
import sys

HOME = os.path.expanduser("~")
AGENT_VAULT = os.path.join(HOME, "Obsidian", "AgentMemory")
PERSONAL_VAULT = os.path.join(HOME, "Obsidian", "PersonalVault")


def collect_notes(vault_dir):
    notes = {}
    for root, _, files in os.walk(vault_dir):
        if "/." in root:
            continue
        for fname in files:
            if not fname.endswith(".md"):
                continue
            stem = fname[:-3]
            if len(stem) < 4 or stem.upper() in {"README", "MEMORY", "INDEX"}:
                continue
            full_path = os.path.join(root, fname)
            rel_no_ext = os.path.relpath(full_path, vault_dir)[:-3]
            notes[stem] = rel_no_ext
    return notes


def auto_link_vault(vault_dir):
    if not os.path.isdir(vault_dir):
        return
    notes = collect_notes(vault_dir)
    if not notes:
        return

    sorted_stems = sorted(notes.keys(), key=len, reverse=True)
    all_rel_paths = []

    for root, _, files in os.walk(vault_dir):
        if "/." in root:
            continue
        for fname in files:
            if not fname.endswith(".md"):
                continue
            full_path = os.path.join(root, fname)
            rel_no_ext = os.path.relpath(full_path, vault_dir)[:-3]
            all_rel_paths.append(rel_no_ext)

            if fname in {"MEMORY.md", "AUTO-INDEX.md"}:
                continue

            with open(full_path, "r", encoding="utf-8", errors="ignore") as f:
                content = f.read()

            # Séparer les blocs de code pour ne jamais injecter de [[...]] dans du code
            parts = re.split(r"(```[\s\S]*?```|`[^`\n]+`)", content)
            changed = False

            for stem in sorted_stems:
                target_rel = notes[stem]
                if target_rel == rel_no_ext:
                    continue
                if f"[[{target_rel}" in content or f"[[{stem}" in content:
                    continue

                pattern = re.compile(rf"(?<![\[\w/])({re.escape(stem)})(?![\]\w/])", re.IGNORECASE)
                for idx in range(0, len(parts), 2):
                    if parts[idx].startswith("---"):
                        continue
                    new_part, count = pattern.subn(rf"[[{target_rel}|\1]]", parts[idx], count=1)
                    if count > 0:
                        parts[idx] = new_part
                        changed = True
                        break

            if changed:
                with open(full_path, "w", encoding="utf-8") as f:
                    f.write("".join(parts))

    # Générer un index automatique complet pour éviter toute note orpheline
    index_dir = os.path.join(vault_dir, "00-Index")
    os.makedirs(index_dir, exist_ok=True)
    auto_index_path = os.path.join(index_dir, "AUTO-INDEX.md")
    lines = [
        "---",
        "tags: [auto-index]",
        "---",
        "# Index Automatique du Coffre",
        "",
        f"Dernière synchronisation : {datetime.datetime.now().strftime('%Y-%m-%d %H:%M')}",
        "",
    ]
    for rel in sorted(all_rel_paths):
        if rel.endswith("AUTO-INDEX"):
            continue
        lines.append(f"- [[{rel}]]")

    with open(auto_index_path, "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def capture_git_session(cwd):
    if not os.path.isdir(cwd):
        return
    try:
        inside = subprocess.run(
            ["git", "-C", cwd, "rev-parse", "--is-inside-work-tree"],
            capture_output=True, text=True
        )
        if inside.returncode != 0:
            return

        top = subprocess.run(
            ["git", "-C", cwd, "rev-parse", "--show-toplevel"],
            capture_output=True, text=True
        ).stdout.strip()
        repo_name = os.path.basename(top) or "projet-inconnu"
        branch = subprocess.run(
            ["git", "-C", cwd, "rev-parse", "--abbrev-ref", "HEAD"],
            capture_output=True, text=True
        ).stdout.strip()
        status = subprocess.run(
            ["git", "-C", cwd, "status", "--porcelain"],
            capture_output=True, text=True
        ).stdout.strip()
        last_commits = subprocess.run(
            ["git", "-C", cwd, "log", "-n", "3", "--oneline"],
            capture_output=True, text=True
        ).stdout.strip()

        proj_dir = os.path.join(AGENT_VAULT, "01-Projets")
        os.makedirs(proj_dir, exist_ok=True)
        note_path = os.path.join(proj_dir, f"{repo_name}.md")
        now = datetime.datetime.now().strftime("%Y-%m-%d %H:%M")

        if not os.path.exists(note_path):
            with open(note_path, "w", encoding="utf-8") as f:
                f.write(
                    f"---\ntags: [projet, auto]\n---\n"
                    f"# {repo_name}\n"
                    f"Retour : [[00-Index/MEMORY|Index Principal]] | [[00-Index/AUTO-INDEX|Index Auto]]\n\n"
                    f"## Journal automatique des sessions\n"
                )

        entry = [f"\n### Session du {now} (branche `{branch}`)"]
        if last_commits:
            entry.append("**Derniers commits :**\n```text\n" + last_commits + "\n```")
        if status:
            entry.append("**Fichiers modifiés en cours :**\n```text\n" + "\n".join(status.splitlines()[:15]) + "\n```")

        for tracker in ["task_plan.md", "findings.md", "progress.md"]:
            tpath = os.path.join(top, tracker)
            if os.path.exists(tpath):
                with open(tpath, "r", encoding="utf-8", errors="ignore") as tf:
                    excerpt = "\n".join(tf.read().splitlines()[:25]).strip()
                if excerpt:
                    entry.append(f"**Extrait `{tracker}` :**\n```markdown\n{excerpt}\n```")

        if len(entry) > 1:
            with open(note_path, "a", encoding="utf-8") as f:
                f.write("\n".join(entry) + "\n")

        # Ajouter le lien du projet dans MEMORY.md s'il n'y est pas déjà
        memory_path = os.path.join(AGENT_VAULT, "00-Index", "MEMORY.md")
        if os.path.exists(memory_path):
            mem_txt = open(memory_path, "r", encoding="utf-8").read()
            link_str = f"[[01-Projets/{repo_name}|{repo_name}]]"
            if f"01-Projets/{repo_name}" not in mem_txt:
                with open(memory_path, "a", encoding="utf-8") as f:
                    f.write(f"\n- {link_str} *(ajouté automatiquement)*\n")
    except Exception:
        pass


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "garden"
    target_cwd = sys.argv[2] if len(sys.argv) > 2 else os.getcwd()
    if mode == "session":
        capture_git_session(target_cwd)
    auto_link_vault(AGENT_VAULT)
    auto_link_vault(PERSONAL_VAULT)
