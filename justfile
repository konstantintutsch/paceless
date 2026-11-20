# Run the Mac app on a test database in target, leaving the real data untouched
mac:
    PACELESS_DATABASE=target/paceless.sqlite cargo run --package paceless

# Build the Mac app as Paceless.app, a disk image and an update archive in target/release and sign both, needs rsvg-convert and minisign
dmg:
    sh mac/bundle/dmg.sh

# Build the Mac app and copy its update archive, disk image and their signatures to a directory on a server, e.g. `just deploy host:paceless/backend/releases`
deploy destination: dmg
    version=$(cargo pkgid --package paceless | sed 's/.*@//') && scp "target/release/Paceless-$version.zip" "target/release/Paceless-$version.zip.minisig" "target/release/Paceless-$version.dmg" "target/release/Paceless-$version.dmg.minisig" "{{destination}}"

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
