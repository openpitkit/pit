# Copyright The Pit Project Owners. All rights reserved.
# SPDX-License-Identifier: Apache-2.0
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#     http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Please see https://openpit.dev and the OWNERS file for details.

# Workspace build and test shortcuts.

# Parallel recipes need the dependency waiting of just 1.47.1, and [macos] on an
# assignment needs 1.56.0.
set minimum-version := '1.56.0'
set windows-shell := ["cmd.exe", "/c"]
set dotenv-load
set dotenv-path := ".github/ci-versions.env"

repo_dir := justfile_directory()
venv_dir := env_var_or_default("PIT_VIRTUAL_ENV", repo_dir / ".venv")
venv_bin := if os_family() == "windows" { venv_dir / "Scripts" } else { venv_dir / "bin" }
default_python_path := if os_family() == "windows" { venv_bin / "python.exe" } else { venv_bin / "python" }
node_dir := env_var_or_default("PIT_NODE_DIR", repo_dir / "target" / "node")
node_bin_dir := if os_family() == "windows" { node_dir } else { node_dir / "bin" }
cargo_about_dir := repo_dir / "target" / "cargo-about"
path_separator := if os_family() == "windows" { ";" } else { ":" }
python_path := env_var_or_default("PYTHON_PATH", default_python_path)
semgrep_path := if os_family() == "windows" { venv_bin / "semgrep.exe" } else { venv_bin / "semgrep" }
# The Python binding built from this checkout lives in an environment of its
# own, apart from the tools above: an environment holding only tools can then
# be shared between checkouts without any of them importing another's binding.
binding_venv_dir := repo_dir / "target" / "python"
binding_python_path := if os_family() == "windows" { binding_venv_dir / "Scripts" / "python.exe" } else { binding_venv_dir / "bin" / "python" }
bootstrap_python := env_var_or_default("PIT_BOOTSTRAP_PYTHON", if os_family() == "windows" { "python" } else { "python3" })
windows_target := env_var_or_default("PIT_WINDOWS_TARGET", "x86_64-pc-windows-msvc")
just_helper := "scripts/just_helpers.py"
python_config := "bindings/python/pyproject.toml"
# `maturin develop` installs into the environment VIRTUAL_ENV names.
export VIRTUAL_ENV := binding_venv_dir
export PYO3_PYTHON := python_path
export PIT_WINDOWS_TARGET := windows_target
export PATH := node_bin_dir + path_separator + venv_bin + path_separator + (cargo_about_dir / "bin") + path_separator + env_var("PATH")
export PIP_CACHE_DIR := env_var_or_default("PIP_CACHE_DIR", repo_dir / "target/pip-cache")
export PIP_DISABLE_PIP_VERSION_CHECK := env_var_or_default("PIP_DISABLE_PIP_VERSION_CHECK", "1")
export GOCACHE := env_var_or_default("GOCACHE", repo_dir / "target/go-cache")
export GOTOOLCHAIN := "go" + env_var("CI_GO")
# Use Apple's SDK selection for cgo on macOS; explicit compiler choices win.
[macos]
export CC := env_var_or_default("CC", "/usr/bin/clang")
[macos]
export CXX := env_var_or_default("CXX", "/usr/bin/clang++")
export GOLANGCI_LINT_CACHE := env_var_or_default("GOLANGCI_LINT_CACHE", repo_dir / "target/golangci-lint-cache")
# Cap cargo build parallelism (default would use all 14 cores) to leave headroom
# for language servers and concurrent sessions and avoid peak-memory link storms.
export CARGO_BUILD_JOBS := env_var_or_default("CARGO_BUILD_JOBS", "8")

# Create/update the local Python environment used by just recipes.
[unix]
_ensure-python-env:
    test -x "{{ python_path }}" || {{ bootstrap_python }} -m venv "{{ venv_dir }}"
    "{{ python_path }}" -m pip install -r requirements.txt
[windows]
_ensure-python-env:
    {{ bootstrap_python }} {{ just_helper }} ensure-python-env "{{ venv_dir }}" "{{ python_path }}" requirements.txt

# Create/update the environment the Python binding is built into and its tests
# and examples run in.
[unix]
_ensure-python-binding-env: _ensure-python-env
    test -x "{{ binding_python_path }}" || "{{ python_path }}" -m venv "{{ binding_venv_dir }}"
    "{{ binding_python_path }}" -m pip install -r bindings/python/requirements.txt
[windows]
_ensure-python-binding-env: _ensure-python-env
    {{ python_path }} {{ just_helper }} ensure-python-env "{{ binding_venv_dir }}" "{{ binding_python_path }}" bindings/python/requirements.txt

# Install or update the project-local Node.js runtime pinned by CI_NODE.
ensure-node:
    {{ bootstrap_python }} {{ just_helper }} ensure-node "{{ node_dir }}"

# Remove Rust build artifacts under target/, keeping the Go, pip, node and
# rust-analyzer caches that also live there. `cargo clean` would delete those
# caches too and force needless rebuilds.
clean:
    {{ bootstrap_python }} {{ just_helper }} clean

# Provision the full build toolchain (one-shot, idempotent).
[unix]
install: ensure-node
    #!/usr/bin/env bash
    set -euo pipefail

    # This installs a lot: the wasm32 Rust target, wasm-bindgen-cli,
    # cargo-about, JS dev dependencies, and the Python dev install. If you only
    # build some components, read this recipe and run just the parts you need
    # instead.

    # 1. wasm32 Rust target for the JS/WASM binding.
    if rustup target list --installed | grep -qx wasm32-unknown-unknown; then
      echo "wasm32-unknown-unknown: already installed"
    else
      echo "wasm32-unknown-unknown: installing"
      rustup target add wasm32-unknown-unknown
    fi

    # 2. wasm-bindgen-cli at the exact version the crate resolved to. Derive
    # it dynamically (cargo metadata, with a Cargo.lock fallback) so it always
    # matches the `wasm-bindgen` pin in bindings/js/Cargo.toml.
    WB_VERSION="$(
      cargo metadata --format-version 1 2>/dev/null \
        | jq -r '.packages[] | select(.name == "wasm-bindgen") | .version' \
        | head -n1
    )"
    if [[ -z "${WB_VERSION}" ]]; then
      WB_VERSION="$(
        awk '/^name = "wasm-bindgen"$/ { f = 1; next }
             f && /^version = / { gsub(/[",]/, "", $3); print $3; exit }' \
          Cargo.lock
      )"
    fi
    if [[ -z "${WB_VERSION}" ]]; then
      echo "error: could not resolve the wasm-bindgen version" >&2
      exit 1
    fi
    if command -v wasm-bindgen >/dev/null 2>&1 \
      && [[ "$(wasm-bindgen --version | awk '{print $2}')" == "${WB_VERSION}" ]]; then
      echo "wasm-bindgen-cli ${WB_VERSION}: already installed"
    else
      echo "wasm-bindgen-cli ${WB_VERSION}: installing"
      # Prefer the fast prebuilt path; fall back to a source build.
      cargo binstall -y "wasm-bindgen-cli@${WB_VERSION}" \
        || cargo install wasm-bindgen-cli --version "${WB_VERSION}" --locked
    fi

    # 3. cargo-about at the version CI pins, for gen-third-party-licenses. It
    # stays project-local in target/cargo-about, which the recipes' PATH covers.
    CA_VERSION="$(sed -n 's/^CI_CARGO_ABOUT=//p' .github/ci-versions.env)"
    if [[ -z "${CA_VERSION}" ]]; then
      echo "error: CI_CARGO_ABOUT is missing from .github/ci-versions.env" >&2
      exit 1
    fi
    CA_INSTALLED="$(cargo about --version 2>/dev/null || true)"
    if [[ "${CA_INSTALLED##* }" == "${CA_VERSION}" ]]; then
      echo "cargo-about ${CA_VERSION}: already installed"
    else
      echo "cargo-about ${CA_VERSION}: installing"
      # The binary sits behind the `cli` feature: without it cargo install
      # exits 0 and installs nothing.
      cargo install cargo-about --version "${CA_VERSION}" --locked --features cli \
        --root "{{ cargo_about_dir }}"
      CA_INSTALLED="$(cargo about --version 2>/dev/null || true)"
      if [[ "${CA_INSTALLED##* }" != "${CA_VERSION}" ]]; then
        echo "error: cargo-about ${CA_VERSION} is not on PATH after install" >&2
        exit 1
      fi
    fi

    # 4. JS dev dependencies. Prefer a reproducible install from the committed
    # lockfile, falling back to a plain install when it is absent.
    echo "bindings/js: installing JS dev dependencies"
    if [[ -f bindings/js/package-lock.json ]]; then
      ( cd bindings/js && npm ci --no-audit --no-fund )
    else
      ( cd bindings/js && npm install --no-audit --no-fund )
    fi
    echo "examples/js: installing JS example dependencies"
    ( cd examples/js && npm ci --no-audit --no-fund )

    # 5. Python dev install (reuses the existing debug recipe).
    just python-develop-debug

    # 6. wasm-opt (binaryen) is optional: it only enables the release -O4 pass
    # and is not a cargo tool. Never fail the recipe when it is missing.
    if command -v wasm-opt >/dev/null 2>&1; then
      echo "wasm-opt: already installed"
    else
      echo "wasm-opt: optional, not found (enables release -O4)."
      echo "  install with: brew install binaryen  # or: apt-get install binaryen"
    fi

# Provisioning JS/WASM tooling is Unix-only for now.
[windows]
install:
    @echo just install is Unix-only; install JS/WASM tooling manually and run just python-develop-debug
    exit /b 1

# Rust build (debug).
[unix]
build-debug: _ensure-python-env
    cargo build --workspace
[windows]
build-debug: _ensure-python-env
    cargo build --workspace --target {{ windows_target }}

# Rust build (release).
[unix]
build-release: _ensure-python-env
    cargo build --workspace --release
[windows]
build-release: _ensure-python-env
    cargo build --workspace --release --target {{ windows_target }}

# The wasm32 target and wasm-bindgen-cli come from `just install`.

# Build the JS package using the already installed local toolchain/dependencies.
build-js: ensure-node
    cd bindings/js && npm run build

# Build Go against the debug FFI runtime.
build-go-debug:
    just _go-in debug bindings/go go build

# Build Go against the release FFI runtime.
build-go-release:
    just _go-in release bindings/go go build

# Format, generate, lint, test, and run examples in debug mode.
check-debug: _ensure-python-env fmt-all gen-all check-dry-debug

# Format, generate, lint, test, and run examples in release mode.
check-release: _ensure-python-env fmt-all gen-all check-dry-release

# Format, generate, lint, test, and run examples in debug and release modes.
check-full: _ensure-python-env fmt-all gen-all check-dry-full

# Lint, test, and run examples in debug mode (non-mutating).
check-dry-debug: lint-all test-all-debug run-examples-debug

# Lint, test, and run examples in release mode (non-mutating).
check-dry-release: lint-all test-all-release run-examples-release

# Lint, test, and run examples in debug and release modes (non-mutating).
check-dry-full: lint-all test-all-full run-examples-debug run-examples-release

# Format, generate, lint, and test Rust in debug mode.
check-rust-debug: _ensure-python-env fmt-rust gen-api-c check-rust-dry-debug

# Format, generate, lint, and test Rust in release mode.
check-rust-release: _ensure-python-env fmt-rust gen-api-c check-rust-dry-release

# Format, generate, lint, and test Rust in debug and release modes.
check-rust-full: _ensure-python-env fmt-rust gen-api-c check-rust-dry-full

# Lint and test Rust in debug mode (non-mutating).
[parallel]
check-rust-dry-debug: lint-rust test-rust-debug

# Lint and test Rust in release mode (non-mutating).
[parallel]
check-rust-dry-release: lint-rust test-rust-release

# Lint and test Rust in debug and release modes (non-mutating).
check-rust-dry-full: lint-rust test-rust-full

# Format, generate, lint, and test Go in debug mode.
check-go-debug: _ensure-python-env fmt-go gen-api-c check-go-dry-debug

# Format, generate, lint, and test Go in release mode.
check-go-release: _ensure-python-env fmt-go gen-api-c check-go-dry-release

# Format, generate, lint, and test Go in debug and release modes.
check-go-full: _ensure-python-env fmt-go gen-api-c check-go-dry-full

# Lint and test Go in debug mode (non-mutating).
check-go-dry-debug: lint-go test-go-debug test-go-race

# Lint and test Go in release mode (non-mutating).
check-go-dry-release: lint-go test-go-release

# Lint and test Go in debug and release modes (non-mutating).
check-go-dry-full: lint-go test-go-full

# Format, generate, lint, and test Python in debug mode.
check-python-debug: _ensure-python-env fmt-python gen-api-c check-python-dry-debug

# Format, generate, lint, and test Python in release mode.
check-python-release: _ensure-python-env fmt-python gen-api-c check-python-dry-release

# Format, generate, lint, and test Python in debug and release modes.
check-python-full: _ensure-python-env fmt-python gen-api-c check-python-dry-full

# Lint and test Python in debug mode (non-mutating).
[parallel]
[unix]
check-python-dry-debug: lint-python test-python-debug test-python-scripts
    cargo nextest run -p openpit-python --locked --status-level fail --final-status-level fail
[parallel]
[windows]
check-python-dry-debug: lint-python test-python-debug test-python-scripts
    cargo nextest run -p openpit-python --target {{ windows_target }} --locked --status-level fail --final-status-level fail

# Lint and test Python in release mode (non-mutating).
[parallel]
[unix]
check-python-dry-release: lint-python test-python-release test-python-scripts
    cargo nextest run --release -p openpit-python --locked --status-level fail --final-status-level fail
[parallel]
[windows]
check-python-dry-release: lint-python test-python-release test-python-scripts
    cargo nextest run --release -p openpit-python --target {{ windows_target }} --locked --status-level fail --final-status-level fail

# Lint and test Python in debug and release modes (non-mutating).
[unix]
check-python-dry-full: lint-python test-python-full test-python-scripts
    cargo nextest run -p openpit-python --locked --status-level fail --final-status-level fail
    cargo nextest run --release -p openpit-python --locked --status-level fail --final-status-level fail
[windows]
check-python-dry-full: lint-python test-python-full test-python-scripts
    cargo nextest run -p openpit-python --target {{ windows_target }} --locked --status-level fail --final-status-level fail
    cargo nextest run --release -p openpit-python --target {{ windows_target }} --locked --status-level fail --final-status-level fail

# Format, lint, and test C++ in debug mode.
check-cpp-debug: _ensure-python-env fmt-cpp check-cpp-dry-debug

# Format, lint, and test C++ in release mode.
check-cpp-release: _ensure-python-env fmt-cpp check-cpp-dry-release

# Format, lint, and test C++ in debug and release modes.
check-cpp-full: _ensure-python-env fmt-cpp check-cpp-dry-full

# Lint and test C++ in debug mode (non-mutating).
check-cpp-dry-debug: lint-cpp test-cpp-debug test-examples-cpp-debug

# Lint and test C++ in release mode (non-mutating).
check-cpp-dry-release: lint-cpp test-cpp-release test-examples-cpp-release

# Lint and test C++ in debug and release modes (non-mutating).
check-cpp-dry-full: lint-cpp test-cpp-full test-examples-cpp-full

# Run all examples in debug mode.
run-examples-debug: run-examples-go-debug run-examples-python-debug run-examples-cpp-debug run-examples-js

# Run all examples in release mode.
run-examples-release: run-examples-go-release run-examples-python-release run-examples-cpp-release run-examples-js

# Lint all.
[parallel]
lint-all: lint-rust lint-python lint-go lint-cpp lint-js check-semgrep lint-md

# Lint Rust.
[unix]
lint-rust: _ensure-python-env
    cargo fmt --all -- --check --quiet
    cargo clippy --workspace --all-targets --no-default-features --locked -q -- -D warnings
    cargo clippy -p openpit --all-targets --all-features --locked -q -- -D warnings
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked -q
[windows]
lint-rust: _ensure-python-env
    cargo fmt --all -- --check --quiet
    cargo clippy --workspace --exclude openpit-python --all-targets --no-default-features --locked -q -- -D warnings
    cargo clippy -p openpit --all-targets --all-features --locked -q -- -D warnings
    {{ python_path }} {{ just_helper }} cargo-doc-warnings

# Lint Python.
lint-python: _ensure-python-env
    {{ python_path }} -m ruff check --config {{ python_config }} --quiet .
    {{ python_path }} -m black --config {{ python_config }} . --check --quiet

# Check the CI version pin; --check-updates also reports the latest stable release.
check-golangci-lint *args:
    {{ bootstrap_python }} {{ just_helper }} check-golangci-lint {{ args }}

# Lint Go.
[unix]
lint-go: check-golangci-lint
    cd bindings/go && gofmt -l . | (! grep .)
    cd bindings/go && go vet -all ./... > /dev/null
    cd bindings/go && golangci-lint run --timeout=5m ./...
    gofmt -l examples/go | (! grep .)
    {{ bootstrap_python }} {{ just_helper }} go-examples debug go vet -all ./...
    {{ bootstrap_python }} {{ just_helper }} go-examples debug golangci-lint run --timeout=5m ./...
[windows]
lint-go: check-golangci-lint _ensure-python-env
    {{ python_path }} {{ just_helper }} check-gofmt bindings/go
    {{ python_path }} {{ just_helper }} go-in debug bindings/go go vet -all ./...
    {{ python_path }} {{ just_helper }} go-in debug bindings/go golangci-lint run --timeout=5m ./...
    {{ python_path }} {{ just_helper }} check-gofmt examples/go
    {{ python_path }} {{ just_helper }} go-examples debug go vet -all ./...
    {{ python_path }} {{ just_helper }} go-examples debug golangci-lint run --timeout=5m ./...

# Run the invariant rule set (checks/semgrep) over the whole repository.
check-semgrep: _ensure-python-env
    {{ semgrep_path }} scan --config checks/semgrep --error --quiet --metrics=off --disable-version-check .
    {{ semgrep_path }} --test --config checks/semgrep/ci-versions.yml --metrics=off --disable-version-check checks/semgrep/tests/ci-versions.test.yml
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-rust.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-rust.rs
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-rust.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-rust.py
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-go.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-go.go
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-cpp.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-cpp.cpp
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-python.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-python.rs
    {{ semgrep_path }} --test --config checks/semgrep/financial-types-python.yml --metrics=off --disable-version-check checks/semgrep/tests/financial-types-python.pyi
    {{ semgrep_path }} --test --config checks/semgrep/fallbacks-rust.yml --metrics=off --disable-version-check checks/semgrep/tests/fallbacks-rust.rs
    {{ semgrep_path }} --test --config checks/semgrep/errors-go.yml --metrics=off --disable-version-check checks/semgrep/tests/errors-go.go
    {{ semgrep_path }} --test --config checks/semgrep/js-binding-arguments.yml --metrics=off --disable-version-check checks/semgrep/tests/js-binding-arguments.rs
    {{ semgrep_path }} --test --config checks/semgrep/async-exceptions-cpp.yml --metrics=off --disable-version-check checks/semgrep/tests/async-exceptions-cpp.cpp
    {{ semgrep_path }} --test --config checks/semgrep/resolve-once-rust.yml --metrics=off --disable-version-check checks/semgrep/tests/resolve-once-rust.rs
    {{ semgrep_path }} --test --config checks/semgrep/unknown-keys-js.yml --metrics=off --disable-version-check checks/semgrep/tests/unknown-keys-js.rs
    {{ semgrep_path }} --test --config checks/semgrep/naming.yml --metrics=off --disable-version-check checks/semgrep/tests/naming.rs
    {{ semgrep_path }} --test --config checks/semgrep/naming.yml --metrics=off --disable-version-check checks/semgrep/tests/naming.go
    {{ semgrep_path }} --test --config checks/semgrep/naming.yml --metrics=off --disable-version-check checks/semgrep/tests/naming.cpp
    {{ semgrep_path }} --test --config checks/semgrep/naming.yml --metrics=off --disable-version-check checks/semgrep/tests/naming.ts
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.rs
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.go
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.cpp
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.c
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.js
    {{ semgrep_path }} --test --config checks/semgrep/text-style.yml --metrics=off --disable-version-check checks/semgrep/tests/comment-width.ts
    {{ semgrep_path }} --test --config checks/semgrep/wall-clock-bounds.yml --metrics=off --disable-version-check checks/semgrep/tests/wall-clock-bounds.py
    {{ semgrep_path }} --test --config checks/semgrep/wall-clock-bounds.yml --metrics=off --disable-version-check checks/semgrep/tests/wall-clock-bounds.cpp
    {{ semgrep_path }} --test --config checks/semgrep/wall-clock-bounds.yml --metrics=off --disable-version-check checks/semgrep/tests/wall-clock-bounds.go
    {{ semgrep_path }} --test --config checks/semgrep/wall-clock-bounds.yml --metrics=off --disable-version-check checks/semgrep/tests/wall-clock-bounds.rs

# Lint JS (type-check, eslint, prettier --check).
lint-js: build-js
    cd bindings/js && npm run typecheck
    cd bindings/js && npm run lint
    cd bindings/js && npm run format:check

# Check Markdown formatting, prose wrapped at 80 columns (prettier --check).
lint-md: ensure-node
    {{ bootstrap_python }} {{ just_helper }} md-format --check

# Run all tests in debug mode.
[parallel]
test-all-debug: test-rust-debug test-python-debug test-python-scripts test-go-debug-suite test-c-examples test-cpp-debug test-examples-cpp-debug test-js-debug

# Run all tests in release mode.
[parallel]
test-all-release: test-rust-release test-python-release test-python-scripts test-go-release test-c-examples test-cpp-release test-examples-cpp-release test-js

# Run all tests in debug and release modes.
[parallel]
test-all-full: test-rust-full test-python-full test-python-scripts test-go-full test-c-examples test-cpp-full test-examples-cpp-full test-js

# Rust tests (debug).
[unix]
test-rust-debug:
    #!/usr/bin/env bash
    set -euo pipefail
    _run_nextest() {
        if ! cargo nextest "$@"; then
            if ! command -v cargo-nextest &>/dev/null; then
                printf '\n\033[31m  error: cargo-nextest is required to run Rust tests.\033[0m\n'
                printf '\033[33m  install: brew install cargo-nextest\033[0m\n\n'
            fi
            exit 1
        fi
    }
    _run_nextest run --workspace --exclude openpit-python --locked --status-level fail --final-status-level fail
    _run_nextest run -p openpit --all-features --locked --status-level fail --final-status-level fail
    # nextest does not run doctests; cover them via cargo test.
    cargo test --workspace --exclude openpit-ffi --exclude openpit-python --doc --locked
    cargo test -p openpit --all-features --doc --locked
[windows]
test-rust-debug: _ensure-python-env
    {{ python_path }} {{ just_helper }} test-rust debug

# Rust tests (release).
[unix]
test-rust-release:
    #!/usr/bin/env bash
    set -euo pipefail
    _run_nextest() {
        if ! cargo nextest "$@"; then
            if ! command -v cargo-nextest &>/dev/null; then
                printf '\n\033[31m  error: cargo-nextest is required to run Rust tests.\033[0m\n'
                printf '\033[33m  install: brew install cargo-nextest\033[0m\n\n'
            fi
            exit 1
        fi
    }
    _run_nextest run --release --workspace --exclude openpit-python --locked --status-level fail --final-status-level fail
    _run_nextest run --release -p openpit --all-features --locked --status-level fail --final-status-level fail
    # nextest does not run doctests; cover them via cargo test.
    cargo test --release --workspace --exclude openpit-ffi --exclude openpit-python --doc --locked
    cargo test --release -p openpit --all-features --doc --locked
[windows]
test-rust-release: _ensure-python-env
    {{ python_path }} {{ just_helper }} test-rust release

# Rust tests (debug and release).
test-rust-full: test-rust-debug test-rust-release

# Rust tests with actionable coverage summary.
test-rust-cov: _ensure-python-env
    {{ python_path }} {{ just_helper }} mkdir target/llvm-cov
    cargo llvm-cov test --workspace --exclude openpit-python --all-features --json --output-path target/llvm-cov/workspace.json
    {{ python_path }} scripts/summarize_llvm_cov.py target/llvm-cov/workspace.json --output target/llvm-cov/workspace-summary.json --text

# Raw cargo-llvm-cov console report.
test-rust-cov-raw:
    cargo llvm-cov --workspace --exclude openpit-python --all-features

# Run docker-based release e2e checks against published artifacts.
[unix]
test-release-e2e version:
    ./e2e/run.sh {{ version }}
[windows]
test-release-e2e version:
    powershell -NoProfile -ExecutionPolicy Bypass -File e2e/run-windows.ps1 {{ version }}

# Shared pytest runner helper for the binding's tests and examples.
[unix]
_pytest args: _ensure-python-binding-env
    # shellcheck disable=SC1083
    {{ binding_python_path }} -m pytest -q --no-header -c {{ python_config }} {{ args }}
[windows]
_pytest args: _ensure-python-binding-env
    {{ binding_python_path }} -m pytest -q --no-header -c {{ python_config }} {{ args }}

# Full Python test suite (debug).
[unix]
test-python-debug: python-develop-debug
    #!/usr/bin/env bash
    set -euo pipefail
    just _pytest bindings/python/tests
    for d in examples/python/*/; do
      [ -f "${d}main.py" ] || continue
      if [[ -f "${d}requirements.txt" ]]; then
        {{ binding_python_path }} -m pip install -r "${d}requirements.txt"
      fi
      just _pytest "$d"
    done
[windows]
test-python-debug: python-develop-debug
    {{ binding_python_path }} {{ just_helper }} test-python

# Full Python test suite (release).
[unix]
test-python-release: python-develop-release
    #!/usr/bin/env bash
    set -euo pipefail
    just _pytest bindings/python/tests
    for d in examples/python/*/; do
      [ -f "${d}main.py" ] || continue
      if [[ -f "${d}requirements.txt" ]]; then
        {{ binding_python_path }} -m pip install -r "${d}requirements.txt"
      fi
      just _pytest "$d"
    done
[windows]
test-python-release: python-develop-release
    {{ binding_python_path }} {{ just_helper }} test-python

# Full Python test suite (debug and release).
test-python-full: test-python-debug test-python-release

# Python unit tests only (debug).
test-python-unit-debug: python-develop-debug
    just _pytest bindings/python/tests/unit

# Python unit tests only (release).
test-python-unit-release: python-develop-release
    just _pytest bindings/python/tests/unit

# Python unit tests only (debug and release).
test-python-unit-full: test-python-unit-debug test-python-unit-release

# Python integration test only (debug).
test-python-integration-debug: python-develop-debug
    just _pytest bindings/python/tests/integration

# Python integration test only (release).
test-python-integration-release: python-develop-release
    just _pytest bindings/python/tests/integration

# Python integration test only (debug and release).
test-python-integration-full: test-python-integration-debug test-python-integration-release

# Host-side tests for the Python build scripts under scripts/. They exercise
# the generators only, so they run with the tools, not the built binding.
test-python-scripts: _ensure-python-env
    {{ python_path }} -m pytest -q --no-header -c {{ python_config }} scripts/tests

# Test release-note validation and publication without publishing artifacts.
test-release-notes:
    {{ python_path }} -m pytest -q --no-header -c {{ python_config }} scripts/tests/test_release_notes.py

# Run a workspace Python example from examples/python against local sources (debug).
run-examples-python-debug: python-develop-debug
    {{ binding_python_path }} examples/python/rate_pnl_killswitch/main.py
    {{ binding_python_path }} examples/python/spot_funds/main.py
    just run-examples-python-table-debug examples/tables/spot/coverage.md

# Run a workspace Python example from examples/python against local sources (release).
run-examples-python-release: python-develop-release
    {{ binding_python_path }} examples/python/rate_pnl_killswitch/main.py
    {{ binding_python_path }} examples/python/spot_funds/main.py
    just run-examples-python-table-release examples/tables/spot/coverage.md

# Run a spot-policy scenario table through the Python spot_table example (debug).
[unix]
run-examples-python-table-debug test_file="examples/tables/spot/coverage.md": python-develop-debug
    {{ binding_python_path }} examples/python/spot_table/main.py --table $(pwd)/{{ test_file }}
[windows]
run-examples-python-table-debug test_file="examples/tables/spot/coverage.md": python-develop-debug
    {{ binding_python_path }} {{ just_helper }} run-python-spot-table "{{ test_file }}"

# Run a spot-policy scenario table through the Python spot_table example (release).
[unix]
run-examples-python-table-release test_file="examples/tables/spot/coverage.md": python-develop-release
    {{ binding_python_path }} examples/python/spot_table/main.py --table $(pwd)/{{ test_file }}
[windows]
run-examples-python-table-release test_file="examples/tables/spot/coverage.md": python-develop-release
    {{ binding_python_path }} {{ just_helper }} run-python-spot-table "{{ test_file }}"

# Repeat-run a scenario table through the Python example for `dur` (debug).
[unix]
run-examples-python-table-repeat-debug test_file="examples/tables/spot/coverage.md" dur="3m": python-develop-debug
    {{ binding_python_path }} examples/python/spot_table/main.py --table $(pwd)/{{ test_file }} --min-duration {{ dur }}
[windows]
run-examples-python-table-repeat-debug test_file="examples/tables/spot/coverage.md" dur="3m": python-develop-debug
    {{ binding_python_path }} {{ just_helper }} run-python-spot-table "{{ test_file }}" --min-duration "{{ dur }}"

# Repeat-run a scenario table through the Python example for `dur` (release).
[unix]
run-examples-python-table-repeat-release test_file="examples/tables/spot/coverage.md" dur="3m": python-develop-release
    {{ binding_python_path }} examples/python/spot_table/main.py --table $(pwd)/{{ test_file }} --min-duration {{ dur }}
[windows]
run-examples-python-table-repeat-release test_file="examples/tables/spot/coverage.md" dur="3m": python-develop-release
    {{ binding_python_path }} {{ just_helper }} run-python-spot-table "{{ test_file }}" --min-duration "{{ dur }}"

# Full Go test suite (debug).
test-go-debug: (_go-in "debug" "bindings/go" "go test ./...") (_go-examples "debug" "go test ./...")

# Full Go debug test suite including race instrumentation.
test-go-debug-suite: test-go-debug test-go-race

# Full Go test suite (release runtime).
test-go-release: (_go-in "release" "bindings/go" "go test ./...") (_go-examples "release" "go test ./...")

# Full Go test suite (debug and release runtime, plus race instrumentation).
test-go-full: test-go-debug test-go-release test-go-race

# Full JS suite: package Node/browser tests and the Node examples.
test-js-debug: build-js
    cd bindings/js && npm test
    cd examples/js && npm test

# Convenience alias for the single supported JS/WASM test mode.
test-js: test-js-debug

# Run the workspace JS examples from examples/js against the local build.
run-examples-js-debug: build-js
    cd examples/js && node --import tsx rate_pnl_killswitch/main.ts
    cd examples/js && node --import tsx spot_funds/main.ts
    just run-examples-js-table-debug

# Mode-neutral alias: WASM has one build/runtime mode for all aggregate checks.
run-examples-js: run-examples-js-debug

# Run a spot-policy scenario table through the JS spot_table example.
[unix]
run-examples-js-table-debug test_file="examples/tables/spot/coverage.md": build-js
    table="$(pwd)/{{ test_file }}" && cd examples/js && node --import tsx spot_table/main.ts --table "$table"
[windows]
run-examples-js-table-debug test_file="examples/tables/spot/coverage.md": build-js
    cd examples/js && node --import tsx spot_table/main.ts --table "{{ repo_dir }}/{{ test_file }}"

# Mode-neutral table-runner alias used by the public example READMEs.
run-examples-js-table test_file="examples/tables/spot/coverage.md":
    just run-examples-js-table-debug "{{ test_file }}"

# Lint and test JS (non-mutating).
check-js-dry-debug: lint-js test-js-debug

# Convenience alias for the single supported JS/WASM check mode.
check-js: check-js-dry-debug

# Go race test suite. Race instrumentation is debug-only.
[unix]
test-go-race: (_go-in "debug" "bindings/go" "go test -race ./...") (_go-examples "debug" "go test -race ./...")
[windows]
test-go-race:
    @echo Skipping Go race tests on Windows: Go ThreadSanitizer is not compatible with the LLVM/MSVC CGo toolchain.

# Go tests with actionable coverage summary. Coverage is instrumentation-only.
[unix]
test-go-cov:
    just _go debug go test -coverprofile=coverage.out -coverpkg=./... ./...
    cd bindings/go && go tool cover -func=coverage.out | grep -v '100.0%'
[windows]
test-go-cov: (_go-in "debug" "bindings/go" "go test -coverprofile=coverage.out -coverpkg=./... ./...")
    {{ python_path }} {{ just_helper }} go-cover-summary

# Run workspace Go examples from examples/go against local sources (debug).
run-examples-go-debug:
    just _go-in debug examples/go/rate_pnl_killswitch go run .
    just _go-in debug examples/go/spot_funds go run .
    just run-examples-go-table-debug

# Run workspace Go examples from examples/go against local sources (release runtime).
run-examples-go-release:
    just _go-in release examples/go/rate_pnl_killswitch go run .
    just _go-in release examples/go/spot_funds go run .
    just run-examples-go-table-release

# Run a spot-policy scenario table through the spot_table example (debug).
[unix]
run-examples-go-table-debug test_file="examples/tables/spot/coverage.md":
    just _go-in debug examples/go/spot_table go run . -table $(pwd)/{{ test_file }}
[windows]
run-examples-go-table-debug test_file="examples/tables/spot/coverage.md": (_build-ffi "debug")
    just _go-embed-runtime debug
    {{ python_path }} {{ just_helper }} go-in debug "examples/go/spot_table" go run . -table "%CD%\{{ test_file }}"

# Run a spot-policy scenario table through the spot_table example (release).
[unix]
run-examples-go-table-release test_file="examples/tables/spot/coverage.md":
    just _go-in release examples/go/spot_table go run . -table $(pwd)/{{ test_file }}
[windows]
run-examples-go-table-release test_file="examples/tables/spot/coverage.md": (_build-ffi "release")
    just _go-embed-runtime release
    {{ python_path }} {{ just_helper }} go-in release "examples/go/spot_table" go run . -table "%CD%\{{ test_file }}"

# Repeat-run a scenario table for `dur` (debug).
[unix]
run-examples-go-table-repeat-debug test_file="examples/tables/spot/coverage.md" dur="3m":
    just _go-in debug examples/go/spot_table go run . -table $(pwd)/{{ test_file }} -min-duration {{ dur }}
[windows]
run-examples-go-table-repeat-debug test_file="examples/tables/spot/coverage.md" dur="3m": (_build-ffi "debug")
    just _go-embed-runtime debug
    {{ python_path }} {{ just_helper }} go-in debug "examples/go/spot_table" go run . -table "%CD%\{{ test_file }}" -min-duration {{ dur }}

# Repeat-run a scenario table for `dur` (release).
[unix]
run-examples-go-table-repeat-release test_file="examples/tables/spot/coverage.md" dur="3m":
    just _go-in release examples/go/spot_table go run . -table $(pwd)/{{ test_file }} -min-duration {{ dur }}
[windows]
run-examples-go-table-repeat-release test_file="examples/tables/spot/coverage.md" dur="3m": (_build-ffi "release")
    just _go-embed-runtime release
    {{ python_path }} {{ just_helper }} go-in release "examples/go/spot_table" go run . -table "%CD%\{{ test_file }}" -min-duration {{ dur }}

# Compile C examples embedded in public README files.
[unix]
test-c-examples:
    awk 'BEGIN { in_block = 0; first_block = 1 } /^```c$/ { in_block = 1; if (!first_block) print ""; first_block = 0; next } /^```$/ && in_block { in_block = 0; next } in_block { print }' bindings/c/README.md > /tmp/openpit_readme_example.c
    cc -std=c11 -fsyntax-only -I bindings/c /tmp/openpit_readme_example.c
[windows]
test-c-examples: _ensure-python-env
    {{ python_path }} {{ just_helper }} compile-c-readme-examples

# Configure and build the C++ binding against the debug FFI runtime.
build-cpp-debug: (_build-cpp "debug")

# Configure and build the C++ binding against the release FFI runtime.
build-cpp-release: (_build-cpp "release")

# Configure and build the C++ examples against the debug FFI runtime.
build-examples-cpp-debug: (_build-examples-cpp "debug")

# Configure and build the C++ examples against the release FFI runtime.
build-examples-cpp-release: (_build-examples-cpp "release")

# Run the C++ binding tests via ctest (debug).
[unix]
test-cpp-debug: build-cpp-debug
    ctest --test-dir bindings/cpp/build-debug --output-on-failure
[windows]
test-cpp-debug: build-cpp-debug
    {{ python_path }} {{ just_helper }} ctest bindings/cpp/build-debug debug

# Run the C++ binding tests via ctest (release).
[unix]
test-cpp-release: build-cpp-release
    ctest --test-dir bindings/cpp/build-release --output-on-failure --build-config Release
[windows]
test-cpp-release: build-cpp-release
    {{ python_path }} {{ just_helper }} ctest bindings/cpp/build-release release

# Run the C++ binding tests via ctest (debug and release).
test-cpp-full: test-cpp-debug test-cpp-release

# Run the C++ examples end-to-end against local sources (debug).
[unix]
run-examples-cpp-debug: build-examples-cpp-debug
    ./examples/cpp/build-debug/rate_pnl_killswitch/rate_pnl_killswitch
    ./examples/cpp/build-debug/spot_funds/spot_funds
    just run-examples-cpp-table-debug
[windows]
run-examples-cpp-debug: build-examples-cpp-debug
    {{ python_path }} {{ just_helper }} run-cpp debug rate_pnl_killswitch
    {{ python_path }} {{ just_helper }} run-cpp debug spot_funds
    just run-examples-cpp-table-debug

# Run the C++ examples end-to-end against local sources (release).
[unix]
run-examples-cpp-release: build-examples-cpp-release
    ./examples/cpp/build-release/rate_pnl_killswitch/rate_pnl_killswitch
    ./examples/cpp/build-release/spot_funds/spot_funds
    just run-examples-cpp-table-release
[windows]
run-examples-cpp-release: build-examples-cpp-release
    {{ python_path }} {{ just_helper }} run-cpp release rate_pnl_killswitch
    {{ python_path }} {{ just_helper }} run-cpp release spot_funds
    just run-examples-cpp-table-release

# Run a spot-policy scenario table through the C++ spot_table example (debug).
[unix]
run-examples-cpp-table-debug test_file="examples/tables/spot/coverage.md": build-examples-cpp-debug
    ./examples/cpp/build-debug/spot_table/spot_table --table "$(pwd)/{{ test_file }}"
[windows]
run-examples-cpp-table-debug test_file="examples/tables/spot/coverage.md": build-examples-cpp-debug
    {{ python_path }} {{ just_helper }} run-cpp debug spot_table --table "{{ test_file }}"

# Run a spot-policy scenario table through the C++ spot_table example (release).
[unix]
run-examples-cpp-table-release test_file="examples/tables/spot/coverage.md": build-examples-cpp-release
    ./examples/cpp/build-release/spot_table/spot_table --table "$(pwd)/{{ test_file }}"
[windows]
run-examples-cpp-table-release test_file="examples/tables/spot/coverage.md": build-examples-cpp-release
    {{ python_path }} {{ just_helper }} run-cpp release spot_table --table "{{ test_file }}"

# Build the C++ examples and run each example's gtest smoke test via ctest (debug).
[unix]
test-examples-cpp-debug: build-examples-cpp-debug
    ctest --test-dir examples/cpp/build-debug --output-on-failure
[windows]
test-examples-cpp-debug: build-examples-cpp-debug
    {{ python_path }} {{ just_helper }} ctest examples/cpp/build-debug debug

# Build the C++ examples and run each example's gtest smoke test via ctest (release).
[unix]
test-examples-cpp-release: build-examples-cpp-release
    ctest --test-dir examples/cpp/build-release --output-on-failure --build-config Release
[windows]
test-examples-cpp-release: build-examples-cpp-release
    {{ python_path }} {{ just_helper }} ctest examples/cpp/build-release release

# Build the C++ examples and run gtest smoke tests via ctest (debug and release).
test-examples-cpp-full: test-examples-cpp-debug test-examples-cpp-release

# Format C++ sources in place.
[unix]
fmt-cpp: _ensure-python-env
    find bindings/cpp/include bindings/cpp/test e2e/clients/cpp -type f \( -name '*.hpp' -o -name '*.cpp' \) -print0 | xargs -0 clang-format -i
    find examples/cpp -type f \( -name '*.hpp' -o -name '*.cpp' \) -not -path '*/build/*' -not -path '*/build-*/*' -print0 | xargs -0 clang-format -i
[windows]
fmt-cpp: _ensure-python-env
    {{ python_path }} {{ just_helper }} cpp-format

# Check C++ formatting without modifying files.
[unix]
fmt-check-cpp: _ensure-python-env
    find bindings/cpp/include bindings/cpp/test e2e/clients/cpp -type f \( -name '*.hpp' -o -name '*.cpp' \) -print0 | xargs -0 clang-format --dry-run -Werror
    find examples/cpp -type f \( -name '*.hpp' -o -name '*.cpp' \) -not -path '*/build/*' -not -path '*/build-*/*' -print0 | xargs -0 clang-format --dry-run -Werror
[windows]
fmt-check-cpp: _ensure-python-env
    {{ python_path }} {{ just_helper }} cpp-format --check

# Lint C++ sources with clang-tidy (requires debug build dirs).
[unix]
lint-cpp: build-cpp-debug build-examples-cpp-debug
    #!/usr/bin/env bash
    set -euo pipefail
    repo="$(pwd)"
    tidy_args=(--extra-arg=-std=gnu++17)
    if [[ "$(uname -s)" == "Darwin" ]]; then
      tidy_args+=(--extra-arg=-isysroot --extra-arg="$(xcrun --show-sdk-path)")
    fi
    cmake -S bindings/cpp -B bindings/cpp/build-debug -DCMAKE_BUILD_TYPE=Debug -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
    header_filter="[{\"name\":\"${repo}/bindings/cpp/include/.*\"}]"
    find bindings/cpp/test -type f -name '*.cpp' -print0 | xargs -0 clang-tidy -quiet "${tidy_args[@]}" --config-file bindings/cpp/.clang-tidy -p bindings/cpp/build-debug --line-filter="$header_filter"
    cmake -S examples/cpp -B examples/cpp/build-debug -DCMAKE_BUILD_TYPE=Debug -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
    find examples/cpp -type f -name '*.cpp' -not -path '*/build/*' -not -path '*/build-*/*' -not -path '*/test/*' -not -name '*_test.cpp' -print0 | xargs -0 clang-tidy -quiet "${tidy_args[@]}" --config-file bindings/cpp/.clang-tidy -p examples/cpp/build-debug
[windows]
lint-cpp: build-cpp-debug build-examples-cpp-debug
    {{ python_path }} {{ just_helper }} lint-cpp

# Format all.
[parallel]
fmt-all: fmt-rust fmt-python fmt-go fmt-cpp fmt-js fmt-md

# Format Rust.
fmt-rust:
    cargo fmt --all

# Format Python.
fmt-python: _ensure-python-env
    {{ python_path }} -m black --config {{ python_config }} . -q

# Format Go.
fmt-go:
    cd bindings/go && gofmt -w .
    gofmt -w examples/go
# Format JS (prettier --write).
fmt-js: ensure-node
    cd bindings/js && npm run format

# Format Markdown, prose wrapped at 80 columns (prettier --write).
fmt-md: ensure-node
    {{ bootstrap_python }} {{ just_helper }} md-format

# Prepare a release with notes from an absolute path outside the repository.
[unix]
release kind notes_file: (_preview-release kind notes_file) check-full
    OPENPIT_RELEASE_NOTES_FILE="{{ notes_file }}" cargo release {{ kind }} --execute --no-confirm
[windows]
release kind notes_file: (_preview-release kind notes_file) check-full
    set "OPENPIT_RELEASE_NOTES_FILE={{ notes_file }}" && cargo release {{ kind }} --execute --no-confirm

# Run the notes hook before cargo-release can write the new versions.
[private]
[unix]
_preview-release kind notes_file:
    OPENPIT_RELEASE_NOTES_FILE="{{ notes_file }}" cargo release --no-confirm -- "{{ kind }}"
[private]
[windows]
_preview-release kind notes_file:
    set "OPENPIT_RELEASE_NOTES_FILE={{ notes_file }}" && cargo release --no-confirm -- "{{ kind }}"

# Require nonempty release notes committed for the exact production version.
check-release-notes version:
    #!/usr/bin/env bash
    set -euo pipefail
    VERSION="{{ version }}"
    NOTES="RELEASE_NOTES.md"
    if ! git cat-file -e "HEAD:${NOTES}" 2>/dev/null; then
      echo "Commit ${NOTES} before preparing or publishing this release" >&2
      exit 1
    fi
    if [[ ! -f "${NOTES}" ]] || ! git diff --quiet HEAD -- "${NOTES}"; then
      echo "${NOTES} must match the committed release notes" >&2
      exit 1
    fi
    just --justfile "{{ repo_dir }}/justfile" --working-directory "$PWD" _check-release-notes-content "${VERSION}" "${NOTES}"

[private]
_check-release-notes-content version notes_file:
    #!/usr/bin/env bash
    set -euo pipefail
    VERSION="{{ version }}"
    NOTES="{{ notes_file }}"
    if [[ ! "${VERSION}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
      echo "Release notes require a version in MAJOR.MINOR.PATCH format" >&2
      exit 1
    fi
    if [[ ! -f "${NOTES}" ]]; then
      echo "Release notes file ${NOTES} is required" >&2
      exit 1
    fi
    if [[ "$(head -n 1 "${NOTES}")" != "<!-- release-version: ${VERSION} -->" ]]; then
      echo "${NOTES} must start with <!-- release-version: ${VERSION} -->" >&2
      exit 1
    fi
    if ! LC_ALL=C awk 'NR > 1 && /[^[:space:]]/ { found = 1 } END { exit !found }' "${NOTES}"; then
      echo "${NOTES} must contain release notes, not just whitespace" >&2
      exit 1
    fi

[private]
_prepare-release-notes version:
    #!/usr/bin/env bash
    set -euo pipefail
    : "${OPENPIT_RELEASE_NOTES_FILE:?Set OPENPIT_RELEASE_NOTES_FILE to the prepared notes file}"
    : "${DRY_RUN:?cargo release must set DRY_RUN}"
    case "${OPENPIT_RELEASE_NOTES_FILE}" in
      /*|[A-Za-z]:/*) ;;
      *)
        echo "OPENPIT_RELEASE_NOTES_FILE must be an absolute path" >&2
        exit 1
        ;;
    esac
    just --justfile "{{ repo_dir }}/justfile" --working-directory "$PWD" _check-release-notes-content "{{ version }}" "${OPENPIT_RELEASE_NOTES_FILE}"
    case "${DRY_RUN}" in
      true) ;;
      false)
        cp "${OPENPIT_RELEASE_NOTES_FILE}" RELEASE_NOTES.md
        git add -- RELEASE_NOTES.md
        ;;
      *)
        echo "Unexpected cargo release DRY_RUN value: ${DRY_RUN}" >&2
        exit 1
        ;;
    esac

# Push the current HEAD to the dry-run branch and start the staging release workflow.
release-dry:
    git push --force-with-lease origin HEAD:release-dry-run
    gh workflow run release.yml --ref release-dry-run -f dry_run=true

# Install Python bindings into target/python (debug build).
[unix]
python-develop-debug: _ensure-python-binding-env
    {{ python_path }} -m maturin develop -q --manifest-path bindings/python/Cargo.toml
[windows]
python-develop-debug: _ensure-python-binding-env
    {{ python_path }} {{ just_helper }} python-develop debug

# Install Python bindings into target/python (release build).
[unix]
python-develop-release: _ensure-python-binding-env
    {{ python_path }} -m maturin develop -q --release --manifest-path bindings/python/Cargo.toml
[windows]
python-develop-release: _ensure-python-binding-env
    {{ python_path }} {{ just_helper }} python-develop release

# Generate the FFI C header, its Go copy, and the dlsym stub for the FFI crate.
[unix]
gen-api-c: _ensure-python-env
    {{ python_path }} scripts/generate_api_c.py --headers-only > /dev/null
[windows]
gen-api-c: _ensure-python-env
    {{ python_path }} scripts/generate_api_c.py --headers-only > NUL

# Generate the committed FFI artifacts. Documentation is generated only in the
# CI pipeline (see pipeline.just), never by the local delivery gate.
gen-all: gen-api-c

# THIRD-PARTY-LICENSES holds the notices of every crate the released binaries
# are built from. Generating it needs cargo-about at the CI_CARGO_ABOUT version
# of .github/ci-versions.env, which `just install` provides.

# Regenerate THIRD-PARTY-LICENSES from the locked dependencies.
[unix]
gen-third-party-licenses output="THIRD-PARTY-LICENSES":
    #!/usr/bin/env bash
    set -euo pipefail
    expected="$(sed -n 's/^CI_CARGO_ABOUT=//p' .github/ci-versions.env)"
    if [[ -z "${expected}" ]]; then
      echo "error: CI_CARGO_ABOUT is missing from .github/ci-versions.env" >&2
      exit 1
    fi
    installed="$(cargo about --version 2>/dev/null || true)"
    if [[ "${installed##* }" != "${expected}" ]]; then
      echo "error: cargo-about ${expected} is required, found '${installed}': run just install" >&2
      exit 1
    fi
    mkdir -p "$(dirname "{{ output }}")"
    generated="$(mktemp)"
    trap 'rm -f "${generated}"' EXIT
    cargo about generate --workspace --locked --fail \
      --config packaging/third-party-licenses/about.toml \
      --output-file "${generated}" \
      packaging/third-party-licenses/about.hbs
    # Some crates ship their license texts with CRLF endings. The repository
    # checks text out as LF, so keep the file LF-only: otherwise CI regenerates
    # CRLF against an LF checkout and the byte-exact check fails.
    tr -d '\r' < "${generated}" > "{{ output }}"

# Fail when THIRD-PARTY-LICENSES no longer matches the locked dependencies.
[unix]
check-third-party-licenses: (gen-third-party-licenses "target/THIRD-PARTY-LICENSES")
    #!/usr/bin/env bash
    set -euo pipefail
    if ! diff -u THIRD-PARTY-LICENSES target/THIRD-PARTY-LICENSES; then
      echo "error: THIRD-PARTY-LICENSES is stale: run just gen-third-party-licenses" >&2
      exit 1
    fi

# Build FFI in the requested mode. The build replaces the runtime library, so a
# recipe that links, loads or copies it takes this one as a prior dependency:
# one just invocation then builds each mode once, before every such recipe.
# A nested `just _build-ffi` replaces the library under a concurrent reader.
[unix]
_build-ffi mode:
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in
      debug|release) ;;
      *) echo "unsupported build mode: $profile" >&2; exit 1 ;;
    esac
    case "$(uname -s)" in
      MINGW*|MSYS*|CYGWIN*)
        export RUSTFLAGS="${RUSTFLAGS:+${RUSTFLAGS} }-C target-feature=+crt-static"
        ;;
    esac
    case "$profile" in
      debug) cargo build -p openpit-ffi --locked -q ;;
      release) cargo build -p openpit-ffi --release --locked -q ;;
    esac
[windows]
_build-ffi mode: _ensure-python-env
    {{ python_path }} {{ just_helper }} build-ffi {{ mode }}

# Configure and build the C++ binding in the requested mode.
[unix]
_build-cpp mode: (_build-ffi mode)
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in
      debug) config=Debug ;;
      release) config=Release ;;
      *) echo "unsupported build mode: $profile" >&2; exit 1 ;;
    esac
    case "$(uname -s)" in
      Darwin) lib="$(pwd)/target/${profile}/libopenpit_ffi.dylib" ;;
      Linux)  lib="$(pwd)/target/${profile}/libopenpit_ffi.so" ;;
      MINGW*|MSYS*|CYGWIN*)
        lib="$(pwd)/target/${profile}/openpit_ffi.dll"
        implib="${lib}.lib"
        ;;
      *) echo "unsupported OS for pit-ffi runtime lookup" >&2; exit 1 ;;
    esac
    cmake_args=(-DOPENPIT_RUNTIME_LIBRARY="$lib" -DCMAKE_BUILD_TYPE="$config")
    if [[ -n "${OPENPIT_PACKAGE_VERSION:-}" ]]; then
      cmake_args+=(-DOPENPIT_PACKAGE_VERSION="$OPENPIT_PACKAGE_VERSION")
    fi
    if [[ -n "${OPENPIT_RUNTIME_VERSION:-}" ]]; then
      cmake_args+=(-DOPENPIT_RUNTIME_VERSION="$OPENPIT_RUNTIME_VERSION")
    fi
    if [[ -n "${implib:-}" ]]; then
      cmake_args+=(-DOPENPIT_RUNTIME_IMPORT_LIBRARY="$implib")
    fi
    cmake -S bindings/cpp -B "bindings/cpp/build-${profile}" "${cmake_args[@]}"
    cmake --build "bindings/cpp/build-${profile}" --config "$config"
[windows]
_build-cpp mode: (_build-ffi mode)
    {{ python_path }} {{ just_helper }} build-cpp binding {{ mode }}

# Configure and build the C++ examples in the requested mode.
[unix]
_build-examples-cpp mode: (_build-ffi mode)
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in
      debug) config=Debug ;;
      release) config=Release ;;
      *) echo "unsupported build mode: $profile" >&2; exit 1 ;;
    esac
    case "$(uname -s)" in
      Darwin) lib="$(pwd)/target/${profile}/libopenpit_ffi.dylib" ;;
      Linux)  lib="$(pwd)/target/${profile}/libopenpit_ffi.so" ;;
      MINGW*|MSYS*|CYGWIN*)
        lib="$(pwd)/target/${profile}/openpit_ffi.dll"
        implib="${lib}.lib"
        ;;
      *) echo "unsupported OS for pit-ffi runtime lookup" >&2; exit 1 ;;
    esac
    cmake_args=(-DOPENPIT_RUNTIME_LIBRARY="$lib" -DCMAKE_BUILD_TYPE="$config")
    if [[ -n "${implib:-}" ]]; then
      cmake_args+=(-DOPENPIT_RUNTIME_IMPORT_LIBRARY="$implib")
    fi
    cmake -S examples/cpp -B "examples/cpp/build-${profile}" "${cmake_args[@]}"
    cmake --build "examples/cpp/build-${profile}" --config "$config"
[windows]
_build-examples-cpp mode: (_build-ffi mode)
    {{ python_path }} {{ just_helper }} build-cpp examples {{ mode }}

# Run a Go command in the bindings/go module with FFI runtime path configured.
_go mode +args:
    just _go-in {{ mode }} bindings/go {{ args }}

# Run a Go command in every examples/go module, with the FFI runtime configured.
[unix]
_go-examples mode +args: (_build-ffi mode)
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in debug|release) ;; *) echo "unsupported build mode: $profile" >&2; exit 1 ;; esac
    just _go-embed-runtime {{ mode }}
    case "$(uname -s)" in
      Darwin) lib="$(pwd)/target/${profile}/libopenpit_ffi.dylib" ;;
      Linux)  lib="$(pwd)/target/${profile}/libopenpit_ffi.so" ;;
      *) echo "unsupported OS for pit-ffi runtime lookup" >&2; exit 1 ;;
    esac
    export OPENPIT_RUNTIME_LIBRARY_PATH="$lib"
    for d in examples/go/*/; do
      [ -f "${d}go.mod" ] || continue
      echo ">> ${d}" >&2
      ( cd "$d" && {{ args }} )
    done
[windows]
_go-examples mode +args: (_build-ffi mode) _ensure-python-env
    just _go-embed-runtime {{ mode }}
    {{ python_path }} {{ just_helper }} go-examples {{ mode }} {{ args }}

# Copy the FFI runtime its caller had built into the Go embed tree. Callers run
# this in the body, right before their Go command: just runs a dependency once
# per mode, so debug, release, debug would leave release for the last one.
[unix]
_go-embed-runtime mode:
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in debug|release) ;; *) echo "unsupported build mode: $profile" >&2; exit 1 ;; esac
    os="$(uname -s)"; arch="$(uname -m)"
    case "$arch" in aarch64|arm64) arch=arm64 ;; x86_64|amd64) arch=amd64 ;; esac
    case "$os" in
      Darwin) plat="darwin-$arch"; lib="libopenpit_ffi.dylib" ;;
      Linux)  plat="linux-$arch";  lib="libopenpit_ffi.so" ;;
      *) echo "unsupported OS for go runtime embed: $os" >&2; exit 1 ;;
    esac
    cp "target/${profile}/$lib" "bindings/go/internal/runtime/$plat/$lib"
[windows]
_go-embed-runtime mode: _ensure-python-env
    {{ python_path }} {{ just_helper }} go-embed-runtime {{ mode }}

# Run a Go command in a workspace-level subdirectory with FFI runtime path configured.
[unix]
_go-in mode dir +args: (_build-ffi mode)
    #!/usr/bin/env bash
    set -euo pipefail
    profile="{{ mode }}"
    case "$profile" in debug|release) ;; *) echo "unsupported build mode: $profile" >&2; exit 1 ;; esac
    just _go-embed-runtime {{ mode }}
    case "$(uname -s)" in
      Darwin) lib="$(pwd)/target/${profile}/libopenpit_ffi.dylib" ;;
      Linux)  lib="$(pwd)/target/${profile}/libopenpit_ffi.so" ;;
      *) echo "unsupported OS for pit-ffi runtime lookup" >&2; exit 1 ;;
    esac
    ( cd "{{ dir }}" && OPENPIT_RUNTIME_LIBRARY_PATH="$lib" {{ args }} )
[windows]
_go-in mode dir +args: (_build-ffi mode) _ensure-python-env
    just _go-embed-runtime {{ mode }}
    {{ python_path }} {{ just_helper }} go-in {{ mode }} "{{ dir }}" {{ args }}
