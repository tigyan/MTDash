Build UI before Rust (embedded assets). Use current stable Rust and Node 26.
Run (cd ui && npm ci && npm run check && npm run build), then cargo fmt --check, cargo clippy --locked -- -D warnings, cargo test --locked and docker compose config -q.
Keep RouterOS access read-only. Never commit secrets, LAN captures or SQLite files.
