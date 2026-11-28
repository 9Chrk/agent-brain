"""Tests unitaires pour la Phase 1 : validation et backend Ollama."""
import sys
import unittest

from kb import llm, validators


class TestValidators(unittest.TestCase):
    def setUp(self):
        self.schema = {
            "type": "object",
            "properties": {
                "title": {"type": "string"},
                "status": {"type": "string", "enum": ["confirmed", "hypothesis"]},
                "score": {"type": "number"},
                "tags": {
                    "type": "array",
                    "items": {"type": "string"}
                }
            },
            "required": ["title", "status"]
        }

    def test_valid_instance(self):
        valid = {"title": "Test valid", "status": "confirmed", "score": 42.5, "tags": ["a", "b"]}
        validators.validate(valid, self.schema)

    def test_missing_required(self):
        invalid = {"status": "confirmed"}
        with self.assertRaises(validators.ValidationError):
            validators.validate(invalid, self.schema)

    def test_invalid_enum(self):
        invalid = {"title": "Test", "status": "unknown"}
        with self.assertRaises(validators.ValidationError):
            validators.validate(invalid, self.schema)

    def test_invalid_type(self):
        invalid = {"title": 123, "status": "confirmed"}
        with self.assertRaises(validators.ValidationError):
            validators.validate(invalid, self.schema)


@unittest.skipIf("INDISPONIBLE" in llm.status(), "Ollama local non démarré")
class TestOllamaLive(unittest.TestCase):
    def test_status(self):
        st = llm.status()
        self.assertIn("Ollama local", st)
        self.assertIn("qwen2.5:7b", st)

    def test_call_json_strict(self):
        schema = {
            "type": "object",
            "properties": {
                "framework": {"type": "string"},
                "language": {"type": "string", "enum": ["Python", "Rust", "Go"]}
            },
            "required": ["framework", "language"]
        }
        res = llm.call_json(
            prompt="Quel est le langage de Django ? Réponds avec Django et le langage.",
            schema=schema,
            model="qwen2.5:7b"
        )
        self.assertIsInstance(res, dict)
        self.assertEqual(res.get("language"), "Python")
        self.assertIn("Django", res.get("framework", ""))


if __name__ == "__main__":
    unittest.main()
