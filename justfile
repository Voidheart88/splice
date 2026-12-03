#set shell := ["powershell.exe", "-NoLogo", "-Command"]
check:
    cargo fmt
    cargo clippy --all-targets --all-features -- -D warnings -D clippy::nursery
    cargo test