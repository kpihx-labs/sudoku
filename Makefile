PORT ?= 8000
.PHONY: help check install push tag push-tags release web web-build

VERSION := $(shell cargo metadata --no-deps --format-version 1 | jq -r '.packages[0].version')
TAG := v$(VERSION)
KNOWN_PUZZLE := 530070000600195000098000060800060003400803001700020006060000280000419005000080079

help:
	@printf '%s\n' \
	  'make check       Format, lint, test, release-build, and smoke-test' \
	  'make install     Install the native sudoku binary through Cargo' \
	  'make push        Push main to GitLab and GitHub' \
	  'make web         Build and serve the browser game on loopback' \
	  'make release     Check, push, tag, and push the current tag'

check:
	cargo fmt --check
	cargo clippy --all-targets --all-features -- -D warnings
	cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings
	cargo test --all-targets --all-features
	cargo build --release --locked
	$(MAKE) web-build
	node --check web/app.js
	cargo run --locked -- --help
	cargo run --locked -- --version
	cargo run --locked -- generate --difficulty hard --seed 42
	cargo run --locked -- solve $(KNOWN_PUZZLE)
	cargo run --locked -- analyze $(KNOWN_PUZZLE)

install: check
	cargo install --path . --force --locked

push:
	git push gitlab main
	git push github main

tag:
	git rev-parse --verify "refs/tags/$(TAG)" >/dev/null 2>&1 || git tag -a "$(TAG)" -m "Release $(TAG)"

push-tags:
	git push gitlab "refs/tags/$(TAG)"
	git push github "refs/tags/$(TAG)"

release: check push tag push-tags


web-build:
	cargo build --release --locked --lib --target wasm32-unknown-unknown
	wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/release/sudoku.wasm

web: web-build
	exec python3 scripts/serve-web.py --port "$(PORT)" --directory web
