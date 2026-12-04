import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "plugins" / "runtime-tools" / "worker.py"
spec = importlib.util.spec_from_file_location("runtime_tools_worker", SCRIPT)
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)


class RuntimeToolsTests(unittest.TestCase):
    def test_list_reports_metadata(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "sample.txt").write_text("abc", encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                worker.list_dir(root)
            item = json.loads(out.getvalue())
            self.assertEqual(item["name"], "sample.txt")
            self.assertEqual(item["size_bytes"], 3)
            self.assertEqual(item["type"], "file")

    def test_path_must_remain_under_root(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "content"
            root.mkdir()
            outside = Path(tmp) / "secret"
            outside.write_text("private", encoding="utf-8")
            with self.assertRaises(ValueError):
                worker.within_root(str(outside), root)
            (root / "link").symlink_to(outside)
            with self.assertRaises(ValueError):
                worker.within_root("link", root)

    def test_preview_rejects_binary(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "binary"
            path.write_bytes(b"\x00\x01")
            with self.assertRaises(ValueError):
                worker.preview(path)
