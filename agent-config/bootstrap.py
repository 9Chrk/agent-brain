#!/usr/bin/env python3
import argparse
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import tempfile
from pathlib import Path

HOME = os.path.expanduser("~")
AGENTS_DIR = os.path.join(HOME, ".agents")
OBSIDIAN_DIR = os.path.join(HOME, "Obsidian")
GITHUB_USER = "9Chrk"

parser = argparse.ArgumentParser(description="Configurer les fichiers communs des agents.")
parser.add_argument("--mcp-version", metavar="X.Y.Z", help="Ajouter les MCP Obsidian avec cette version exacte de mcp-obsidian.")
args = parser.parse_args()
if args.mcp_version and not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?", args.mcp_version):
    parser.error("--mcp-version exige une version exacte X.Y.Z")

def read_config(path):
    if path.is_symlink():
        raise ValueError(f"{path} est un lien symbolique : éditez la cible explicitement")
    try:
        return path.read_text(encoding="utf-8")
    except FileNotFoundError:
        return None

def save_config(path, old, updated):
    if old == updated:
        return
    if read_config(path) != old:
        raise ValueError(f"{path} a changé pendant le bootstrap : relancez la commande")
    mode = stat.S_IMODE(path.stat().st_mode) if old is not None else 0o600
    if old is not None:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, prefix=f"{path.name}.backup-", delete=False) as backup:
            backup.write(old)
            backup.flush()
            os.fsync(backup.fileno())
    with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, prefix=f".{path.name}.", delete=False) as pending:
        temporary = Path(pending.name)
        try:
            pending.write(updated)
            pending.flush()
            os.fsync(pending.fileno())
            os.chmod(temporary, mode)
            pending.close()
            os.replace(temporary, path)
        finally:
            temporary.unlink(missing_ok=True)

def plan_mcp(version):
    import tomllib

    claude_path = Path(HOME) / ".claude.json"
    codex_path = Path(HOME) / ".codex" / "config.toml"
    original_claude = read_config(claude_path)
    original_codex = read_config(codex_path)
    claude = json.loads(original_claude) if original_claude is not None else {}
    codex = tomllib.loads(original_codex or "")
    if not isinstance(claude, dict):
        raise ValueError(f"{claude_path} doit contenir un objet JSON")
    mcp = claude.setdefault("mcpServers", {})
    codex_mcp = codex.get("mcp_servers", {})
    if not isinstance(mcp, dict) or not isinstance(codex_mcp, dict):
        raise ValueError("La configuration des MCP doit être une table")

    toml = original_codex or ""
    claude_changed = False
    package = f"mcp-obsidian@{version}"
    for server, vault in [("obsidian", "AgentMemory"), ("personal-vault", "PersonalVault"), ("ulb-courses", "ULBVault")]:
        arguments = ["-y", package, os.path.join(OBSIDIAN_DIR, vault)]
        if server not in mcp:
            mcp[server] = {"type": "stdio", "command": "npx", "args": arguments}
            claude_changed = True
        if server not in codex_mcp:
            toml += f'\n[mcp_servers.{server}]\ncommand = "npx"\nargs = {json.dumps(arguments, ensure_ascii=False)}\n'

    # Vérifie aussi qu'une nouvelle section est compatible avec la forme TOML existante.
    tomllib.loads(toml)
    new_claude = json.dumps(claude, ensure_ascii=False, indent=2) + "\n" if claude_changed else original_claude
    return [(claude_path, original_claude, new_claude), (codex_path, original_codex, toml)]

updates = []
if args.mcp_version:
    try:
        updates = plan_mcp(args.mcp_version)
    except (ImportError, OSError, ValueError) as error:
        parser.error(f"configuration MCP inchangée : {error}")

os.makedirs(OBSIDIAN_DIR, exist_ok=True)

# 1. Cloner AgentMemory et PersonalVault depuis GitHub s'ils n'existent pas encore
for vault_name, repo_name in [("AgentMemory", "agent-memory-vault"), ("PersonalVault", "personal-vault")]:
    target = os.path.join(OBSIDIAN_DIR, vault_name)
    if not os.path.isdir(target):
        print(f"Clonage de {vault_name}...")
        subprocess.run(["git", "clone", f"https://github.com/{GITHUB_USER}/{repo_name}.git", target], check=False)

os.makedirs(os.path.join(OBSIDIAN_DIR, "ULBVault"), exist_ok=True)

# 2. Lier AGENTS.md et skills vers Codex et Claude Code
codex_dir = os.path.join(HOME, ".codex")
claude_dir = os.path.join(HOME, ".claude")
os.makedirs(codex_dir, exist_ok=True)
os.makedirs(claude_dir, exist_ok=True)

def ensure_symlink(src, dst):
    if os.path.islink(dst) or os.path.exists(dst):
        return
    try:
        os.symlink(src, dst)
    except OSError:
        if os.path.isdir(src):
            shutil.copytree(src, dst)
        else:
            shutil.copy2(src, dst)

ensure_symlink(os.path.join(AGENTS_DIR, "agent-config", "AGENTS.md"), os.path.join(codex_dir, "AGENTS.md"))
ensure_symlink(os.path.join(AGENTS_DIR, "agent-config", "AGENTS.md"), os.path.join(claude_dir, "CLAUDE.md"))
ensure_symlink(os.path.join(AGENTS_DIR, "skills"), os.path.join(codex_dir, "skills"))
ensure_symlink(os.path.join(AGENTS_DIR, "skills"), os.path.join(claude_dir, "skills"))

try:
    for path, old, updated in updates:
        save_config(path, old, updated)
except (OSError, ValueError) as error:
    parser.error(f"écriture de la configuration MCP arrêtée : {error}")

print(f"Installation terminée sur {platform.system()} ({HOME}).")
print("Suite recommandée : configurer Vault Keeper (`vk init` ou l'application) puis brancher les hooks via ~/.agents/agent-config/hooks/install-vk-hooks.sh.")

