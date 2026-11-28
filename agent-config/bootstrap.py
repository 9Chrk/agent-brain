#!/usr/bin/env python3
import json
import os
import platform
import shutil
import subprocess

HOME = os.path.expanduser("~")
AGENTS_DIR = os.path.join(HOME, ".agents")
OBSIDIAN_DIR = os.path.join(HOME, "Obsidian")
GITHUB_USER = "9Chrk"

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

# 3. Configurer les 3 serveurs MCP dans Claude Code (~/.claude.json)
claude_json_path = os.path.join(HOME, ".claude.json")
claude_cfg = {}
if os.path.exists(claude_json_path):
    try:
        with open(claude_json_path, "r", encoding="utf-8") as f:
            claude_cfg = json.load(f)
    except Exception:
        claude_cfg = {}

mcp = claude_cfg.setdefault("mcpServers", {})
mcp["obsidian"] = {"type": "stdio", "command": "npx", "args": ["-y", "mcp-obsidian", os.path.join(OBSIDIAN_DIR, "AgentMemory")]}
mcp["personal-vault"] = {"type": "stdio", "command": "npx", "args": ["-y", "mcp-obsidian", os.path.join(OBSIDIAN_DIR, "PersonalVault")]}
mcp["ulb-courses"] = {"type": "stdio", "command": "npx", "args": ["-y", "mcp-obsidian", os.path.join(OBSIDIAN_DIR, "ULBVault")]}

with open(claude_json_path, "w", encoding="utf-8") as f:
    json.dump(claude_cfg, f, indent=2)

# 4. Configurer les 3 serveurs MCP dans Codex (~/.codex/config.toml)
codex_toml_path = os.path.join(codex_dir, "config.toml")
toml_txt = open(codex_toml_path, "r", encoding="utf-8").read() if os.path.exists(codex_toml_path) else ""
for srv, vname in [("obsidian", "AgentMemory"), ("personal-vault", "PersonalVault"), ("ulb-courses", "ULBVault")]:
    header = f"[mcp_servers.{srv}]"
    if header not in toml_txt:
        vpath = os.path.join(OBSIDIAN_DIR, vname).replace("\\", "/")
        toml_txt += f'\n{header}\ncommand = "npx"\nargs = ["-y", "mcp-obsidian", "{vpath}"]\n'
with open(codex_toml_path, "w", encoding="utf-8") as f:
    f.write(toml_txt)

print(f"Installation terminée sur {platform.system()} ({HOME}).")
print("Suite recommandée : configurer Vault Keeper (`vk init` ou l'application) puis brancher les hooks via ~/.agents/agent-config/hooks/install-vk-hooks.sh.")

