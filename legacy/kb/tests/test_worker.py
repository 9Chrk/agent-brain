"""Tests unitaires pour la Phase 3 : Worker et consolidation des faits."""
import json
import os
import tempfile
import unittest
from unittest.mock import patch

from kb import worker
from kb import vaultlib as V


class TestWorkerLogic(unittest.TestCase):
    def test_apply_fact_confirmed_vs_hypothesis(self):
        vault = tempfile.TemporaryDirectory()
        self.addCleanup(vault.cleanup)
        vault_path = patch.object(V, "vault_path", return_value=vault.name)
        vault_path.start()
        self.addCleanup(vault_path.stop)
        # Un fait 'hypothesis' ne doit PAS être consolidé
        hyp_fact = {
            "type": "architecture_decision",
            "status": "hypothesis",
            "title": "Hypothèse de cache Redis",
            "content": "On pourrait peut-être ajouter Redis.",
            "source_refs": ["discussion"],
        }
        res = worker.apply_fact(hyp_fact, "test-proj", "sess-test")
        self.assertFalse(res)

        # Un fait 'confirmed' doit être consolidé
        conf_fact = {
            "type": "architecture_decision",
            "status": "confirmed",
            "title": "Adoption SQLite WAL",
            "content": "Utilisation de SQLite en mode WAL pour la concurrence.",
            "rationale": "Évite les verrous d'écriture.",
            "source_refs": ["benchmarks réussis"],
        }
        res_conf = worker.apply_fact(conf_fact, "test-proj", "sess-test")
        self.assertTrue(res_conf)

        # Vérifier que la note a bien été créée dans AgentMemory/02-Architecture/
        rel = f"02-Architecture/{V.slugify(conf_fact['title'])}"
        note_path = V.resolve_note("AgentMemory", rel)
        self.assertIsNotNone(note_path)
        self.assertTrue(os.path.isfile(note_path))

    def test_parse_spool_transcript(self):
        with tempfile.NamedTemporaryFile("w", delete=False) as tf:
            tf.write(json.dumps({"type": "user", "message": {"content": "Peux-tu fixer ce bug ?"}}) + "\n")
            tf.write(json.dumps({"type": "assistant", "message": {"content": [{"type": "text", "text": "Bug corrigé dans db.py."}]}}) + "\n")
            spool_file = tf.name

        try:
            turns = worker.parse_spool_transcript(spool_file)
            self.assertEqual(len(turns), 2)
            self.assertEqual(turns[0]["role"], "user")
            self.assertIn("fixer ce bug", turns[0]["text"])
            self.assertEqual(turns[1]["role"], "assistant")
            self.assertIn("Bug corrigé", turns[1]["text"])
        finally:
            os.remove(spool_file)


if __name__ == "__main__":
    unittest.main()
