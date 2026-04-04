.PHONY: build build-server build-cli build-sdk build-dashboard build-diff \
       test test-server test-diff test-cli test-sdk \
       lint lint-rust lint-dart \
       docker up down clean dev-server dev-dashboard

# ── Build ──────────────────────────────────────────────────────────

build: build-server build-cli build-sdk build-dashboard build-diff

build-server:
	cd server && cargo build --release

build-cli:
	cd cli && dart pub get

build-sdk:
	cd sdk && flutter pub get

build-dashboard:
	cd dashboard && npm install && npm run build

build-diff:
	cd tools/diff && cargo build --release

# ── Test ───────────────────────────────────────────────────────────

test: test-server test-diff test-cli test-sdk

test-server:
	cd server && cargo test

test-diff:
	cd tools/diff && cargo test

test-cli:
	cd cli && dart test

test-sdk:
	cd sdk && flutter test

# ── Lint ───────────────────────────────────────────────────────────

lint: lint-rust lint-dart

lint-rust:
	cd server && cargo clippy -- -D warnings
	cd updater && cargo clippy -- -D warnings
	cd tools/diff && cargo clippy -- -D warnings

lint-dart:
	cd cli && dart analyze
	cd sdk && dart analyze

# ── Docker ─────────────────────────────────────────────────────────

docker:
	docker-compose build

up:
	docker-compose up -d

down:
	docker-compose down

# ── Clean ──────────────────────────────────────────────────────────

clean:
	cd server && cargo clean
	cd updater && cargo clean
	cd tools/diff && cargo clean
	rm -rf dashboard/node_modules dashboard/dist
	rm -rf cli/.dart_tool sdk/.dart_tool

# ── Dev ────────────────────────────────────────────────────────────

dev-server:
	cd server && DATABASE_URL="sqlite:canopy.db?mode=rwc" \
		STORAGE_PATH="./storage" \
		HOST="127.0.0.1" \
		PORT="8080" \
		cargo run

dev-dashboard:
	cd dashboard && npm run dev
