"""Offline checks: python3 -B -m unittest discover -s scripts -p test_translate_ui.py"""
import json
import unittest
from unittest.mock import patch

if __package__:
    from . import translate_ui as ui
else:
    import translate_ui as ui


class TranslationTests(unittest.TestCase):
    def test_reviewed_labels_reach_each_prompt(self):
        codes = {"pt", "es", "fr", "de", "ar"}
        self.assertTrue({"Chat", "Projects", "Code", "Agents", "Task", "Routine",
                         "Connections", "Notes", "Settings"} <= ui.GLOSSARY.keys())
        catalog = json.loads((ui.ROOT / "catalog.json").read_text(encoding="utf-8"))
        for code in sorted(codes):
            with self.subTest(code=code), patch.object(ui, "ask", return_value="{}") as ask:
                locale = json.loads((ui.ROOT / f"{code}.json").read_text(encoding="utf-8"))
                ui.translate_batch(code, ["Open {0}"])
                ask.assert_called_once()
                prompt = ask.call_args.args[0]
                for label, names in ui.GLOSSARY.items():
                    self.assertIn(label, catalog)
                    self.assertEqual(names.keys(), codes)
                    self.assertEqual(names[code], locale[label])
                    self.assertIn(f'"{label}": "{locale[label]}"', prompt)
                self.assertEqual('informal European Portuguese (pt-PT)' in prompt, code == "pt")
                self.assertEqual('address the reader as "tu"' in prompt, code == "pt")
                self.assertIn("Keep {0}-style placeholders", prompt)
                self.assertIn("Cortex, Markdown, MCP, OpenAPI, GitHub, Python", prompt)

    def test_only_intact_translations_are_accepted(self):
        valid = {"Cortex {0} on GitHub {1}": "No GitHub {1}, Cortex {0}"}
        reply = {
            **valid,
            "Open Cortex": "Abre Córtex",
            "Use MCP": "Usa",
            "File {0}": "Ficheiro {1}",
            "Copy {0} to {0}": "Copia {0}",
            "Open {1}": "Abre {1} {1}",
        }
        with patch.object(ui, "ask", return_value=json.dumps(reply)):
            self.assertEqual(ui.translate_batch("pt", list(reply)), valid)


if __name__ == "__main__":
    unittest.main()
