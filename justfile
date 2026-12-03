set shell := ["powershell.exe", "-NoLogo", "-Command"]

# Schneller Check für Commits
fast-gate:
    cargo fmt
    cargo check --all-targets
    cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery