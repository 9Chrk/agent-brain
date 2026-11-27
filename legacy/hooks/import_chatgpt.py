#!/usr/bin/env python3
"""Compatibilité : redirige vers `kb import-chatgpt <export.zip|conversations.json> [--distill]`.

Nouveau comportement : suit le fil affiché (pas les branches abandonnées), anti-doublon
par conversation, archive dans PersonalVault/99-Archives/chatgpt/, et avec --distill
crée des notes structurées via LLM dans le bon coffre.
"""
import os
import subprocess
import sys

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage : import_chatgpt.py <export.zip|conversations.json> [--distill]")
        sys.exit(1)
    sys.exit(subprocess.call(["/usr/bin/python3", "-m", "kb", "import-chatgpt", os.path.abspath(os.path.expanduser(sys.argv[1]))] + sys.argv[2:],
                             cwd=os.path.expanduser("~/.agents")))
