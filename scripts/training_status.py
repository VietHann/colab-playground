"""Opt-in training status reporter. Import into a trusted training script on Colab.

No background process, credentials, network request or checkpoint loading.
Use report for the legacy single-job view, or report_job for separate jobs.
Call after an epoch and after saving a checkpoint.
"""
import hashlib
import json
import math
import os
import tempfile
import time
from pathlib import Path

STATUS_PATH = Path("/content/.colab-playground/training.json")
JOBS_DIR = STATUS_PATH.parent / "jobs"


def report(job, state="running", *, epoch=None, epochs=None, loss=None,
           val_loss=None, learning_rate=None, checkpoint=None):
    return _report(STATUS_PATH, job, state, epoch=epoch, epochs=epochs, loss=loss,
                   val_loss=val_loss, learning_rate=learning_rate, checkpoint=checkpoint)


def report_job(job, state="running", **fields):
    """One atomic report per stable job name. Use distinct names for concurrent jobs."""
    if not isinstance(job, str):
        raise ValueError("invalid job")
    name = hashlib.sha256(job.encode("utf-8")).hexdigest() + ".json"
    return _report(JOBS_DIR / name, job, state, **fields)


def _report(status_path, job, state="running", *, epoch=None, epochs=None, loss=None,
            val_loss=None, learning_rate=None, checkpoint=None):
    if not isinstance(job, str) or not job or len(job.encode()) > 128 or any(ord(c) < 32 for c in job):
        raise ValueError("invalid job")
    if state not in {"running", "completed", "failed", "paused"}:
        raise ValueError("invalid state")
    for value in (epoch, epochs):
        if value is not None and (type(value) is not int or not 0 <= value <= 2**32 - 1):
            raise ValueError("invalid epoch")
    if epochs == 0 or (epoch is not None and epochs is not None and epoch > epochs):
        raise ValueError("invalid epoch range")
    for value in (loss, val_loss, learning_rate):
        if value is not None and (not isinstance(value, (int, float)) or not math.isfinite(value)):
            raise ValueError("invalid numeric value")
    if learning_rate is not None and learning_rate < 0:
        raise ValueError("invalid learning rate")
    if checkpoint is not None:
        checkpoint = str(Path(checkpoint).absolute())
        if not checkpoint.startswith("/content/") or ".." in Path(checkpoint).parts or len(checkpoint.encode()) > 512:
            raise ValueError("checkpoint must be under /content")
    data = dict(job=job, state=state, epoch=epoch, epochs=epochs, loss=loss,
                val_loss=val_loss, learning_rate=learning_rate, checkpoint=checkpoint,
                reported_at=int(time.time()))
    status_path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=status_path.parent, prefix=".training-")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(data, f, allow_nan=False)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, status_path)
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)
