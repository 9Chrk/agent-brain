"""Tests unitaires pour la Phase 2 : file SQLite et hooks légers."""
import json
import os
import tempfile
import time
import unittest

from kb import hook, queue


class TestQueueSQLite(unittest.TestCase):
    def setUp(self):
        self.tmp_dir = tempfile.mkdtemp()
        self.db_path = os.path.join(self.tmp_dir, "test_queue.sqlite")
        queue.init_db(self.db_path)

    def test_enqueue_and_fetch(self):
        job_id = queue.enqueue_event(
            session_id="sess-123",
            project_id="test-proj",
            event_type="Stop",
            source_path="/tmp/test.jsonl",
            cursor=10,
            db_path=self.db_path,
        )
        self.assertIsNotNone(job_id)

        # Vérifier fetch_next_job
        job = queue.fetch_next_job(db_path=self.db_path)
        self.assertIsNotNone(job)
        self.assertEqual(job["job_id"], job_id)
        self.assertEqual(job["status"], "processing")
        self.assertEqual(job["attempt_count"], 1)

        # Marquer comme terminé
        queue.mark_completed(job_id, db_path=self.db_path)
        stats = queue.get_queue_stats(db_path=self.db_path)
        self.assertEqual(stats["completed"], 1)
        self.assertEqual(stats["processing"], 0)

    def test_idempotence_no_duplicate_cursor(self):
        job_1 = queue.enqueue_event(
            session_id="sess-abc",
            project_id="test-proj",
            event_type="Stop",
            source_path="/tmp/test.jsonl",
            cursor=5,
            db_path=self.db_path,
        )
        self.assertIsNotNone(job_1)

        # Même session, même curseur -> aucun nouveau job
        job_2 = queue.enqueue_event(
            session_id="sess-abc",
            project_id="test-proj",
            event_type="Stop",
            source_path="/tmp/test.jsonl",
            cursor=5,
            db_path=self.db_path,
        )
        self.assertIsNone(job_2)

        # Nouveau curseur (progrès) -> nouveau job
        job_3 = queue.enqueue_event(
            session_id="sess-abc",
            project_id="test-proj",
            event_type="Stop",
            source_path="/tmp/test.jsonl",
            cursor=12,
            db_path=self.db_path,
        )
        self.assertIsNotNone(job_3)

    def test_retry_and_fail_cycle(self):
        job_id = queue.enqueue_event(
            session_id="sess-err",
            project_id="proj-err",
            event_type="Stop",
            source_path="/tmp/test.jsonl",
            cursor=1,
            db_path=self.db_path,
        )
        job = queue.fetch_next_job(db_path=self.db_path)
        queue.mark_retry(job_id, "Temporary network error", max_attempts=2, db_path=self.db_path)

        stats = queue.get_queue_stats(db_path=self.db_path)
        self.assertEqual(stats["retry"], 1)

        # 2ème tentative (max_attempts atteint)
        job2 = queue.fetch_next_job(db_path=self.db_path)
        queue.mark_retry(job_id, "Fatal error", max_attempts=2, db_path=self.db_path)

        stats2 = queue.get_queue_stats(db_path=self.db_path)
        self.assertEqual(stats2["failed"], 1)


class TestHookPerformance(unittest.TestCase):
    def test_checkpoint_execution_time(self):
        tmp_dir = tempfile.TemporaryDirectory()
        self.addCleanup(tmp_dir.cleanup)
        db_path = os.path.join(tmp_dir.name, "checkpoint.sqlite")
        queue.init_db(db_path)
        # Création d'un faux fichier transcript
        with tempfile.NamedTemporaryFile("w", delete=False) as tf:
            for i in range(20):
                tf.write(json.dumps({"type": "user", "message": {"text": f"tour {i}"}}) + "\n")
            transcript_path = tf.name

        try:
            # Mesure du temps d'exécution
            t0 = time.perf_counter()
            project_id, _ = hook.detect_project("/tmp")
            cursor = hook.get_transcript_cursor(transcript_path)
            job_id = queue.enqueue_event("test-speed-sess", project_id, "checkpoint", transcript_path, cursor, db_path=db_path)
            elapsed_ms = (time.perf_counter() - t0) * 1000

            self.assertIsNotNone(job_id)
            if os.environ.get("KB_TEST_PERF") == "1":
                self.assertLess(elapsed_ms, 30.0, f"Le hook a mis {elapsed_ms:.2f} ms (seuil max 30 ms)")
        finally:
            os.remove(transcript_path)


if __name__ == "__main__":
    unittest.main()
