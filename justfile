# set shell := ["powershell.exe", "-NoLogo", "-Command"]
check:
    cargo fmt
    cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery
    cargo test
    cargo doc --no-deps
    python3 scripts/ci.py src

check-performance:
    cargo fmt
    