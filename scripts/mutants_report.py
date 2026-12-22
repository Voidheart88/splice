#!/usr/bin/env python3
"""Report on cargo-mutants results and check mutation-coverage docstrings.

This script is part of the mutation-testing workflow described in
``docs/notes/mutants-triage.md``.

Commands
--------
report
    Summarize caught/missed/unviable mutants, grouped by file, function,
    genre, or implementation phase.

check-docs
    Verify that every missed mutant function is either referenced by a test
    docstring under ``**Mutation coverage**`` or listed in the ratchet
    allowlist (``docs/notes/mutation-allowlist.txt``).

gen-allowlist
    Regenerate the ratchet allowlist from the current missed mutants. Run this
    at baseline, then remove entries as tests are added.

Data sources
------------
By default the script reads ``mutants.out/outcomes.json``. Pass
``--list-json FILE`` to read output from ``cargo mutants --list --json``, or
``--run-list`` to generate that list on demand.

Examples
--------
>>> python3 scripts/mutants_report.py report --top 30 --by-phase
>>> python3 scripts/mutants_report.py check-docs
>>> python3 scripts/mutants_report.py gen-allowlist
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUTCOMES = REPO_ROOT / "mutants.out" / "outcomes.json"
DEFAULT_ALLOWLIST = REPO_ROOT / "docs" / "notes" / "mutation-allowlist.txt"
DEFAULT_THRESHOLDS = REPO_ROOT / "docs" / "notes" / "mutation-thresholds.txt"
DEFAULT_SOURCE_ROOT = REPO_ROOT / "src"

# Keep these groups in sync with the phase plan in docs/notes/mutants-triage.md.
PHASES: list[tuple[str, tuple[str, ...]]] = [
    (
        "P1 structural/accessor",
        (
            "src/models/controlled_sources/",
            "src/models/mod.rs",
            "src/models/triples.rs",
            "src/models/pairs.rs",
        ),
    ),
    (
        "P2 formulas/waveforms",
        (
            "src/sim/integration/",
            "src/models/vsource_pulse/",
            "src/models/isource_pulse/",
            "src/models/vsource_sine/",
            "src/models/isource_sine/",
            "src/models/vsource_step/",
            "src/models/isource_step/",
            "src/models/vsource/",
            "src/models/isource/",
            "src/models/capacitor/",
            "src/models/inductor/",
            "src/models/gain/",
            "src/models/summer/",
            "src/models/integrator/",
        ),
    ),
    (
        "P3 semiconductors",
        (
            "src/models/bjt/",
            "src/models/diode/",
            "src/models/mosfet/",
            "src/models/coupled_inductors/",
            "src/models/resistor/",
        ),
    ),
    (
        "P4 simulation core",
        (
            "src/sim/mod.rs",
            "src/sim/ac.rs",
            "src/sim/autotune.rs",
            "src/sim/newton_armijo.rs",
            "src/sim/dc.rs",
            "src/sim/tran.rs",
            "src/sim/options.rs",
            "src/sim/preparation.rs",
        ),
    ),
    (
        "P5 frontends/backends/solvers",
        ("src/frontends/", "src/backends/", "src/solver/"),
    ),
    (
        "P6 bench/main/api/misc",
        (
            "src/bench_prelude.rs",
            "src/lib.rs",
            "src/main.rs",
            "src/api.rs",
            "src/spot.rs",
            "src/network/",
            "src/models/spice_utils.rs",
            "src/models/terminal_utils.rs",
            "src/sim/op.rs",
        ),
    ),
]

DOC_PREFIX_RE = re.compile(r"^\s*///\s?(.*)$")
FN_RE = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:async\s+)?(?:const\s+)?fn\s+"
    r"([A-Za-z_][A-Za-z0-9_]*)"
)
TARGET_RE = re.compile(r"`([^`]+\.rs)`\s*[—–-]?\s*`([^`]+)`")
MUTATION_MARKER = "**Mutation coverage**"


@dataclass(frozen=True)
class Mutant:
    """A single mutant from cargo-mutants output."""

    name: str
    file: str
    function: str
    genre: str
    summary: str = ""

    @property
    def key(self) -> tuple[str, str]:
        return (self.file, self.function)


@dataclass(frozen=True)
class TestDoc:
    """A test function and the doc comment immediately before it."""

    file: str
    name: str
    line: int
    doc: tuple[str, ...]


def rel_to_repo(path: Path) -> str:
    """Return a stable repo-relative path using forward slashes."""
    try:
        return path.resolve().relative_to(REPO_ROOT).as_posix()
    except ValueError:
        return path.as_posix()


def load_outcomes(path: Path) -> list[Mutant]:
    data = json.loads(path.read_text(encoding="utf-8"))
    # New format: list of mutant dicts (from `cargo mutants --list --json`)
    if isinstance(data, list):
        mutants: list[Mutant] = []
        for raw in data:
            function = raw.get("function") or {}
            mutants.append(
                Mutant(
                    name=raw.get("name", ""),
                    file=raw.get("file", ""),
                    function=function.get("function_name") or "<unknown>",
                    genre=raw.get("genre", "unknown"),
                    summary="",  # List format has no summary info
                )
            )
        return mutants

    # Old format: dict with "outcomes" key containing row dicts with "summary"
    rows = data.get("outcomes", []) if isinstance(data, dict) else data
    mutants: list[Mutant] = []
    for row in rows:
        scenario = row.get("scenario")
        if not isinstance(scenario, dict):
            continue
        raw = scenario.get("Mutant")
        if not isinstance(raw, dict):
            continue
        function = raw.get("function") or {}
        mutants.append(
            Mutant(
                name=raw.get("name", ""),
                file=raw.get("file", ""),
                function=function.get("function_name") or "<unknown>",
                genre=raw.get("genre", "unknown"),
                summary=row.get("summary", ""),
            )
        )
    return mutants


def load_list(path: Path) -> list[Mutant]:
    data = json.loads(path.read_text(encoding="utf-8"))
    mutants: list[Mutant] = []
    for raw in data:
        function = raw.get("function") or {}
        mutants.append(
            Mutant(
                name=raw.get("name", ""),
                file=raw.get("file", ""),
                function=function.get("function_name") or "<unknown>",
                genre=raw.get("genre", "unknown"),
            )
        )
    return mutants


def load_mutants(args: argparse.Namespace) -> tuple[list[Mutant], str]:
    if args.list_json:
        list_path = Path(args.list_json)
        if not list_path.exists():
            raise SystemExit(f"cargo-mutants list not found: {list_path}")
        return load_list(list_path), rel_to_repo(list_path)

    if args.run_list:
        raw = subprocess.check_output(
            ["cargo", "mutants", "--list", "--json"], text=True
        )
        data = json.loads(raw)
        mutants = [
            Mutant(
                name=item.get("name", ""),
                file=item.get("file", ""),
                function=(item.get("function") or {}).get("function_name")
                or "<unknown>",
                genre=item.get("genre", "unknown"),
            )
            for item in data
        ]
        return mutants, "cargo mutants --list --json"

    outcomes = Path(args.outcomes)
    if outcomes.exists():
        return load_outcomes(outcomes), rel_to_repo(outcomes)

    raise SystemExit(
        f"No mutant data found. Expected {outcomes} or pass --list-json/--run-list."
    )


def is_missed(mutant: Mutant) -> bool:
    """Whether this mutant should be covered by the current effort."""
    if mutant.summary:
        return mutant.summary == "MissedMutant"
    # New format (list of mutants from --list-json) has no summary;
    # treat all as needing coverage.
    return True


def selected_mutants(mutants: list[Mutant], include_caught: bool) -> list[Mutant]:
    if include_caught:
        return [m for m in mutants if m.summary not in {"Unviable", "Timeout"}]
    if any(m.summary for m in mutants):
        return [m for m in mutants if is_missed(m)]
    return mutants


def phase_for(file: str) -> str:
    for name, prefixes in PHASES:
        if any(file == prefix or file.startswith(prefix) for prefix in prefixes):
            return name
    return "unclassified"


def format_table(headers: list[str], rows: list[list[str]]) -> list[str]:
    lines = [
        "| " + " | ".join(headers) + " |",
        "|" + "|".join("---" for _ in headers) + "|",
    ]
    lines.extend("| " + " | ".join(row) + " |" for row in rows)
    return lines


def command_report(args: argparse.Namespace) -> int:
    mutants, source = load_mutants(args)
    selected = selected_mutants(mutants, args.include_caught)

    if not selected:
        print(f"No selected mutants in {source}.")
        return 0

    summary_counts = Counter(m.summary or "Generated" for m in mutants)
    has_outcomes = any(m.summary for m in mutants)
    caught = summary_counts.get("CaughtMutant", 0)
    missed = summary_counts.get("MissedMutant", 0)
    score = caught / (caught + missed) * 100 if caught + missed else 0.0

    print(f"# Mutation report\n")
    print(f"Source: `{source}`\n")
    print(f"Selected mutants: **{len(selected)}**\n")

    if has_outcomes:
        order = ["CaughtMutant", "MissedMutant", "Unviable", "Timeout"]
        parts = [f"{key}={summary_counts[key]}" for key in order if key in summary_counts]
        parts.extend(
            f"{key}={value}"
            for key, value in sorted(summary_counts.items())
            if key not in order
        )
        print("Status: " + ", ".join(parts) + "\n")
        print(f"Mutation score: **{score:.1f}%** (caught / caught+missed)\n")

    if args.by_phase:
        phase_counts = Counter(phase_for(m.file) for m in selected)
        rows = [
            [name, str(count)]
            for name, count in sorted(
                phase_counts.items(), key=lambda item: (-item[1], item[0])
            )
        ]
        print("## By phase\n")
        print("\n".join(format_table(["Phase", "Mutants"], rows)))
        print()

    by_file = Counter(m.file for m in selected)
    file_rows = [
        [f"`{file}`", str(count)]
        for file, count in by_file.most_common(args.top)
    ]
    print(f"## By file (top {min(args.top, len(file_rows))})\n")
    print("\n".join(format_table(["File", "Mutants"], file_rows)))
    print()

    by_function = Counter(m.key for m in selected)
    genres_by_function: dict[tuple[str, str], Counter[str]] = defaultdict(Counter)
    for m in selected:
        genres_by_function[m.key][m.genre] += 1
    function_rows = []
    for (file, function), count in by_function.most_common(args.top):
        genres = ", ".join(
            f"{genre}={n}"
            for genre, n in genres_by_function[(file, function)].most_common(3)
        )
        function_rows.append(
            [f"`{file}`", f"`{function}`", str(count), genres]
        )
    print(f"## By function (top {min(args.top, len(function_rows))})\n")
    print(
        "\n".join(
            format_table(["File", "Function", "Mutants", "Genres"], function_rows)
        )
    )
    print()

    by_genre = Counter(m.genre for m in selected)
    genre_rows = [[genre, str(count)] for genre, count in by_genre.most_common()]
    print("## By genre\n")
    print("\n".join(format_table(["Genre", "Mutants"], genre_rows)))
    return 0


def extract_test_docs(source_root: Path) -> tuple[dict[tuple[str, str], list[TestDoc]], list[str]]:
    """Parse test docstrings and their mutation-coverage targets."""
    targets: dict[tuple[str, str], list[TestDoc]] = defaultdict(list)
    malformed: list[str] = []

    for path in sorted(source_root.rglob("*.rs")):
        file_key = rel_to_repo(path)
        lines = path.read_text(encoding="utf-8", errors="replace").splitlines()
        doc: list[str] = []
        saw_test = False
        line_no = 0

        while line_no < len(lines):
            line = lines[line_no]
            stripped = line.strip()

            doc_match = DOC_PREFIX_RE.match(line)
            if doc_match:
                doc.append(doc_match.group(1).rstrip())
                line_no += 1
                continue

            if stripped.startswith("#["):
                if stripped.startswith("#[test]"):
                    saw_test = True
                line_no += 1
                continue

            fn_match = FN_RE.match(line)
            if fn_match and saw_test:
                test = TestDoc(
                    file=file_key,
                    name=fn_match.group(1),
                    line=line_no + 1,
                    doc=tuple(doc),
                )
                marker = next(
                    (i for i, text in enumerate(test.doc) if MUTATION_MARKER in text),
                    None,
                )
                if marker is not None:
                    section = test.doc[marker + 1 :]
                    bullets = _mutation_bullets(section)
                    if not bullets:
                        malformed.append(
                            f"{file_key}:{test.line}: {test.name} has "
                            f"{MUTATION_MARKER} but no target bullets"
                        )
                    for bullet in bullets:
                        for target in TARGET_RE.finditer(bullet):
                            key = (Path(target.group(1)).as_posix(), target.group(2))
                            targets[key].append(test)
                doc = []
                saw_test = False
                line_no += 1
                continue

            if not saw_test and (not stripped or stripped.startswith("//")):
                doc = []
            elif not saw_test:
                doc = []

            line_no += 1

    return targets, malformed


def _mutation_bullets(section: tuple[str, ...]) -> list[str]:
    bullets: list[str] = []
    current: str | None = None

    for raw in section:
        text = raw.strip()
        if text.startswith("# ") or (
            text.startswith("**") and text.endswith("**") and text != MUTATION_MARKER
        ):
            if current is not None:
                bullets.append(current)
            current = None
            break
        if text.startswith("- "):
            if current is not None:
                bullets.append(current)
            current = text[2:].strip()
        elif current is not None and text:
            current += " " + text

    if current is not None:
        bullets.append(current)
    return bullets


def load_allowlist(path: Path) -> set[tuple[str, str]]:
    if not path.exists():
        raise SystemExit(f"Allowlist not found: {path}")
    allowed: set[tuple[str, str]] = set()
    documented = False
    for raw in path.read_text(encoding="utf-8").splitlines():
        stripped = raw.strip()
        if not stripped:
            documented = False
            continue
        if stripped.startswith("#"):
            documented = True
            continue
        match = re.match(r"^(.*?\.rs)::(.*)$", stripped)
        if not match:
            raise SystemExit(f"Invalid allowlist entry in {path}: {raw}")
        if not documented:
            raise SystemExit(
                f"Undocumented allowlist entry in {path}: {stripped}\n"
                "Every entry needs a comment line above it explaining why the "
                "mutant is equivalent or untestable."
            )
        allowed.add((match.group(1), match.group(2)))
        documented = False
    return allowed


def command_check_docs(args: argparse.Namespace) -> int:
    mutants, source = load_mutants(args)
    selected = selected_mutants(mutants, args.include_caught)
    all_keys = {m.key for m in mutants}

    source_root = Path(args.source_root)
    documented, malformed = extract_test_docs(source_root)
    allowlist = load_allowlist(Path(args.allowlist))

    covered = set(documented) | allowlist
    by_key = Counter(m.key for m in selected)
    uncovered = {
        key: count for key, count in by_key.items() if key not in covered
    }

    stale_targets = sorted(set(documented) - all_keys)
    stale_allowlist = sorted(
        key
        for key in allowlist
        if key not in all_keys or by_key.get(key, 0) == 0 or key in documented
    )

    print("# Mutation docstring coverage\n")
    print(f"Source: `{source}`\n")
    print(f"Selected mutants: **{len(selected)}**\n")
    print(f"Functions with mutants: **{len(by_key)}**\n")
    print(f"Documented functions: **{len(documented)}**\n")
    print(f"Allowlisted functions: **{len(allowlist)}**\n")
    print(f"Uncovered functions: **{len(uncovered)}**\n")

    if uncovered:
        print("\n## Uncovered functions\n")
        for (file, function), count in sorted(
            uncovered.items(), key=lambda item: (-item[1], item[0])
        ):
            print(f"- `{file}::{function}` ({count} mutants)")

    if malformed:
        print("\n## Malformed mutation-coverage sections\n")
        for message in malformed:
            print(f"- {message}")

    if stale_targets:
        print("\n## Documentation targets with no generated mutants\n")
        for file, function in stale_targets:
            print(f"- `{file}::{function}`")

    if stale_allowlist:
        print("\n## Allowlist entries that can be removed\n")
        for file, function in stale_allowlist:
            print(f"- `{file}::{function}`")

    if args.warn_only:
        return 0
    return 1 if uncovered or malformed else 0


def command_gen_allowlist(args: argparse.Namespace) -> int:
    mutants, source = load_mutants(args)
    selected = selected_mutants(mutants, args.include_caught)
    documented, _ = extract_test_docs(Path(args.source_root))
    by_key = Counter(m.key for m in selected)
    genres: dict[tuple[str, str], Counter[str]] = defaultdict(Counter)
    for m in selected:
        genres[m.key][m.genre] += 1

    uncovered = sorted(set(by_key) - set(documented))
    output = Path(args.allowlist)
    output.parent.mkdir(parents=True, exist_ok=True)

    lines = [
        "# Mutation coverage ratchet allowlist.",
        "#",
        "# Each line is a function that still has missed mutants and no test",
        "# docstring under **Mutation coverage**. Remove a line as soon as the",
        "# function gets a real kill test. Regenerate with:",
        "#   python3 scripts/mutants_report.py gen-allowlist",
        f"# Source: {source}",
        "",
    ]
    for file, function in uncovered:
        counts = genres[(file, function)]
        detail = ", ".join(f"{genre}={n}" for genre, n in counts.most_common())
        lines.append(f"{file}::{function}  # {by_key[(file, function)]} mutants: {detail}")

    output.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(
        f"Wrote {len(uncovered)} uncovered functions to {rel_to_repo(output)} "
        f"({sum(by_key[key] for key in uncovered)} mutants)."
    )
    return 0


def load_thresholds(path: Path) -> list[tuple[str, float]]:
    """Read `<scope> <minimum-percent>` lines; `overall` covers the whole tree."""
    if not path.exists():
        raise SystemExit(f"Thresholds not found: {path}")
    thresholds: list[tuple[str, float]] = []
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.split("#", 1)[0].strip()
        if not line:
            continue
        scope, _, minimum = line.partition(" ")
        try:
            thresholds.append((scope, float(minimum)))
        except ValueError:
            raise SystemExit(f"Invalid threshold entry in {path}: {raw}")
    return thresholds


def scope_score(mutants: list[Mutant], scope: str) -> tuple[int, int] | None:
    """Return (caught, scored) for mutants in `scope`, or None if there are none."""
    rows = [
        mutant
        for mutant in mutants
        if scope in {"overall", "."} or mutant.file.startswith(scope)
    ]
    counts = Counter(mutant.summary for mutant in rows)
    caught = counts.get("CaughtMutant", 0)
    missed = counts.get("MissedMutant", 0)
    if caught + missed == 0:
        return None
    return caught, caught + missed


def command_check_thresholds(args: argparse.Namespace) -> int:
    mutants, source = load_mutants(args)
    if not any(mutant.summary for mutant in mutants):
        raise SystemExit(
            "No outcomes in the input - thresholds need a cargo-mutants run "
            "(outcomes.json), not a --list-json listing"
        )
    thresholds = load_thresholds(Path(args.thresholds))

    print("# Mutation score thresholds\n")
    print(f"Source: `{source}`\n")
    print("| Scope | Caught | Scored | Score | Floor | Status |")
    print("|---|---:|---:|---:|---:|---|")
    failures: list[str] = []
    for scope, minimum in thresholds:
        score = scope_score(mutants, scope)
        if score is None:
            print(f"| `{scope}` | - | - | - | {minimum:.0f}% | MISSING |")
            failures.append(f"{scope}: no mutants recorded")
            continue
        caught, scored = score
        percent = caught / scored * 100
        status = "ok" if percent >= minimum else "FAIL"
        if status == "FAIL":
            failures.append(f"{scope}: {percent:.1f}% < {minimum:.0f}%")
        print(
            f"| `{scope}` | {caught} | {scored} | {percent:.1f}% | "
            f"{minimum:.0f}% | {status} |"
        )
    if failures:
        print("\n## Below the ratchet\n")
        for failure in failures:
            print(f"- {failure}")
        return 1
    print("\nAll scopes meet their floors.")
    return 0


def add_data_options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument(
        "--outcomes",
        default=str(DEFAULT_OUTCOMES),
        help="Path to mutants.out/outcomes.json",
    )
    parser.add_argument(
        "--list-json",
        help="Path to JSON from `cargo mutants --list --json`",
    )
    parser.add_argument(
        "--run-list",
        action="store_true",
        help="Run `cargo mutants --list --json` if no cached data exists",
    )
    parser.add_argument(
        "--include-caught",
        action="store_true",
        help="Include caught mutants as well as missed mutants",
    )


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    subparsers = parser.add_subparsers(dest="command", required=True)

    report = subparsers.add_parser("report", help="Summarize mutation results")
    add_data_options(report)
    report.add_argument("--top", type=int, default=30, help="Rows per table")
    report.add_argument(
        "--by-phase",
        action="store_true",
        help="Include the implementation-phase breakdown",
    )
    report.set_defaults(func=command_report)

    check = subparsers.add_parser(
        "check-docs", help="Check mutation-coverage test docstrings"
    )
    add_data_options(check)
    check.add_argument(
        "--source-root",
        default=str(DEFAULT_SOURCE_ROOT),
        help="Directory containing Rust sources",
    )
    check.add_argument(
        "--allowlist",
        default=str(DEFAULT_ALLOWLIST),
        help="Ratchet allowlist of currently uncovered functions",
    )
    check.add_argument(
        "--warn-only",
        action="store_true",
        help="Print findings but exit successfully",
    )
    check.set_defaults(func=command_check_docs)

    generate = subparsers.add_parser(
        "gen-allowlist", help="Regenerate the ratchet allowlist"
    )
    add_data_options(generate)
    generate.add_argument(
        "--source-root",
        default=str(DEFAULT_SOURCE_ROOT),
        help="Directory containing Rust sources",
    )
    generate.add_argument(
        "--allowlist",
        default=str(DEFAULT_ALLOWLIST),
        help="Ratchet allowlist output path",
    )
    generate.set_defaults(func=command_gen_allowlist)

    thresholds = subparsers.add_parser(
        "check-thresholds", help="Check per-module mutation scores against floors"
    )
    add_data_options(thresholds)
    thresholds.add_argument(
        "--thresholds",
        default=str(DEFAULT_THRESHOLDS),
        help="Per-module mutation-score floors",
    )
    thresholds.set_defaults(func=command_check_thresholds)

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    sys.exit(main())
