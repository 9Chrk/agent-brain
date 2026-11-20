"""Tests unitaires pour la Phase 4 : Moteur de recherche FTS5."""
import os
import sqlite3
import tempfile
import unittest

from kb import search


class TestSearchFTS5(unittest.TestCase):
    def setUp(self):
        self.tmp_dir = tempfile.mkdtemp()
        self.db_path = os.path.join(self.tmp_dir, "test_search.db")
        search.init_search_db(self.db_path)

    def test_sanitize_query(self):
        q1 = 'retry "preflight" error: 500!'
        clean1 = search.sanitize_fts_query(q1)
        self.assertIn('"retry"*', clean1)
        self.assertIn('"preflight"*', clean1)
        self.assertIn('"error"*', clean1)
        self.assertNotIn(":", clean1)

    def test_indexing_and_searching(self):
        # Création de deux fausses notes
        note1_path = os.path.join(self.tmp_dir, "runbook_retry.md")
        with open(note1_path, "w", encoding="utf-8") as f:
            f.write("""---
title: Solution aux retries parallèles
type: runbook
project_id: lic-booking
status: confirmed
tags: [runbook, backend, stripe]
---
# Solution aux retries parallèles

Pour résoudre le bug de réservation concurrente, nous avons implémenté un preflight avec verrou pessimiste.
""")

        note2_path = os.path.join(self.tmp_dir, "auth_design.md")
        with open(note2_path, "w", encoding="utf-8") as f:
            f.write("""---
title: Architecture Authentification
type: architecture_decision
project_id: personal-vault
status: confirmed
---
# Architecture Authentification

Authentification par tokens JWT asymétriques avec rotation de clés Ed25519.
""")

        # Indexer les deux notes
        search.index_single_note("AgentMemory", note1_path, "03-Debug-Runbooks/runbook_retry.md", db_path=self.db_path)
        search.index_single_note("PersonalVault", note2_path, "02-Architecture/auth_design.md", db_path=self.db_path)

        # 1. Recherche par mot-clé précis
        res1 = search.search("réservation concurrente preflight", db_path=self.db_path)
        self.assertEqual(len(res1), 1)
        self.assertEqual(res1[0]["title"], "Solution aux retries parallèles")
        self.assertEqual(res1[0]["project_id"], "lic-booking")
        self.assertIn("preflight", res1[0]["snippet"])

        # 2. Recherche avec filtre de projet
        res_filter = search.search("authentification", project_id="lic-booking", db_path=self.db_path)
        self.assertEqual(len(res_filter), 0)

        res_filter2 = search.search("authentification", project_id="personal-vault", db_path=self.db_path)
        self.assertEqual(len(res_filter2), 1)
        self.assertEqual(res_filter2[0]["title"], "Architecture Authentification")

        # 3. Test de formatage
        formatted = search.format_search_results(res1)
        self.assertIn("Solution aux retries parallèles", formatted)
        self.assertIn("Extrait :", formatted)


if __name__ == "__main__":
    unittest.main()
