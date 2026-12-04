"""Archive explicitly exported monitor JSON locally; no Colab or network access."""
import argparse
import csv
import hashlib
import json
import math
import re
import sqlite3
import sys
from pathlib import Path

MAX_BYTES = 2 * 1024 * 1024

def read_report(path):
    with Path(path).open("rb") as stream:
        raw = stream.read(MAX_BYTES + 1)
    if len(raw) > MAX_BYTES:
        raise ValueError("report exceeds 2 MiB")
    report = json.loads(raw)
    if not isinstance(report, dict) or report.get("schema_version") != 1:
        raise ValueError("unsupported report schema")
    stamp = report.get("sampled_at_unix")
    if type(stamp) is not int or not 0 <= stamp <= 253402300799:
        raise ValueError("invalid sample timestamp")
    if type(report.get("mock")) is not bool:
        raise ValueError("missing mock flag")
    rows = report.get("training_history")
    if not isinstance(rows, list) or len(rows) > 960:
        raise ValueError("invalid training history")
    return hashlib.sha256(raw).hexdigest(), report

def open_archive(path):
    path = Path(path).expanduser()
    path.parent.mkdir(parents=True, exist_ok=True)
    # Restrict newly created archive files on Unix.
    path.touch(mode=0o600, exist_ok=True)
    db = sqlite3.connect(path)
    db.execute("PRAGMA foreign_keys = ON")
    db.executescript("""
        CREATE TABLE IF NOT EXISTS reports (
            id INTEGER PRIMARY KEY,
            group_name TEXT NOT NULL,
            digest TEXT NOT NULL,
            sampled_at INTEGER NOT NULL,
            mock INTEGER NOT NULL CHECK(mock IN (0, 1)),
            UNIQUE(group_name, digest)
        );
        CREATE TABLE IF NOT EXISTS epochs (
            report_id INTEGER NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
            job TEXT NOT NULL, epoch INTEGER NOT NULL, total INTEGER,
            reported_at INTEGER NOT NULL, loss REAL, val_loss REAL, learning_rate REAL
        );
        CREATE TABLE IF NOT EXISTS balances (
            report_id INTEGER NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
            sampled_at INTEGER NOT NULL, balance_cu REAL NOT NULL
        );
        CREATE TABLE IF NOT EXISTS resources (
            report_id INTEGER NOT NULL REFERENCES reports(id) ON DELETE CASCADE,
            sample_order INTEGER NOT NULL, cpu REAL, gpu REAL
        );
        CREATE INDEX IF NOT EXISTS reports_group ON reports(group_name, mock, sampled_at);
    """)
    return db

def integer(value, maximum=2**32-1):
    return value if type(value) is int and 0 <= value <= maximum else None

def number(value):
    if type(value) not in (int, float):
        return None
    try:
        value = float(value)
    except OverflowError:
        return None
    return value if math.isfinite(value) else None

def percent(value):
    value = number(value)
    return value if value is not None and 0 <= value <= 100 else None

def import_report(db, group, path):
    if not group.strip() or len(group) > 128 or not group.isprintable():
        raise ValueError("invalid group name")
    digest, report = read_report(path)
    with db:
        cursor = db.execute(
            "INSERT OR IGNORE INTO reports(group_name,digest,sampled_at,mock) VALUES(?,?,?,?)",
            (group, digest, report["sampled_at_unix"], int(report["mock"])))
        if not cursor.rowcount:
            return False
        rid = cursor.lastrowid
        for row in report["training_history"]:
            if not isinstance(row, dict):
                continue
            job = row.get("job")
            epoch = integer(row.get("epoch"))
            total = integer(row.get("epochs"))
            stamp = integer(row.get("reported_at"), 253402300799)
            if (not isinstance(job, str) or not job or len(job) > 128
                    or not job.isprintable() or epoch is None or stamp is None
                    or total == 0 or (total is not None and epoch > total)):
                continue
            rate = number(row.get("learning_rate"))
            db.execute("INSERT INTO epochs VALUES(?,?,?,?,?,?,?,?)",
                       (rid, job, epoch, total, stamp, number(row.get("loss")),
                        number(row.get("val_loss")), rate if rate is not None and rate >= 0 else None))
        balances = report.get("account_cu_balance_history", [])
        if isinstance(balances, list):
            for row in balances[:512]:
                if not isinstance(row, dict):
                    continue
                stamp = integer(row.get("at"), 253402300799)
                balance = number(row.get("balance_cu"))
                if stamp is not None and balance is not None and balance >= 0:
                    db.execute("INSERT INTO balances VALUES(?,?,?)", (rid, stamp, balance))
        resources = report.get("resource_history_reading_order", [])
        if isinstance(resources, list):
            for index, row in enumerate(resources[:60]):
                if isinstance(row, list) and len(row) == 2:
                    db.execute("INSERT INTO resources VALUES(?,?,?,?)",
                               (rid, index, percent(row[0]), percent(row[1])))
    return True

def sync_auto(db, root):
    """Import app-generated groups only; leave original snapshots untouched."""
    root = Path(root)
    counts = {"imported": 0, "duplicate": 0, "failed": 0}
    if not root.exists():
        return counts
    if root.is_symlink() or not root.is_dir():
        raise ValueError("invalid automatic snapshot directory")
    for directory in root.iterdir():
        if (directory.is_symlink() or not directory.is_dir()
                or not re.fullmatch(r"[0-9a-f]{16}", directory.name)):
            continue
        for path in directory.iterdir():
            if (path.is_symlink() or not path.is_file()
                    or not re.fullmatch(r"monitor-[0-9a-f]{16}\.json", path.name)):
                continue
            try:
                inserted = import_report(db, "auto-" + directory.name, path)
                counts["imported" if inserted else "duplicate"] += 1
            except (OSError, ValueError, RecursionError):
                counts["failed"] += 1
    return counts


def export_csv(db, group, kind, mock, stream):
    queries = {
        "epochs": ("job,epoch,total,reported_at,loss,val_loss,learning_rate",
                   "epochs", "job,reported_at,epoch"),
        "balances": ("b.sampled_at,b.balance_cu", "balances", "b.sampled_at,b.balance_cu"),
        "resources": ("r.sampled_at,b.sample_order,b.cpu,b.gpu",
                      "resources", "r.sampled_at,r.id,b.sample_order"),
    }
    fields, table, order = queries[kind]
    # DISTINCT removes overlapping epoch/balance samples from repeated exports.
    # Resource readings lack individual timestamps; preserve their report-relative order.
    select = "SELECT" if kind == "resources" else "SELECT DISTINCT"
    if kind == "resources":
        fields = "r.id AS report_id," + fields
    rows = db.execute(
        f"{select} {fields} FROM {table} b JOIN reports r ON b.report_id=r.id "
        f"WHERE r.group_name=? AND r.mock=? ORDER BY {order}", (group, int(mock)))
    writer = csv.writer(stream)
    writer.writerow([d[0] for d in rows.description])
    for row in rows:
        # Prevent spreadsheet formula evaluation of user-controlled job labels.
        writer.writerow(["'" + v if isinstance(v, str) and v[:1] in "=+-@" else v for v in row])

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--db", required=True, type=Path)
    commands = parser.add_subparsers(dest="command", required=True)
    add = commands.add_parser("import")
    add.add_argument("--group", required=True)
    add.add_argument("reports", nargs="+", type=Path)
    commands.add_parser("list")
    sync = commands.add_parser("sync-auto")
    sync.add_argument("--root", required=True, type=Path)
    export = commands.add_parser("csv")
    export.add_argument("--group", required=True)
    export.add_argument("--mock", action="store_true")
    export.add_argument("kind", choices=("epochs", "balances", "resources"))
    args = parser.parse_args()
    db = None
    try:
        db = open_archive(args.db)
        if args.command == "import":
            for path in args.reports:
                print("Imported" if import_report(db, args.group, path) else "Already imported", path.name)
        elif args.command == "sync-auto":
            print(json.dumps(sync_auto(db, args.root)))
        elif args.command == "list":
            for row in db.execute("SELECT group_name,mock,COUNT(*) FROM reports GROUP BY group_name,mock ORDER BY group_name,mock"):
                print(*row, sep="\t")
        else:
            export_csv(db, args.group, args.kind, args.mock, sys.stdout)
    except (OSError, ValueError, sqlite3.Error) as exc:
        print(f"Archive error: {exc}", file=sys.stderr)
        return 1
    finally:
        if db is not None:
            db.close()
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
