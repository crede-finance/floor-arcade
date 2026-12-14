.PHONY: play last-bid build check audit

play:
	cargo run --locked -- $(ARGS)

last-bid:
	cargo run --locked --bin last-bid -- $(ARGS)

build:
	cargo build --release --locked --bins
	mkdir -p bin
	cp target/release/wick-shift target/release/last-bid bin/

check:
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	node --test docs/reference/floor-arcade-mock.test.cjs

audit:
	cargo audit
