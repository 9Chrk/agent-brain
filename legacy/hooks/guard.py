#!/usr/bin/env python3
"""Garde-fou PreToolUse : bloque l'accès aux secrets et les commandes destructives.

Exit 2 = bloquer (le message stderr est renvoyé à l'IA). Exit 0 = autoriser.
Remplace le bloc Python inline de lifecycle.sh, qui avait une erreur de syntaxe
(chaînes coupées par un vrai retour à la ligne) et laissait donc TOUT passer.
"""
import json
import re
import sys

SECRET_PATHS = [
    # .env, .env.local, .env.production… mais pas .env.example / .env_example / .env.sample / .env.template
    r"(^|[/\"'\s=])\.env(\.(?!example\b|sample\b|template\b|dist\b)[A-Za-z0-9_-]+)?(?=$|[/\"'\s;|&)])",
    r"(^|[/\s\"'])(id_rsa|id_ed25519|id_ecdsa)\b(?!\.pub)",
    r"\.(pem|p12|pfx|key)(?=$|[\s\"';|&)])",
    r"(^|[/\s\"'])(credentials|secrets|service-account)[\w-]*\.json\b",
    r"\.codex/auth\.json|\.aws/credentials|\.ssh/(?!known_hosts|config\b|[\w.-]+\.pub\b)",
]

DESTRUCTIVE = [
    r"\brm\s+(-[a-zA-Z]*[rR][a-zA-Z]*f|-[a-zA-Z]*f[a-zA-Z]*[rR]|--recursive\s+--force|--force\s+--recursive)\s+(/|~|\$HOME|\.\.|\*|/Users)(\s|$|/)",
    r"\bgit\s+push\b[^\n]*\s(--force|-f)\b(?!-with-lease)",
    r"\bgit\s+reset\s+--hard\b",
    r"\bgit\s+clean\s+-[a-zA-Z]*f[a-zA-Z]*d|\bgit\s+clean\s+-[a-zA-Z]*d[a-zA-Z]*f",
    r"\bDROP\s+(TABLE|DATABASE|SCHEMA)\b",
    r"\bTRUNCATE\s+TABLE\b",
    r"\bmkfs(\.\w+)?\b|\bdd\s+[^\n]*of=/dev/",
    r"\bsupabase\s+db\s+reset\b",
]


def main() -> int:
    if sys.stdin.isatty():
        return 0
    try:
        data = json.loads(sys.stdin.read() or "{}")
    except ValueError:
        return 0
    tool = str(data.get("tool_name", ""))
    tinput = data.get("tool_input") or {}
    # On n'analyse que les champs qui désignent un fichier ou une commande (pas le contenu écrit)
    fields = [str(tinput.get(k, "")) for k in ("command", "file_path", "path", "pattern", "notebook_path", "url")]
    blob = "\n".join(f for f in fields if f)
    if not blob:
        return 0
    for pat in SECRET_PATHS:
        if re.search(pat, blob, re.IGNORECASE):
            sys.stderr.write(f"[BLOQUÉ par guard.py] Accès à un fichier sensible refusé ({tool}). "
                             "Les .env, clés privées et tokens ne doivent jamais être lus ni affichés.\n")
            return 2
    if tool in ("Bash", "mcp__terminal__run_in_terminal") or "command" in tinput:
        for pat in DESTRUCTIVE:
            if re.search(pat, blob, re.IGNORECASE):
                sys.stderr.write(f"[BLOQUÉ par guard.py] Commande destructive ({tool}). "
                                 "Demande d'abord une confirmation explicite à Jawad.\n")
                return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
