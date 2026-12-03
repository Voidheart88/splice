''' The CI for this project. DO NOT CHANGE! '''

from collections.abc import Iterable, Iterator
from concurrent.futures import ThreadPoolExecutor, as_completed
from dataclasses import dataclass
from pathlib import Path

import argparse
import re
import sys

DEFAULT_WORKERS = 4
MAX_WORKERS = 16
MAX_FILE_BYTES = 2 * 1024 * 1024
FILE_GLOB = "*.rs"

FOR_LOOP_PATTERN = re.compile(r"^\s*(?:async\s+)?for\b")


@dataclass(frozen=True)
class Match:
    path: Path
    line_no: int
    line: str


def iter_source_files(root: Path, max_bytes: int) -> Iterator[Path]:
    for path in root.rglob(FILE_GLOB):
        if not path.is_file():
            continue
        if path.stat().st_size > max_bytes:
            continue
        yield path


def find_for_loops_in_file(path: Path) -> list[Match]:
    content = path.read_text(encoding="utf-8", errors="replace")
    return [
        Match(path=path, line_no=idx, line=raw_line.strip())
        for idx, raw_line in enumerate(content.splitlines(), start=1)
        if FOR_LOOP_PATTERN.search(raw_line)
    ]


def scan_for_loops(files: Iterable[Path], workers: int) -> list[Match]:
    file_list = list(files)
    if not file_list:
        return []

    matches: list[Match] = []
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = [pool.submit(find_for_loops_in_file, path) for path in file_list]
        for future in as_completed(futures):
            matches.extend(future.result())

    return sorted(matches, key=lambda m: (str(m.path), m.line_no))


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Find Rust for loops")
    parser.add_argument("target", nargs="?", type=Path, default=Path("src"))
    parser.add_argument("--workers", type=int, default=DEFAULT_WORKERS)
    parser.add_argument("--max-file-bytes", type=int, default=MAX_FILE_BYTES)
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    target = args.target.resolve()
    if not target.exists():
        print(f"Target does not exist: {target}", file=sys.stderr)
        return 1

    workers = max(1, min(args.workers, MAX_WORKERS))
    max_bytes = max(1024, args.max_file_bytes)

    hits = scan_for_loops(iter_source_files(target, max_bytes), workers)
    if not hits:
        print("No for loops found.")
        return 0

    for hit in hits:
        print(f"{hit.path}:{hit.line_no} {hit.line}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())