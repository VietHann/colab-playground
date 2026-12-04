#!/usr/bin/env python3
"""Explicit, one-shot runtime tools; no server, polling, or background daemon."""
import json
import os
import stat
import subprocess
from pathlib import Path

ROOT = Path("/content")
MAX_ENTRIES = 200
MAX_PREVIEW = 65536


def within_root(value, root=ROOT):
    path = Path(value)
    if not path.is_absolute():
        path = root / path
    root = root.resolve(strict=True)
    path = path.resolve(strict=True)
    if not path.is_relative_to(root):
        raise ValueError("path must resolve inside /content")
    return path


def list_dir(path):
    # Bounded enumeration; do not follow child links.
    with os.scandir(path) as entries:
        for index, entry in enumerate(entries):
            if index == MAX_ENTRIES:
                print("[more entries omitted]", flush=True)
                break
            try:
                info = entry.stat(follow_symlinks=False)
            except OSError:
                continue
            kind = "link" if stat.S_ISLNK(info.st_mode) else "dir" if stat.S_ISDIR(info.st_mode) else "file" if stat.S_ISREG(info.st_mode) else "other"
            print(json.dumps({"type": kind, "name": entry.name, "size_bytes": info.st_size if kind == "file" else None, "modified_at": int(info.st_mtime)}, ensure_ascii=True), flush=True)


def preview(path):
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as fh:
        if not stat.S_ISREG(os.fstat(fh.fileno()).st_mode):
            raise ValueError("only regular text files can be previewed")
        raw = fh.read(MAX_PREVIEW + 1)
    if b"\x00" in raw:
        raise ValueError("binary preview is not supported")
    text = raw[:MAX_PREVIEW].decode("utf-8", errors="replace")
    # Keep terminal control characters out of the log viewer.
    print("".join(c if c in "\n\t" or c.isprintable() else "\ufffd" for c in text), flush=True)
    if len(raw) > MAX_PREVIEW:
        print("[preview truncated]", flush=True)


def report(state, message):
    path = Path(os.environ["PLUGIN_STATUS_FILE"])
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps({"state": state, "stage": "execute", "message": message}), encoding="utf-8")
    os.replace(tmp, path)


def main():
    report("running", "Executing runtime tool")
    try:
        action = os.environ.get("PLUGIN_INPUT_ACTION", "list")
        if action == "command":
            command = os.environ.get("PLUGIN_INPUT_COMMAND", "")
            if not command.strip():
                raise ValueError("enter a Bash command")
            subprocess.run(["bash", "-c", command], cwd=ROOT, stdin=subprocess.DEVNULL,
                           timeout=120, check=True)
        elif action in ("list", "preview"):
            path = within_root(os.environ.get("PLUGIN_INPUT_PATH", "/content"))
            (list_dir if action == "list" else preview)(path)
        else:
            raise ValueError("unknown action")
    except (OSError, ValueError, subprocess.SubprocessError) as exc:
        # Do not repeat the command in a failure or status message.
        print("Runtime tool failed: " + type(exc).__name__, flush=True)
        report("failed", "Runtime tool failed; see log")
        return 1
    report("ready", "Done")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
