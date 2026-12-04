import tempfile
import unittest
from pathlib import Path

from resume_training import checkpoint_file, resume_argv


class ResumeTests(unittest.TestCase):
    def test_checkpoint_must_exist_and_be_nonempty(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "model.pt"
            with self.assertRaises(OSError):
                checkpoint_file(path)
            path.touch()
            with self.assertRaises(ValueError):
                checkpoint_file(path)
            path.write_bytes(b"test")
            result, size = checkpoint_file(path)
            self.assertEqual(result, path.resolve())
            self.assertEqual(size, 4)
            self.assertEqual(resume_argv(["python", "train.py", "--resume", "{checkpoint}"], result)[-1], str(result))

    def test_resume_needs_explicit_placeholder(self):
        for command in ([], ["python"], ["{checkpoint}", "{checkpoint}"]):
            with self.assertRaises(ValueError):
                resume_argv(command, Path("/tmp/checkpoint"))
