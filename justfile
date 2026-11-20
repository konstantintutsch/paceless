# Run the Mac app on a test database in target, leaving the real data untouched
mac:
    PACELESS_DATABASE=target/paceless.sqlite cargo run --package paceless

# Build the image of the web app and serve it on port 8080 of every interface, e.g. http://localhost:8080, until stopped with Ctrl-C
web:
    docker build --file web/Dockerfile --build-arg PACELESS_SERVER --tag paceless/web:dev .
    docker run --rm --publish 8080:80 paceless/web:dev

# Build the Mac app as Paceless.app, a disk image and an update archive in target/release and sign both, needs rsvg-convert and minisign
dmg:
    sh app/bundle/dmg.sh

# Build the Mac app and copy its update archive, disk image and their signatures to a directory on a server, e.g. `just deploy host:paceless/backend/releases`, then build the images of the sync server and the web app for `platform` and load them into Docker on that host without starting them
deploy destination platform="linux/amd64": dmg
    version=$(cargo pkgid --package paceless | sed 's/.*@//') && scp "target/release/Paceless-$version.zip" "target/release/Paceless-$version.zip.minisig" "target/release/Paceless-$version.dmg" "target/release/Paceless-$version.dmg.minisig" "{{destination}}"
    docker build --platform "{{platform}}" --file backend/Dockerfile --tag paceless/backend:latest .
    docker build --platform "{{platform}}" --file web/Dockerfile --build-arg PACELESS_SERVER --tag paceless/web:latest .
    destination="{{destination}}" && docker save paceless/backend:latest paceless/web:latest | gzip | ssh "${destination%%:*}" 'gunzip | docker load'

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

# Check lints of the app built for the browser, needs the wasm32-unknown-unknown target and clang
check-web:
    cargo clippy --package paceless --target wasm32-unknown-unknown -- --deny warnings
