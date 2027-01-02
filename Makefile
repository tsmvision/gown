CARGO ?= cargo
PYTHON ?= python3
GOWN ?= target/debug/gown
.DEFAULT_GOAL := build

.PHONY: build test smoke bounds memory api sanitize bench fuzz embedded verify demo contracts lint release platform desktop
build:
	$(CARGO) build --workspace --offline --locked
release:
	$(CARGO) build --workspace --release --offline --locked
test:
	$(CARGO) test --workspace --offline --locked
smoke: build
	$(PYTHON) tests/smoke.py "$(GOWN)"
	$(PYTHON) tests/bundled_diagnostics.py
	$(PYTHON) tests/local_packages.py "$(GOWN)"
	$(PYTHON) tests/modules.py "$(GOWN)"
	$(PYTHON) tests/tooling.py "$(GOWN)"
	$(PYTHON) tests/streams.py "$(GOWN)"
	$(PYTHON) tests/structured.py "$(GOWN)"
	$(PYTHON) tests/tcp.py "$(GOWN)"
	$(PYTHON) tests/service.py "$(GOWN)"
	$(PYTHON) tests/ci_reuse.py
	$(PYTHON) tests/release_archive.py
	$(PYTHON) tests/byte_sequences.py "$(GOWN)"
	$(PYTHON) tests/byte_order.py "$(GOWN)"
	$(PYTHON) tests/decimal_powers.py "$(GOWN)"
	$(PYTHON) tests/buffer_copy.py "$(GOWN)"
	$(PYTHON) tests/subranges.py "$(GOWN)"
	$(PYTHON) tests/string_search.py "$(GOWN)"
	$(PYTHON) tests/sequence_results.py "$(GOWN)"
	$(PYTHON) tests/trim.py "$(GOWN)"
	$(PYTHON) tests/maps.py "$(GOWN)"
	$(PYTHON) tests/binary_search.py "$(GOWN)"
	$(PYTHON) tests/sort_inputs.py "$(GOWN)"
	$(PYTHON) tests/predicates.py "$(GOWN)"
	$(PYTHON) tests/generics.py "$(GOWN)"
	$(PYTHON) tests/logic.py "$(GOWN)"
	$(PYTHON) tests/switch.py "$(GOWN)"
demo: build
	"$(GOWN)" run examples/counter.gown
contracts:
	$(PYTHON) scripts/stdlib_inventory.py
	$(PYTHON) scripts/stdlib_progress.py
	$(PYTHON) scripts/check-project.py
	$(PYTHON) scripts/render-manual.py --check
	$(PYTHON) tests/support_matrix.py
lint:
	$(CARGO) fmt --all -- --check
	rustfmt --edition 2021 --check tests/bench/kernel.rs tests/bench/sort.rs tests/bench/matrix.rs tests/bench/lookup.rs tests/bench/sum.rs tests/bench/text.rs tests/bench/allocate.rs tests/bench/record.rs tests/bench/guard.rs tests/bench/window.rs tests/bench/words.rs tests/fuzz/driver.rs
	$(CARGO) clippy --workspace --all-targets --offline --locked -- -D warnings
desktop:
	$(PYTHON) tests/desktop.py
platform: build
	$(PYTHON) tests/platform/check.py "$(GOWN)"
	$(PYTHON) tests/platform/record_layouts.py "$(GOWN)"
	$(PYTHON) tests/platform/callback_widths.py "$(GOWN)"
bounds: build
	$(PYTHON) tests/bounds.py "$(GOWN)"
memory: build
	$(PYTHON) tests/memory.py "$(GOWN)"
	$(PYTHON) tests/result_cleanup.py "$(GOWN)"
api: build
	$(PYTHON) tests/api.py "$(GOWN)"
	$(PYTHON) tests/json_integers.py "$(GOWN)"
	$(PYTHON) tests/atoi.py "$(GOWN)"
	$(PYTHON) tests/json_objects.py "$(GOWN)"
	$(PYTHON) tests/files.py "$(GOWN)"
sanitize: build
	$(PYTHON) tests/sanitize.py "$(GOWN)"
fuzz:
	$(PYTHON) tests/fuzz/run.py
bench: build
	$(PYTHON) tests/bench/run.py "$(GOWN)"
embedded: build
	$(PYTHON) tests/platform/embedded.py "$(GOWN)"
verify: test smoke bounds memory api contracts lint
