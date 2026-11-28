# Recipes for Windows run in PowerShell, the others need a Unix shell
set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]

# Run the Mac app on a test database in target, leaving the real data untouched
mac:
    PACELESS_DATABASE=target/paceless.sqlite cargo run --package paceless

# Run the Linux app on a test database in target, leaving the real data untouched
[linux]
linux:
    PACELESS_DATABASE=target/paceless.sqlite cargo run --package paceless

# Run the Windows app on a test database in target, leaving the real data untouched
[windows]
windows:
    $env:PACELESS_DATABASE = 'target/paceless.sqlite'; cargo run --package paceless

# Build the Linux app as Paceless-<version>-linux-<architecture>.tar.gz in target/release
[linux]
linux-release:
    cargo build --release --package paceless
    version=$(cargo pkgid --package paceless | sed 's/.*@//') && tar --create --gzip --file "target/release/Paceless-$version-linux-$(uname -m).tar.gz" --directory target/release paceless

# Build the Windows app as Paceless-<version>-windows-<architecture>.zip in target/release
[windows]
windows-release:
    cargo build --release --package paceless
    $version = (cargo pkgid --package paceless) -replace '.*@', ''; $architecture = @{ AMD64 = 'x86_64'; ARM64 = 'aarch64' }[$env:PROCESSOR_ARCHITECTURE]; Compress-Archive -Force -Path target/release/paceless.exe -DestinationPath "target/release/Paceless-$version-windows-$architecture.zip"

# Build the image of the web app and serve it on port 8080 of every interface, e.g. http://localhost:8080, until stopped with Ctrl-C
web:
    docker build --file web/Dockerfile --build-arg PACELESS_SERVER --tag paceless/web:dev .
    docker run --rm --publish 8080:80 paceless/web:dev

# Build the Mac app as Paceless.app, a disk image and an update archive in target/release and sign both, needs rsvg-convert and minisign
dmg:
    sh app/bundle/dmg.sh

# Build the Linux app for `platform`, linux/amd64 or linux/arm64, and the Windows app for x86_64 in Docker, as the archives of `just linux-release` and `just windows-release` in target/release, and sign both, needs minisign
cross platform="linux/amd64":
    sh app/bundle/cross.sh "{{platform}}"

# Build the images of the sync server and the web app from the repository, then start them and the database, configured in backend/.env
backend:
    docker build --file backend/Dockerfile --tag ghcr.io/konstantintutsch/paceless/backend:latest .
    docker build --file web/Dockerfile --build-arg PACELESS_SERVER --tag ghcr.io/konstantintutsch/paceless/web:latest .
    docker compose --file backend/docker-compose.yaml up --detach

# Stop the sync server and its database
down:
    docker compose --file backend/docker-compose.yaml down

# Run the sync server on http://localhost:60100 for the apps of `PACELESS_SERVER=http://localhost:60100 just mac` or `just web`, with a throwaway database and the admin admin@example.com with the password password123, until stopped with Ctrl-C. It logs emails instead of sending them, e.g. the code to confirm a registration.
test-backend:
    #!/usr/bin/env bash
    set -euo pipefail
    compose="docker compose --file backend/docker-compose.test.yaml"
    $compose up --detach --wait
    trap '[ -n "${pid:-}" ] && kill "$pid" 2>/dev/null; $compose down' EXIT
    trap 'exit 130' INT TERM
    cargo build --package backend
    API_HOST=127.0.0.1 API_PORT=60100 \
        DATABASE_URL=postgres://paceless:paceless@127.0.0.1:60110/paceless \
        JWT_SECRET=test-backend-jwt-secret \
        MAIL_FROM='Paceless <paceless@localhost>' \
        TOTP_ISSUER='Paceless Test' TOTP_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA= \
        OPENAPI=true WEB_ORIGINS=http://localhost:8080 \
        RUST_LOG="${RUST_LOG:-info}" target/debug/backend &
    pid=$!
    # the users table exists once the server has run the migrations
    until curl --silent --fail --output /dev/null http://127.0.0.1:60100/health; do
        kill -0 "$pid" 2>/dev/null || exit 1
        sleep 0.2
    done
    # argon2 hash of password123
    $compose exec -T db psql --quiet --username paceless --dbname paceless --command \
        "INSERT INTO users (email, password_hash, admin) VALUES ('admin@example.com', '\$argon2id\$v=19\$m=19456,t=2,p=1\$xKyImHJzeuBYxY0UzsQItg\$ntAzRQBLrw9Y7MpuOtZXQxpqoO52+g0dtP5jbGkeIv0', TRUE)"
    echo "Admin admin@example.com with the password password123, dashboard on http://localhost:60100/admin"
    wait "$pid"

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
