"""Explain one Isle of Tango event using its archived causal parents."""
import argparse
import json
from pathlib import Path
import sqlite3
import sys


def trace(connection, root_id, max_depth, max_events):
    """Yield depth, event ID, optional row, and optional annotation."""
    pending = [(0, root_id)]
    printed = set()
    while pending and len(printed) < max_events:
        depth, event_id = pending.pop()
        if event_id in printed:
            yield depth, event_id, None, "already shown"
            continue
        printed.add(event_id)
        row = connection.execute(
            "SELECT minute, actor, room, system, kind, json FROM history WHERE id = ?",
            (event_id,),
        ).fetchone()
        if row is None:
            yield depth, event_id, None, "not in this archive"
            continue
        event = json.loads(row[5])
        parents = event.get("parents", [])
        if not isinstance(parents, list) or any(
            type(parent) is not int or not 0 < parent < 2**63 for parent in parents
        ):
            raise ValueError(f"invalid parent IDs on event #{event_id}")
        yield depth, event_id, (*row[:5], event.get("detail", "")), (
            f"{len(parents)} parent(s) omitted at depth limit"
            if parents and depth == max_depth
            else None
        )
        if depth < max_depth:
            pending.extend((depth + 1, parent) for parent in reversed(parents))
    if pending:
        yield 0, None, None, f"event limit reached ({max_events}); trace incomplete"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("event", type=int, help="history.id to start from")
    parser.add_argument("--depth", type=int, default=8)
    parser.add_argument("--limit", type=int, default=100)
    args = parser.parse_args()
    if not (0 < args.event < 2**63 and 0 <= args.depth <= 100 and 1 <= args.limit <= 10000):
        parser.error("event must be a positive SQLite ID; depth 0–100; limit 1–10000")
    try:
        if not args.archive.is_file():
            raise ValueError(f"archive does not exist: {args.archive}")
        with sqlite3.connect(args.archive.resolve().as_uri() + "?mode=ro", uri=True) as db:
            for depth, event_id, row, note in trace(db, args.event, args.depth, args.limit):
                prefix = "  " * depth
                if row is None:
                    print(f"{prefix}#{event_id}: {note}" if event_id is not None else note)
                    if depth == 0 and event_id == args.event:
                        return 1
                    continue
                minute, actor, room, system, kind, detail = row
                suffix = f" [{note}]" if note else ""
                print(f"{prefix}#{event_id} m{minute} actor={actor} room={room} "
                      f"{system}/{kind}: {detail}{suffix}")
    except (sqlite3.Error, OSError, ValueError, TypeError, AttributeError) as exc:
        print(f"trace failed: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
