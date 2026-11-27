"""CLI du pipeline de connaissances.  Usage : python3 -m kb <commande>  (depuis ~/.agents)

  garden                 liens + index + couleurs + rapport qualité + worker SQLite + FTS5
  search "<requête>"     recherche plein texte instantanée (< 10 ms, SQLite FTS5)
  index                  reconstruit l'index plein texte FTS5
  worker [max]           traite les tâches en attente de la file SQLite avec Qwen local
  status                 état : LLM local, file SQLite, derniers journaux
  lint [--fix]           rapport qualité (00-Index/QUALITE.md de chaque coffre)
  graph                  couleurs du graphe seules
  ingest                 traite le dossier de dépôt ~/Inbox-Obsidian
"""
from __future__ import annotations

import argparse
import os
import sys

from . import capture, graph, ingest, linker, lint, llm, queue, search, worker
from . import vaultlib as V


def drain_queue() -> int:
    if not V.config()["capture"].get("enabled", True):
        return 0
    # 1. Ancien drain de secours si des jobs json résiduels existent
    old_done = llm.drain({"capture": capture.run_job, "distill": ingest.run_distill_job})
    # 2. Worker local SQLite
    worker_done = worker.run_worker(max_jobs=10)
    return old_done + worker_done


def garden() -> None:
    cfg = V.config()
    report = []
    with V.vault_lock(timeout_s=300):
        for name, vcfg in cfg["vaults"].items():
            if not os.path.isdir(V.vault_path(name)):
                continue
            if vcfg.get("gardened"):
                n = linker.link_vault(name)
                linker.auto_index(name)
                report.append(f"{name}: {n} note(s) liée(s)")
            graph.apply(name)
            report.append(f"{name}: {lint.write_report(name)} point(s) qualité")
    done = drain_queue()
    if done:
        report.append(f"file d'attente : {done} tâche(s) traitée(s)")
    report += ingest.run()
    for r in report:
        V.log("garden", r)
    print("\n".join(report))


def status() -> None:
    print("Backend LLM :", llm.status())
    q_stats = queue.get_queue_stats()
    print(f"File SQLite : pending={q_stats['pending']}, processing={q_stats['processing']}, retry={q_stats['retry']}, failed={q_stats['failed']}, completed={q_stats['completed']}")
    pend = llm.pending()
    if pend:
        print(f"File legacy (JSON) : {len(pend)} tâche(s)")
    print("Dépôt :", os.path.expanduser(V.config()["routing"]["inbox_dir"]))
    logf = os.path.join(V.LOG_DIR, "kb.log")
    if os.path.exists(logf):
        print("--- derniers journaux ---")
        print("".join(open(logf, encoding="utf-8").readlines()[-15:]))


def main(argv: list) -> int:
    if not argv:
        print(__doc__)
        return 0
    cmd, args = argv[0], argv[1:]
    if cmd == "garden":
        garden()
    elif cmd == "lint":
        for n in V.vault_names():
            if "--fix" in args:
                with V.vault_lock():
                    print(n, "en-têtes complétés :", lint.fix_schema(n))
            print(n, lint.write_report(n))
    elif cmd == "graph":
        for n in V.vault_names():
            print(n, "modifié" if graph.apply(n) else "inchangé")
    elif cmd == "ingest":
        print("\n".join(ingest.run()) or "Dépôt vide.")
    elif cmd == "queue":
        print(f"{drain_queue()} tâche(s) rejouée(s), {len(llm.pending())} restante(s)")
    elif cmd == "worker":
        max_j = int(args[0]) if args and args[0].isdigit() else 10
        done = worker.run_worker(max_jobs=max_j)
        print(f"Worker local : {done} tâche(s) traitée(s)")
    elif cmd == "clean":
        from . import cleaner
        sys.argv = ["kb clean"] + args
        return cleaner.main()
    elif cmd == "index":
        n = search.rebuild_index()
        print(f"Index FTS5 reconstruit : {n} note(s) indexée(s).")
    elif cmd == "search":
        if not args:
            print("Usage: kb search \"<mots-clés>\" [--project P] [--vault V] [--limit N]")
            return 1
        query = args[0]
        parser = argparse.ArgumentParser()
        parser.add_argument("--project", "-p", default=None)
        parser.add_argument("--vault", "-v", default=None)
        parser.add_argument("--limit", "-l", type=int, default=5)
        parsed, _ = parser.parse_known_args(args[1:])
        results = search.search(query, project_id=parsed.project, vault=parsed.vault, limit=parsed.limit)
        print(search.format_search_results(results))
    elif cmd == "import-chatgpt":
        from .importers import chatgpt
        print(chatgpt.import_export(os.path.expanduser(args[0]), distill_new="--distill" in args))
    elif cmd == "capture-hook":
        return capture.hook_entry(args[0] if args else "Stop")
    elif cmd == "capture-worker":
        return capture.worker_entry(*args[:4])
    elif cmd == "capture-now":
        cwd = args[1] if len(args) > 1 and not args[1].startswith("--") else os.getcwd()
        sid = os.path.splitext(os.path.basename(args[0]))[0]
        print(capture.process("Manual", args[0], sid, cwd, force_recap="--recap" in args))
    elif cmd == "status":
        status()
    else:
        print(__doc__)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
