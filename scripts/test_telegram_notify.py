import json
import unittest
from unittest.mock import patch
from types import SimpleNamespace

import telegram_notify as notify


class TelegramTests(unittest.TestCase):
    def test_status_does_not_include_output(self):
        payload = {"ok": True, "data": {"operation": {
            "id": "job-1", "state": "succeeded", "output": "private log"}}}
        with patch.object(notify.subprocess, "run", return_value=SimpleNamespace(
                returncode=0, stdout=json.dumps(payload))):
            self.assertEqual(notify.operation("app", "job-1"), "succeeded")

    def test_refusal_is_not_success(self):
        with patch.object(notify.subprocess, "run", return_value=SimpleNamespace(
                returncode=1, stdout='{"ok": false}')):
            with self.assertRaises(notify.NotificationError):
                notify.operation("app", "job-1")

    def test_wait_finishes(self):
        with patch.object(notify, "operation", side_effect=["running", "failed"]), patch.object(notify.time, "sleep"):
            self.assertEqual(notify.wait_for_operation("app", "job-1", 15, 60), "failed")

    def test_reject_invalid_credentials(self):
        with self.assertRaises(notify.NotificationError):
            notify.send_message("not-a-token", "1234", "test")


if __name__ == "__main__":
    unittest.main()
