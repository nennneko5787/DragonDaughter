.PHONY: run build test spec fmt clippy check

run:
	cargo run --release

build:
	cargo build

test:
	cargo test

spec:
	cargo test --test spec_health -- --nocapture

fmt:
	cargo fmt --check

clippy:
	cargo clippy --all-targets -- -D warnings

check: fmt clippy test
