#!/usr/bin/env python3
"""Runs cargo-mutants in small, scoped batches.

Designed for slow machines: one batch at a time, capped parallelism, and a
per-batch output directory so a long campaign can be stopped and resumed
without losing results.

Usage:
    python scripts/mutants_batch.py --list
    python scripts/mutants_batch.py --batch mos0 --jobs 2
    python scripts/mutants_batch.py --batch klu --dry-run
    python scripts/mutants_batch.py --all --jobs 2

Each batch writes its cargo-mutants output (logs, outcomes) to
``mutants.out/<batch>``. Cargo-mutants 27.1.0 has no dirty-tree check, but
commit before a scored run anyway so ``outcomes.json`` is reproducible.
"""

from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

# Small batches, roughly the survivor clusters of docs/todo.md plus the
# modules worked on most often. A batch is one or more file/folder paths
# passed to `cargo mutants -f`.
BATCHES: dict[str, list[str]] = {
    "klu": ["src/solver/splice_klu"],
    "newton": ["src/sim/newton_armijo.rs"],
    "mos0": ["src/models/mosfet/mos0"],
    "frontend-spice": ["src/frontends/spice.rs"],
    "plot": ["src/backends/plot.rs"],
    "writers": ["src/backends/csv.rs", "src/backends/raw.rs"],
    "api": ["src/api.rs"],
    "mcp-session": ["src/mcp/session.rs"],
    # Slice 4 (AoS -> SoA) touched-module batches: the store, the sim core
    # and the frontend core carry the production change; their tiers re-run
    # under the gates in docs/notes/mutation-thresholds.txt
    # (sim >= 85, models + frontends >= 80, api >= 70).
    "store": ["src/models/store.rs"],
    "models-core": ["src/models/mod.rs"],
    "sim-core": [
        "src/sim/mod.rs",
        "src/sim/dc.rs",
        "src/sim/ac.rs",
        "src/sim/preparation.rs",
    ],
    "frontends-core": [
        "src/frontends/mod.rs",
        "src/frontends/serde.rs",
        "src/frontends/frontend_utils.rs",
        "src/frontends/kicad",
        "src/network/mod.rs",
    ],
}

OUTPUT_ROOT = "mutants.out"


def clean_output_dir(path: Path) -> None:
    """Remove output dir with retries for Windows file locking."""
    import random
    
    if not path.exists():
        return
    
    # Windows file locking can cause transient failures.
    # Retry with exponential backoff and force deletion.
    max_retries = 5
    for attempt in range(max_retries):
        try:
            shutil.rmtree(path)
            return
        except PermissionError as e:
            if attempt == max_retries - 1:
                print(f"Warning: Could not remove {path}: {e}", file=sys.stderr)
                return
            # Wait with jitter to let other processes release locks
            delay = 0.5 * (2 ** attempt) + random.uniform(0, 0.5)
            time.sleep(delay)


def expand_files(paths: list[str]) -> list[str]:
    """Expands directory paths into their .rs files.

    cargo-mutants' ``-f`` flag matches files only; a directory argument
    silently matches nothing (seen with ``klu``/``mos0`` batches that
    reported "No mutants found under the active filters"). Expanding
    directories here keeps the batch definitions readable and correct.
    """
    expanded: list[str] = []
    for p in paths:
        if Path(p).is_dir():
            for root, dirs, files in os.walk(p):
                dirs[:] = [d for d in dirs if d != "target"]
                expanded.extend(
                    str(Path(root) / f) for f in sorted(files) if f.endswith(".rs")
                )
        else:
            expanded.append(p)
    return expanded


def run_batch(name: str, files: list[str], jobs: int, extra: list[str], dry_run: bool) -> int:
    """Runs one scoped cargo-mutants batch; returns its exit code."""
    files = expand_files(files)
    command = [
        "cargo",
        "mutants",
        "--iterate",
        "-j",
        str(jobs),
        "--output",
        f"{OUTPUT_ROOT}/{name}",
    ]
    for path in files:
        command += ["-f", path]
    command += extra
    print(f"\n=== batch {name}: {' '.join(command)}", flush=True)
    if dry_run:
        return 0
    output_path = Path(OUTPUT_ROOT) / name
    clean_output_dir(output_path)  # Clean before running to avoid lock conflicts
    output_path.parent.mkdir(parents=True, exist_ok=True)
    started = time.time()
    code = subprocess.call(command)
    print(f"=== batch {name} finished in {time.time() - started:.0f}s (exit {code})", flush=True)
    # cargo-mutants exits 3 when it ran fine but found surviving mutants -
    # a normal campaign result, not a failure of the batch.
    return 0 if code == 3 else code


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Small cargo-mutants batches")
    parser.add_argument("--list", action="store_true", help="list the batches")
    parser.add_argument("--batch", action="append", default=[], help="batch name (repeatable)")
    parser.add_argument("--all", action="store_true", help="run every batch")
    parser.add_argument("--jobs", "-j", type=int, default=2, help="parallel test builds")
    parser.add_argument(
        "--extra-args",
        default="",
        help="extra cargo-mutants arguments, e.g. '--shard 1/2'",
    )
    parser.add_argument("--dry-run", action="store_true", help="print without running")
    args = parser.parse_args(argv)

    if args.list:
        for name, files in BATCHES.items():
            print(f"{name:<16} {', '.join(files)}")
        return 0

    names = list(BATCHES) if args.all else args.batch
    unknown = [name for name in names if name not in BATCHES]
    if unknown or not names:
        print(f"unknown or missing batch: {unknown or 'none'}", file=sys.stderr)
        print("use --list to see the batch names", file=sys.stderr)
        return 2

    extra = args.extra_args.split()
    failed = []
    for name in names:
        code = run_batch(name, BATCHES[name], args.jobs, extra, args.dry_run)
        if code != 0:
            failed.append(name)
    if failed:
        print(f"\nfailed batches: {failed}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
