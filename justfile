# Run the Mac app
mac:
    cargo run --package paceless

# Build the Mac app as Paceless.app and a disk image in target/release, needs rsvg-convert
dmg:
    sh mac/bundle/dmg.sh

# Start the sync server and its database, configured in backend/.env
backend:
    docker compose --file backend/compose.yaml up --build --detach

# Stop the sync server and its database
down:
    docker compose --file backend/compose.yaml down

# Format the code of all components
fmt:
    cargo fmt --all

# Check formatting, lints and tests of all components
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- --deny warnings
    cargo test --workspace
