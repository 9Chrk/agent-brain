"""Exécute et mesure le labo isolé préparé par run_lab.sh."""

from collections import Counter
import json
import os
from pathlib import Path
import resource
import select
import subprocess
import sys
import time

scripts = Path(__file__).resolve().parent
project = scripts.parent.parent
run, faults, expected = Path(sys.argv[1]).resolve(), sys.argv[2], int(sys.argv[3])
vk = Path(os.environ.get("VK_BIN", project / "target/debug/vk")).resolve(strict=True)
corpus = run / "corpus"
files = sorted(p for p in corpus.rglob("*") if p.is_symlink() or p.is_file())
if len(files) != expected:
    raise SystemExit(f"Corpus : {len(files)} fichiers au lieu de {expected}")

vault = run / "vault"
vault.mkdir()
config = run / "home/config"
config.mkdir(parents=True)
env = {**os.environ, "VK_HOME": str(config.parent), "VK_PRESETS": str(project / "presets")}


def vk_json(*args):
    return json.loads(subprocess.check_output([vk, "--json", *args], env=env))


def snapshot():
    return vk_json("queue", "--limit", str(expected))


def state_counts(jobs):
    return dict(sorted(Counter(job["state"] for job in jobs).items()))


def queued(jobs):
    return {
        (job["id"], job["stage"], job["attempts"])
        for job in jobs if job["state"] == "queued"
    }


def save_json(name, data):
    (run / name).write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


with (run / "server.log").open("w") as server_log:
    server = subprocess.Popen(
        [sys.executable, scripts / "fake_llm.py"],
        env={**os.environ, "LOG": str(run / "llm.jsonl"), "FAULTS": faults, "PORT": "0"},
        stdout=subprocess.PIPE,
        stderr=server_log,
        text=True,
    )
    try:
        if not select.select([server.stdout], [], [], 10)[0]:
            raise SystemExit("Délai de démarrage du faux serveur dépassé")
        port = int(server.stdout.readline().strip() or 0)
        if port == 0:
            raise SystemExit("Le faux serveur n'a pas démarré, voir server.log")

        profile = (scripts / "profile.lab.toml").read_text(encoding="utf-8")
        profile = profile.replace("__LAB_PORT__", str(port)).replace(
            '"__LAB_VAULT__"', json.dumps(str(vault), ensure_ascii=False)
        )
        (config / "profile.toml").write_text(profile, encoding="utf-8")

        start_add = time.monotonic()
        with (run / "add.log").open("w", encoding="utf-8") as log:
            for i in range(0, len(files), 50):
                subprocess.run([vk, "add", *files[i:i + 50]], env=env,
                               stdout=log, stderr=subprocess.STDOUT, check=True)
        add_seconds = round(time.monotonic() - start_add, 2)
        jobs = snapshot()
        save_json("queue-added.json", jobs)
        added = len(jobs)
        before = queued(jobs)
        passes = []
        with (run / "run.log").open("w", encoding="utf-8") as log:
            # Chaque commande peut s'arrêter au premier job remis en file.
            # Reprendre tant que les jobs ou leurs tentatives progressent.
            while before and len(passes) < 3 * added + 1:
                if server.poll() is not None:
                    raise SystemExit("Le faux serveur a quitté pendant le test, voir server.log")
                start = time.monotonic()
                result = subprocess.run([vk, "run", "--max", str(3 * added + 1)], env=env,
                                        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                        text=True, check=False)
                seconds = round(time.monotonic() - start, 3)
                log.write(result.stdout)
                log.flush()
                result.check_returncode()
                jobs = snapshot()
                after = queued(jobs)
                passes.append({"seconds": seconds, "output": result.stdout.strip(),
                               "states": state_counts(jobs)})
                if len(passes) == 1:
                    save_json("queue-first.json", jobs)
                    save_json("status-first.json", vk_json("status"))
                    print(f"Premier vk run ({seconds} s) : {passes[0]['states']}", flush=True)
                if before == after:
                    break
                before = after

        save_json("passes.json", passes)
        save_json("queue-final.json", jobs)
        save_json("status-final.json", vk_json("status"))
        notes = sum(1 for p in vault.rglob("*.md") if p.is_file())
        lines = (run / "add.log").read_text(encoding="utf-8").splitlines()
        summary = {
            "files": len(files),
            "added": added,
            "duplicates": sum(line.startswith("= ") for line in lines),
            "add_errors": sum(line.startswith("✗ ") for line in lines),
            "add_seconds": add_seconds,
            "passes": len(passes),
            "run_seconds": round(sum(entry["seconds"] for entry in passes), 2),
            "peak_vk_mib": round(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss /
                                 (1024 ** 2 if sys.platform == "darwin" else 1024), 1),
            "states": state_counts(jobs),
            "vault_md": notes,
        }
        save_json("summary.json", summary)
        print(json.dumps(summary, ensure_ascii=False, indent=2))
        if server.poll() is not None:
            raise SystemExit("Le faux serveur a quitté pendant le test, voir server.log")
        if queued(jobs):
            raise SystemExit("Il reste des jobs en file, voir queue-final.json")
    finally:
        server.terminate()
        try:
            server.wait(timeout=5)
        except subprocess.TimeoutExpired:
            server.kill()
            server.wait()
