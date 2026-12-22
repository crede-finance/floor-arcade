.PHONY: play build check audit

CARGO_RUN := cargo run --locked
ifneq ($(DEBUG),1)
CARGO_RUN += --release
endif

play:
	$(CARGO_RUN) -- $(ARGS)

build:
	cargo build --release --locked --bins
	mkdir -p bin
	cp target/release/floor-arcade bin/

check:
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo test --locked --workspace
	node --test docs/reference/floor-arcade-mock.test.cjs

audit:
	cargo audit
