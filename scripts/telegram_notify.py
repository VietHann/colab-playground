#!/usr/bin/env python3
"""Local, opt-in Telegram notification for a Colab Playground ctl operation.

No credentials are written to disk, passed to Colab, or included in alerts.
"""
import argparse
import getpass
import json
import os
import re
import subprocess
import time
import urllib.error
import urllib.parse
import urllib.request


class NotificationError(Exception):
    pass


def operation(executable, operation_id):
    try:
        proc = subprocess.run([executable, "ctl", "operation", operation_id, "--real"],
                              capture_output=True, text=True, timeout=20, check=False)
        result = json.loads(proc.stdout)
        if proc.returncode != 0 or result.get("ok") is not True:
            raise NotificationError("Colab Playground refused the operation request")
        op = result["data"]["operation"]
        if op["id"] != operation_id or op["state"] not in {"running", "succeeded", "failed", "cancelled"}:
            raise NotificationError("unexpected operation response")
        return op["state"]
    except (OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired):
        raise NotificationError("cannot read operation status") from None


def wait_for_operation(executable, operation_id, interval, timeout):
    deadline = time.monotonic() + timeout
    while True:
        state = operation(executable, operation_id)
        if state != "running":
            return state
        remaining = deadline - time.monotonic()
        if remaining <= 0:
            raise NotificationError("notification wait expired; job was not stopped")
        time.sleep(min(interval, remaining))


def send_message(token, chat_id, message):
    if not re.fullmatch(r"[0-9]+:[A-Za-z0-9_-]+", token):
        raise NotificationError("invalid bot token")
    if not re.fullmatch(r"-?[0-9]+", chat_id):
        raise NotificationError("chat ID must be numeric")
    data = urllib.parse.urlencode({"chat_id": chat_id, "text": message}).encode()
    req = urllib.request.Request("https://api.telegram.org/bot" + token + "/sendMessage",
                                 data=data, method="POST")
    # No redirects: do not send credentials or chat details to another host.
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None
    try:
        with urllib.request.build_opener(NoRedirect()).open(req, timeout=15) as response:
            result = json.loads(response.read(65536))
        if result.get("ok") is not True:
            raise NotificationError("Telegram rejected the notification")
    except (OSError, ValueError, TypeError):
        # urllib exceptions can contain the URL/token; never expose them.
        raise NotificationError("Telegram request failed") from None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", default="colab-playground")
    parser.add_argument("--interval", type=int, default=30)
    parser.add_argument("--timeout", type=int, default=86400)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--operation")
    group.add_argument("--test", action="store_true")
    args = parser.parse_args()
    if not 15 <= args.interval <= 3600 or not 1 <= args.timeout <= 604800:
        parser.error("interval must be 15–3600 seconds; timeout 1–604800 seconds")
    if args.operation and not re.fullmatch(r"[A-Za-z0-9_-]{1,128}", args.operation):
        parser.error("invalid operation ID")
    try:
        token = os.environ.get("CPG_TELEGRAM_BOT_TOKEN") or getpass.getpass("Bot token: ")
        chat = os.environ.get("CPG_TELEGRAM_CHAT_ID") or input("Chat ID: ").strip()
        if args.test:
            message = "Colab Playground: kiểm tra thông báo thành công."
        else:
            state = wait_for_operation(args.app, args.operation, args.interval, args.timeout)
            labels = {"succeeded": "Hoàn thành", "failed": "Thất bại", "cancelled": "Đã hủy"}
            message = "Colab Playground: tác vụ " + args.operation + " — " + labels[state]
        send_message(token, chat, message)
        print("Đã gửi thông báo.")
        return 0
    except (NotificationError, EOFError) as exc:
        print(str(exc))
        return 1
    except KeyboardInterrupt:
        print("Đã dừng theo dõi thông báo; không thay đổi tác vụ Colab.")
        return 130


if __name__ == "__main__":
    raise SystemExit(main())
