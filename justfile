# Run the Mac app on a test database in target, leaving the real data untouched
mac:
    PACELESS_DATABASE=target/paceless.sqlite cargo run --package paceless

# Serve the web app on http://localhost:8080 and rebuild it on changes, needs the wasm32-unknown-unknown target and trunk
web:
    cd web && trunk serve

# Build the Mac app as Paceless.app, a disk image and an update archive in target/release and sign both, needs rsvg-convert and minisign
dmg:
    sh app/bundle/dmg.sh

# Build the Mac app and copy its update archive, disk image and their signatures to a directory on a server, e.g. `just deploy host:paceless/backend/releases`, then build the image of the sync server for `platform` and load it into Docker on that host without starting it
deploy destination platform="linux/amd64": dmg
    version=$(cargo pkgid --package paceless | sed 's/.*@//') && scp "target/release/Paceless-$version.zip" "target/release/Paceless-$version.zip.minisig" "target/release/Paceless-$version.dmg" "target/release/Paceless-$version.dmg.minisig" "{{destination}}"
    docker build --platform "{{platform}}" --file backend/Dockerfile --tag paceless/backend:latest .
    destination="{{destination}}" && docker save paceless/backend:latest | gzip | ssh "${destination%%:*}" 'gunzip | docker load'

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
