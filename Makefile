CARGO ?= cargo
PYTHON ?= python3
GOWN ?= target/debug/gown
.DEFAULT_GOAL := build

.PHONY: build test smoke memory verify demo contracts lint release platform
build:
	$(CARGO) build --workspace --offline --locked
release:
	$(CARGO) build --workspace --release --offline --locked
test:
	$(CARGO) test --workspace --offline --locked
smoke: build
	$(PYTHON) tests/smoke.py "$(GOWN)"
demo: build
	"$(GOWN)" run examples/counter.gown
contracts:
	$(PYTHON) scripts/check-project.py
	$(PYTHON) scripts/render-manual.py --check
lint:
	$(CARGO) fmt --all -- --check
	$(CARGO) clippy --workspace --all-targets --offline --locked -- -D warnings
platform:
	$(PYTHON) tests/platform/check.py
memory: build
	$(PYTHON) tests/memory.py "$(GOWN)"
verify: test smoke memory contracts lint
