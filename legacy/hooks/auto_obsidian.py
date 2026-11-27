#!/usr/bin/env python3
"""Compatibilité : l'ancien jardinier est remplacé par `kb garden` (~/.agents/kb).

Les modes 'garden' et 'session' redirigent vers kb. Le mode 'session' (journal git
recopié à chaque réponse de l'IA, source de notes de 9 000 lignes) est supprimé :
les récaps de session sont désormais faits par la capture LLM (AgentMemory/05-Sessions).
"""
import os
import subprocess
import sys

if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "garden"
    if mode == "garden":
        sys.exit(subprocess.call(["/usr/bin/python3", "-m", "kb", "garden"], cwd=os.path.expanduser("~/.agents")))
    sys.exit(0)
