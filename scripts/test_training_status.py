"""Run: python3 -m unittest discover -s scripts -p test_training_status.py"""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import training_status


class TrainingStatusTests(unittest.TestCase):
    def test_atomic_report_and_invalid_values(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "training.json"
            with patch.object(training_status, "STATUS_PATH", path):
                training_status.report("baseline", epoch=4, epochs=200, loss=0.5,
                                       checkpoint="/content/last.pt")
                first = json.loads(path.read_text())
                self.assertEqual(first["epoch"], 4)
                self.assertEqual(first["checkpoint"], "/content/last.pt")
                for kwargs in ({"epoch": 201, "epochs": 200}, {"loss": float("nan")},
                               {"checkpoint": "/tmp/secret"}):
                    with self.assertRaises(ValueError):
                        training_status.report("baseline", **kwargs)
                self.assertEqual(json.loads(path.read_text()), first)
                training_status.report("baseline", state="completed", epoch=200, epochs=200)
                self.assertEqual(json.loads(path.read_text())["state"], "completed")
                self.assertEqual(list(Path(tmp).iterdir()), [path])


if __name__ == "__main__":
    unittest.main()
