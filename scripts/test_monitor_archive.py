import io
import json
import tempfile
import unittest
from pathlib import Path
import monitor_archive as archive

class ArchiveTests(unittest.TestCase):
    def test_import_dedup_and_group_isolation(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            report = root / "monitor.json"
            report.write_text(json.dumps({
                "schema_version": 1, "sampled_at_unix": 100, "mock": False,
                "training_history": [{"job": "=formula", "epoch": 2, "epochs": 10,
                                      "reported_at": 99, "loss": -3.0,
                                      "checkpoint": "/content/private"}],
                "account_cu_balance_history": [{"at": 98, "balance_cu": 200}],
                "resource_history_reading_order": [[25, 75], [None, 999]],
            }))
            db = archive.open_archive(root / "archive.sqlite")
            try:
                self.assertTrue(archive.import_report(db, "account-a", report))
                self.assertFalse(archive.import_report(db, "account-a", report))
                self.assertTrue(archive.import_report(db, "account-b", report))
                out = io.StringIO()
                archive.export_csv(db, "account-a", "epochs", False, out)
                self.assertIn("'=formula,2,10,99,-3.0", out.getvalue())
                self.assertNotIn("private", out.getvalue())
                self.assertEqual(len(out.getvalue().splitlines()), 2)
                out = io.StringIO()
                archive.export_csv(db, "account-a", "epochs", True, out)
                self.assertEqual(len(out.getvalue().splitlines()), 1)
                out = io.StringIO()
                archive.export_csv(db, "account-a", "resources", False, out)
                self.assertEqual(len(out.getvalue().splitlines()), 3)
                self.assertNotIn("999", out.getvalue())
                out = io.StringIO()
                archive.export_csv(db, "account-a", "balances", False, out)
                self.assertIn("98,200.0", out.getvalue())
            finally:
                db.close()

    def test_sync_auto_keeps_groups_and_skips_symlinks(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            automatic = root / "auto"
            a = automatic / "1234567890abcdef"
            b = automatic / "abcdef1234567890"
            a.mkdir(parents=True)
            b.mkdir()
            payload = json.dumps({"schema_version": 1, "sampled_at_unix": 100,
                                  "mock": False, "training_history": []})
            for directory in (a, b):
                (directory / "monitor-1234567890abcdef.json").write_text(payload)
            (a / "monitor-0000000000000000.json").write_text("bad JSON")
            outside = root / "outside.json"
            outside.write_text(payload)
            linked = False
            try:
                (a / "monitor-1111111111111111.json").symlink_to(outside)
                linked = True
            except OSError:
                pass
            db = archive.open_archive(root / "archive.sqlite")
            try:
                self.assertEqual(archive.sync_auto(db, automatic),
                                 {"imported": 2, "duplicate": 0, "failed": 1})
                self.assertEqual(archive.sync_auto(db, automatic),
                                 {"imported": 0, "duplicate": 2, "failed": 1})
                self.assertEqual(db.execute("SELECT COUNT(*) FROM reports").fetchone()[0], 2)
                self.assertEqual(len(list(a.iterdir())), 2 + int(linked))
            finally:
                db.close()

    def test_invalid_schema_is_not_imported(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            report = root / "bad.json"
            report.write_text('{"schema_version": 99}')
            db = archive.open_archive(root / "archive.sqlite")
            try:
                with self.assertRaises(ValueError):
                    archive.import_report(db, "account-a", report)
                self.assertEqual(db.execute("SELECT COUNT(*) FROM reports").fetchone()[0], 0)
            finally:
                db.close()
