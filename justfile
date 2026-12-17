# Shell per platform: sh on unix (just's default), PowerShell on Windows.
set windows-shell := ["powershell.exe", "-NoProfile", "-Command"]

# python3 on unix, python on Windows.
python := if os_family() == "windows" { "python" } else { "python3" }

check:
    cargo fmt
    cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery
    cargo test
    cargo doc --no-deps
    {{python}} scripts/ci.py src

check-performance:
    cargo fmt
    cargo bench

check-mutants: # This WILL Take hours
    cargo fmt
    cargo test
    cargo mutants
