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
MIN_FILE_BYTES = 1024
MAX_LINE_LENGTH = 120
FILE_GLOB = "*.rs"

FOR_LOOP_PATTERN = re.compile(r"^\s*(?:async\s+)?for\b")
DEEP_INDENT_PATTERN = re.compile(r"^(?:\t{5}|(?: {4}){5})")
# Names like `_node0` or `_optional` mark values that are deliberately
# discarded/unused - a common hiding place for dropped functionality.
UNDERSCORE_BINDING_PATTERN = re.compile(r"\b_[a-zA-Z][a-zA-Z0-9_]*\b")
STRING_LITERAL_PATTERN = re.compile(r'"(?:\\.|[^"\\])*"')
# TODO/FIXME markers are debt hiding places - open work belongs in docs/todo.md.
MARKER_PATTERN = re.compile(r"\b(?:TODO|FIXME|XXX|HACK)\b")
# Suppression attributes hide upstream work. `unsafe_code` is the accepted
# exception (the counting allocator in the tests needs `unsafe impl GlobalAlloc`).
SUPPRESSION_PATTERN = re.compile(r"#!?\[\s*(?:allow|expect)\(([^)]*)\)\]")
# Inline test modules belong in tests.rs or under a tests/ folder, not in
# production code files (`mod tests;` declaring an external file is fine).
INLINE_TESTS_PATTERN = re.compile(r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+tests\s*\{")


def unaccepted_suppressions(code: str) -> Iterator[str]:
    """Yield suppressions that are not the accepted `unsafe_code` one."""
    for match in SUPPRESSION_PATTERN.finditer(code):
        lints = [lint.strip() for lint in match.group(1).split(",")]
        if any(lint and lint != "unsafe_code" for lint in lints):
            yield match.group(0)


def inline_tests_allowed(path: Path) -> bool:
    """Inline `mod tests` is allowed in tests.rs and under a tests/ folder."""
    return path.name == "tests.rs" or "tests" in path.parts


@dataclass(frozen=True)
class Finding:
    path: Path
    line_no: int
    kind: str
    line: str


def iter_source_files(root: Path, max_bytes: int) -> Iterator[Path]:
    for path in root.rglob(FILE_GLOB):
        if not path.is_file():
            continue
        if path.stat().st_size > max_bytes:
            continue
        yield path


def strip_strings_and_comments(raw_line: str) -> str:
    """Remove string literals and comments so identifier patterns only match code."""
    code = STRING_LITERAL_PATTERN.sub('""', raw_line)
    return code.split("//", 1)[0]


def iter_line_findings(path: Path, raw_line: str, line_no: int) -> Iterator[Finding]:
    stripped = raw_line.strip()
    if FOR_LOOP_PATTERN.search(raw_line):
        yield Finding(path=path, line_no=line_no, kind="for-loop", line=stripped)
    if DEEP_INDENT_PATTERN.search(raw_line):
        yield Finding(path=path, line_no=line_no, kind="deep-indent", line=stripped)
    if MARKER_PATTERN.search(raw_line):
        yield Finding(path=path, line_no=line_no, kind="marker", line=stripped)
    code = strip_strings_and_comments(raw_line)
    if UNDERSCORE_BINDING_PATTERN.search(code):
        yield Finding(
            path=path, line_no=line_no, kind="underscore-binding", line=stripped
        )
    if INLINE_TESTS_PATTERN.search(code) and not inline_tests_allowed(path):
        yield Finding(path=path, line_no=line_no, kind="inline-tests", line=stripped)
    if next(unaccepted_suppressions(code), None) is not None:
        yield Finding(path=path, line_no=line_no, kind="suppression", line=stripped)


def scan_file(path: Path) -> list[Finding]:
    content = path.read_text(encoding="utf-8", errors="replace")
    lines = content.splitlines()
    findings = (
        finding
        for idx, raw_line in enumerate(lines, start=1)
        for finding in iter_line_findings(path, raw_line, idx)
    )
    return list(findings)


def scan_files(files: Iterable[Path], workers: int) -> list[Finding]:
    file_list = list(files)
    if not file_list:
        return []

    batches: list[list[Finding]] = []
    # Bound in-flight work to configured worker count to keep memory predictable.
    with ThreadPoolExecutor(max_workers=workers) as pool:
        futures = [pool.submit(scan_file, path) for path in file_list]
        for future in as_completed(futures):
            batches.append(future.result())

    merged = [item for batch in batches for item in batch]
    return sorted(merged, key=lambda f: (str(f.path), f.line_no, f.kind))


def summarize_findings(findings: Iterable[Finding]) -> dict[str, int]:
    counts = {
        "for-loop": 0,
        "deep-indent": 0,
        "underscore-binding": 0,
        "marker": 0,
        "inline-tests": 0,
        "suppression": 0,
    }
    for finding in findings:
        counts[finding.kind] = counts.get(finding.kind, 0) + 1
    return counts


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Check Rust source quality metrics")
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
    max_bytes = max(MIN_FILE_BYTES, args.max_file_bytes)

    files = list(iter_source_files(target, max_bytes))
    print(f"Scanning {len(files)} Rust files with {workers} workers...")

    findings = scan_files(files, workers)
    summary = summarize_findings(findings)
    print(
        f"Summary: for-loops={summary['for-loop']}, "
        f"deep-indent={summary['deep-indent']}, "
        f"underscore-bindings={summary['underscore-binding']}, "
        f"markers={summary['marker']}, "
        f"inline-tests={summary['inline-tests']}, "
        f"suppressions={summary['suppression']}, "
        f"total={len(findings)}"
    )

    if not findings:
        print("No quality findings.")
        return 0

    for finding in findings:
        print(
            f"{finding.path}:{finding.line_no} [{finding.kind}] {finding.line}",
            file=sys.stderr,
        )
    return 1


if __name__ == "__main__":
    sys.exit(main())
