.DEFAULT_GOAL := web
.PHONY: web tui check
PORT ?= 0
KNOWN_PUZZLE := 530070000600195000098000060800060003400803001700020006060000280000419005000080079

web:
	cargo build --release --locked --lib --target wasm32-unknown-unknown
	wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/release/sudoku.wasm
	exec python3 scripts/serve-web.py --port "$(PORT)" --directory web $(WEB_ARGS)

tui:
	exec cargo run --release --locked -- $(TUI_ARGS)

check:
	cargo fmt --check
	cargo clippy --all-targets --all-features -- -D warnings
	cargo clippy --lib --target wasm32-unknown-unknown -- -D warnings
	cargo test --all-targets --all-features
	cargo build --release --locked
	cargo build --release --locked --lib --target wasm32-unknown-unknown
	wasm-bindgen --target web --no-typescript --out-dir web/pkg target/wasm32-unknown-unknown/release/sudoku.wasm
	cargo run --locked -- --help
	cargo run --locked -- --version
	cargo run --locked -- generate --difficulty hard --seed 42
	cargo run --locked -- solve $(KNOWN_PUZZLE)
	cargo run --locked -- analyze $(KNOWN_PUZZLE)
	@set -e; for file in web/*.js; do node --input-type=module --check < "$$file"; done
