#!/usr/bin/env python3
"""Explicit checkpoint resume helper: validates the selected file, then runs YOUR argv.

Use --check-only first. No framework-specific assumptions or pickle loading.
"""
import argparse
import stat
import subprocess
from pathlib import Path


def checkpoint_file(value):
    path = Path(value).expanduser().resolve(strict=True)
    info = path.stat()
    if not stat.S_ISREG(info.st_mode) or info.st_size <= 0:
        raise ValueError("checkpoint must be a non-empty regular file")
    return path, info.st_size


def resume_argv(command, checkpoint):
    if not command or command.count("{checkpoint}") != 1:
        raise ValueError("provide a command with exactly one standalone {checkpoint} argument")
    return [str(checkpoint) if arg == "{checkpoint}" else arg for arg in command]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkpoint", required=True)
    parser.add_argument("--check-only", action="store_true")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    try:
        path, size = checkpoint_file(args.checkpoint)
        print(f"Checkpoint: {path} ({size} bytes)", flush=True)
        if args.check_only:
            return 0
        command = args.command[1:] if args.command[:1] == ["--"] else args.command
        argv = resume_argv(command, path)
        # No shell, no automatic process start until this explicit invocation.
        return subprocess.run(argv, check=False).returncode
    except (OSError, ValueError) as exc:
        print(f"Resume refused: {exc}")
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
