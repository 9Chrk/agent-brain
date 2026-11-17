#!/usr/bin/env python3
import datetime
import json
import os
import re
import subprocess
import sys

HOME = os.path.expanduser("~")
OUT_DIR = os.path.join(HOME, "Obsidian", "PersonalVault", "03-Ressources", "ChatGPT-History")
GARDENER = os.path.join(HOME, ".agents", "hooks", "auto_obsidian.py")


def extract_messages(mapping):
    messages = []
    for node in mapping.values():
        msg = node.get("message")
        if not msg:
            continue
        role = msg.get("author", {}).get("role")
        if role not in {"user", "assistant"}:
            continue
        parts = msg.get("content", {}).get("parts", [])
        text_parts = [p for p in parts if isinstance(p, str) and p.strip()]
        if not text_parts:
            continue
        ts = msg.get("create_time") or 0
        messages.append((ts, role, "\n".join(text_parts)))
    messages.sort(key=lambda x: x[0])
    return messages


def run_import(json_path):
    if not os.path.isfile(json_path):
        print(f"Fichier introuvable : {json_path}")
        sys.exit(1)

    os.makedirs(OUT_DIR, exist_ok=True)
    with open(json_path, "r", encoding="utf-8") as f:
        conversations = json.load(f)

    created = 0
    for conv in conversations:
        title = conv.get("title") or "Conversation sans titre"
        create_ts = conv.get("create_time") or 0
        date_str = datetime.datetime.fromtimestamp(create_ts).strftime("%Y-%m-%d") if create_ts else "unknown-date"
        messages = extract_messages(conv.get("mapping", {}))
        if len(messages) < 2:
            continue

        slug = re.sub(r"[^a-zA-Z0-9À-ÿ_-]+", "-", title).strip("-")[:70] or "chat"
        fname = f"{date_str}-{slug}.md"
        fpath = os.path.join(OUT_DIR, fname)

        lines = [
            "---",
            "tags: [chatgpt, archive]",
            f"date: {date_str}",
            "---",
            f"# {title}",
            "Retour : [[00-Index/MEMORY|Index Personnel]] | [[00-Index/AUTO-INDEX|Index Automatique]]",
            "",
        ]
        for _, role, text in messages:
            speaker = "Moi" if role == "user" else "ChatGPT"
            lines.append(f"### {speaker}")
            lines.append(text.strip())
            lines.append("")

        with open(fpath, "w", encoding="utf-8") as out:
            out.write("\n".join(lines))
        created += 1

    print(f"Import terminé : {created} conversations converties dans {OUT_DIR}")
    if os.path.exists(GARDENER):
        subprocess.run(["python3", GARDENER, "garden"], check=False)


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage : python3 ~/.agents/hooks/import_chatgpt.py ~/Downloads/conversations.json")
        sys.exit(1)
    run_import(os.path.expanduser(sys.argv[1]))
