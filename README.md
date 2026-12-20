# OpenPit: Pre-trade Integrity Toolkit

[![Pit](docs/assets/pit-readme-banner.png)](https://openpit.dev/)

<!-- markdownlint-disable MD013 -->

[![Verify](https://github.com/openpitkit/pit/actions/workflows/verify.yml/badge.svg)](https://github.com/openpitkit/pit/actions/workflows/verify.yml)
[![Release](https://img.shields.io/github/v/release/openpitkit/pit)](https://github.com/openpitkit/pit/releases)
[![License](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![Go version](https://img.shields.io/badge/go-1.22%2B-00ADD8)](https://pkg.go.dev/go.openpit.dev/openpit)
[![Module](https://img.shields.io/badge/module-go.openpit.dev%2Fopenpit-00ADD8)](https://pkg.go.dev/go.openpit.dev/openpit)
[![Python versions](https://img.shields.io/pypi/pyversions/openpit)](https://pypi.org/project/openpit/)
[![PyPI](https://img.shields.io/pypi/v/openpit)](https://pypi.org/project/openpit/)
[![npm](https://img.shields.io/npm/v/@openpit/engine)](https://www.npmjs.com/package/@openpit/engine)
[![node](https://img.shields.io/node/v/@openpit/engine)](https://www.npmjs.com/package/@openpit/engine)
[![C++17](https://img.shields.io/badge/C%2B%2B-17-00599C)](bindings/cpp/README.md)
[![crates.io](https://img.shields.io/crates/v/openpit)](https://crates.io/crates/openpit)
[![C API](https://img.shields.io/badge/C%20API-blue)](bindings/c/README.md)

<!-- markdownlint-enable MD013 -->

OpenPit is a workspace for embeddable pre-trade risk components. Before an order
reaches a venue, it passes through a deterministic risk pipeline that can reject
the request, reserve state, and later absorb post-trade outcomes back into the
same control system.

**See OpenPit in a real product.**
[Pit Officer](https://officer.openpit.dev/video-guides) uses OpenPit as
pre-trade risk engine.
[Watch the Pit Officer video guides](https://officer.openpit.dev/video-guides)
to see the SDK used for trading risk controls.

The engine is in-memory and deterministic, designed to be embedded into a larger
trading system rather than replace one. The pipeline itself is described on the
[wiki](https://wiki.openpit.dev/Pre-trade-Pipeline/).

## Quick Start

```bash
go get go.openpit.dev/openpit   # Go
pip install openpit             # Python
npm install @openpit/engine     # JavaScript and TypeScript
cargo add openpit               # Rust
```

C++ consumes the released CMake package and C integrates through the C ABI; see
the [C++](bindings/cpp/README.md) and [C](bindings/c/README.md) SDK READMEs.

<!-- Test mirror: crates/openpit/tests/examples_readme.rs -->

```rust
use openpit::param::{AccountId, Asset, Price, Quantity, Side, TradeAmount, Volume};
use openpit::pretrade::policies::{
    OrderSizeBrokerBarrier, OrderSizeLimit, OrderSizeLimitPolicy, OrderSizeLimitSettings,
};
use openpit::storage::NoLocking;
use openpit::{Engine, Instrument, OrderOperation};

// One fat-finger control, wired once at startup.
let engine = Engine::builder::<OrderOperation, (), ()>()
    .no_sync()
    .pre_trade(OrderSizeLimitPolicy::<NoLocking>::new(
        OrderSizeLimitSettings::new(
            Some(OrderSizeBrokerBarrier {
                limit: OrderSizeLimit {
                    max_quantity: Some(Quantity::from_str("500")?),
                    max_notional: Some(Volume::from_str("100000")?),
                },
            }),
            [],
            [],
        )?,
    ))
    .build()?;

let order = OrderOperation {
    instrument: Instrument::new(Asset::new("AAPL")?, Asset::new("USD")?),
    account_id: AccountId::from_u64(99224416),
    side: Side::Buy,
    trade_amount: TradeAmount::Quantity(Quantity::from_str("1000")?),
    price: Some(Price::from_str("185")?),
};

match engine.execute_pre_trade(order) {
    Ok(mut reservation) if !reservation.reviews().is_empty() => {
        // Leave unsent. On approval, rerun with the order-review reader
        // enabled and `confirmed` set.
        // Add `already_held` only if Spot Funds kept its own hold in the
        // committed review.
        reservation.commit();
    }
    Ok(mut reservation) => {
        // The venue accepted the order, so the reserved state stays.
        reservation.commit();
    }
    Err(rejects) => println!("order rejected: {rejects}"),
}
```

Every SDK exposes the same pipeline in its own idiom; the per-language READMEs
are listed under [Where To Start](#where-to-start).

## What Is Inside

- [Spot Funds](https://wiki.openpit.dev/Spot-Funds/) - per-account solvency gate
  over spendable funds.
- [Order Validation](https://wiki.openpit.dev/Policies/#ordervalidationpolicy)
  \- structural integrity checks on every order.
- [Rate Limit](https://wiki.openpit.dev/Policies/#ratelimitpolicy) - throttle
  order flow per broker, asset, or account.
- [Order Size Limit](https://wiki.openpit.dev/Policies/#ordersizelimitpolicy) \-
  fat-finger caps on quantity and notional.
- [P&L Kill Switch](https://wiki.openpit.dev/Policies/#pnlboundskillswitchpolicy)
  \- halt an account when realized P&L breaches bounds.
- [Review Rules](https://wiki.openpit.dev/Review-Rules/) - reject or flag for
  review every order matching a rule set per account, group, or globally.
- [Custom policies](https://wiki.openpit.dev/Policy-API/) - your own controls in
  Go, Python, JavaScript, C++, or Rust.
- [Account Groups](https://wiki.openpit.dev/Account-Groups/) - branch a policy
  on a compact group identifier instead of an enumerated account list.
- [Account Blocking](https://wiki.openpit.dev/Account-Blocking/) - kill switch
  by account, by group, or engine-wide.
- [Drop Copy](https://wiki.openpit.dev/Pre-trade-Pipeline/#drop-copy) - record
  already executed orders without pre-trade enforcement.
- [Account Adjustments](https://wiki.openpit.dev/Account-Adjustments/) and
  [Balance Reconciliation](https://wiki.openpit.dev/Balance-Reconciliation/) \-
  keep engine state aligned with the venue.
- [Market Data](https://wiki.openpit.dev/Market-Data/) - quotes for policies
  that price an order.
- [Dynamic Reconfiguration](https://wiki.openpit.dev/Dynamic-Policy-Reconfiguration/)
  \- retune a live policy without rebuilding the engine.
- [Async Engine](https://wiki.openpit.dev/Async-Engine/) - per-account queues in
  Go and C++.
- [Storage](https://wiki.openpit.dev/Storage/) and
  [Threading Contract](https://wiki.openpit.dev/Threading-Contract/) -
  synchronization selected once at engine construction.

## Versioning Policy (Pre‑1.0)

Before the `1.0` release OpenPit follows a relaxed Semantic Versioning:

- `PATCH` releases carry bug fixes and small internal corrections.
- `MINOR` releases may introduce new features **and may also change the public
  interface**.

Breaking API changes can appear in minor releases before `1.0`. Pick version
constraints that tolerate API evolution during the pre-stable phase.

See [API compatibility](https://wiki.openpit.dev/API-Compatibility/) for the
public packages and headers, changes to make before upgrading, and the
compatibility policy from `1.0` onward.

## Where To Start

- [Integration route for AI coding assistants](https://wiki.openpit.dev/Getting-Started/#integration-route)
  helps you choose a version and SDK, run a first example, and follow the
  integration contracts with a reusable implementation prompt.
- [openpit.dev](https://openpit.dev/) - project website with an overview and
  links to all documentation.
- [docs.openpit.dev](https://docs.openpit.dev/) - generated API references:
  [C](https://docs.openpit.dev/c-api/),
  [C++](https://docs.openpit.dev/cpp-api/),
  [Python](https://docs.openpit.dev/python-api/), and
  [JavaScript](https://docs.openpit.dev/js-api/).
- [Go SDK README](bindings/go/README.md) - integrate OpenPit from Go.
- [Python SDK README](bindings/python/README.md) - the `openpit` Python package.
- [JavaScript SDK README](bindings/js/README.md) - the `@openpit/engine` package
  for JavaScript and TypeScript.
- [C++ SDK README](bindings/cpp/README.md) - C++17 CMake package.
- [`openpit` crate README](crates/openpit/README.md) - Rust interface with a
  runnable example.
- [C SDK README](bindings/c/README.md) - C interface for environments that
  integrate through C.
- [examples/](examples/) - end-to-end runnable scenarios.
- [Wiki](https://wiki.openpit.dev/) - conceptual pages and architecture notes.

## Community And Support

- Contact the project directly at [info@openpit.dev](mailto:info@openpit.dev).
- Ask questions and discuss integration ideas in
  [GitHub Discussions](https://github.com/openpitkit/pit/discussions).
- Report confirmed bugs and scoped feature requests in
  [GitHub Issues](https://github.com/openpitkit/pit/issues).
- Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.
- Report vulnerabilities privately through [SECURITY.md](SECURITY.md).
- Follow the project [Code of Conduct](CODE_OF_CONDUCT.md) in community spaces.

## Local Build And Test

<!-- markdownlint-disable MD013 MD024 MD033 -->

<details>
<summary>POSIX (Linux, macOS, etc)</summary>

### Prerequisites

- [Rust toolchain](https://rustup.rs/)
- [cargo-nextest](https://nexte.st/docs/installation/pre-built-binaries/) if you
  run Rust tests through `just`
- [Python `>=3.10`](https://www.python.org/downloads/) for repository build/test
  recipes, generated API artifacts, and Python bindings
- [Go `1.22`](https://go.dev/dl/) if you build or test Go bindings
- [golangci-lint](https://golangci-lint.run/welcome/install/) if you lint Go
- [Node.js `>=18`](https://nodejs.org/) if you build or test the JavaScript/WASM
  binding
- [CMake `>=3.21`](https://cmake.org/download/), a C++17 compiler, and
  [clang-tidy](https://github.com/llvm/llvm-project/releases) if you build,
  test, or lint C++ bindings and examples; the recipes format C++ with the
  clang-format pinned in `requirements.txt`, from the project venv
- [doxygen](https://www.doxygen.nl/download.html) and
  [Graphviz](https://graphviz.org/download/) if you generate the C++ reference
  docs
- Optional: [Just 1.56.0 or newer](https://just.systems/) if you use recipe
  shortcuts

```bash
python3 -m venv .venv
.venv/bin/python -m pip install -r ./requirements.txt
```

The repository build recipes use this local Python environment for helper
scripts, generated API artifacts, and Python tooling such as `maturin` and
`pytest`.

### Build

#### Toolchain Setup

Just is optional. Install only the toolchains for the bindings you need, using
the manual commands below. For JS/WASM, follow the
[source-build setup](bindings/js/README.md#building-from-source--toolchain).

With Just, `just install` provisions the full build toolchain in one shot: the
wasm32 Rust target, `wasm-bindgen-cli` (pinned to the version the crate resolved
to), the JS dev dependencies, and the Python dev install.

```bash
just install
```

This installs a lot. If you do not need the full build, do not run it blindly

- read the `install` recipe in the [`justfile`](justfile) and install or build
  only the parts you actually use.

#### SDK

With [Just](https://just.systems/):

```bash
just build-debug
```

Manual:

```bash
cargo build --workspace
```

#### Python

With [Just](https://just.systems/):

```bash
just python-develop-debug
```

Manual:

```bash
.venv/bin/maturin develop --manifest-path bindings/python/Cargo.toml
```

The recommended Python test flow is to run `maturin develop` before `pytest`.
This runs against the current checkout (including a dirty worktree).

#### JavaScript

The JavaScript/TypeScript binding (`@openpit/engine`) is a WebAssembly build;
there is no native add-on to compile.

With [Just](https://just.systems/):

```bash
just build-js
```

Manual:

```bash
cd bindings/js
npm install
npm run build
```

Install the
[JS/WASM toolchain](bindings/js/README.md#building-from-source--toolchain)
before running these commands; `just install` is not required.

#### Go

The Go SDK consumes the native runtime through CGo. Build the FFI library first:

```bash
cargo build -p openpit-ffi --locked
```

Go tests then expect the path to that library through
`OPENPIT_RUNTIME_LIBRARY_PATH`. The variable is needed only for local
development inside the `pit` repository - consumers installing the SDK with
`go get` do not need to set it.

#### C++

The C++ binding is a header-only C++17 SDK. In-repo builds link it against the
locally built native runtime:

With [Just](https://just.systems/):

```bash
just build-cpp-debug
just build-examples-cpp-debug
```

Manual:

```bash
cargo build -p openpit-ffi --locked
cmake -S bindings/cpp -B bindings/cpp/build-debug \
  -DCMAKE_BUILD_TYPE=Debug \
  -DOPENPIT_RUNTIME_LIBRARY="$PWD/target/debug/libopenpit_ffi.dylib"
cmake --build bindings/cpp/build-debug --config Debug
```

On Linux, use `libopenpit_ffi.so` instead of `libopenpit_ffi.dylib`. On Windows,
use `openpit_ffi.dll`.

### Tests

With [Just](https://just.systems/):

```bash
# All tests:
just test-all-debug

# Rust:
just test-rust-debug

# Python:
just test-python-debug
just test-python-unit-debug
just test-python-integration-debug

# Go:
just test-go-debug
just test-go-race

# C++:
just test-cpp-debug
just test-examples-cpp-debug

# JavaScript:
just test-js-debug
```

Manual:

```bash
# All tests:
cargo test --workspace
.venv/bin/maturin develop --manifest-path bindings/python/Cargo.toml
.venv/bin/python -m pytest bindings/python/tests

# Rust:
cargo test --workspace

# Python
maturin develop --manifest-path bindings/python/Cargo.toml
.venv/bin/python -m pytest bindings/python/tests
.venv/bin/python -m pytest bindings/python/tests/unit
.venv/bin/python -m pytest bindings/python/tests/integration

# Go:
cargo build -p openpit-ffi --locked
cd bindings/go
# Linux:
export OPENPIT_RUNTIME_LIBRARY_PATH="$(pwd)/../../target/debug/libopenpit_ffi.so"
# macOS: use libopenpit_ffi.dylib instead.
go test ./...
go test -race ./...

# C++:
cd ../..
cargo build -p openpit-ffi --locked
cmake -S bindings/cpp -B bindings/cpp/build-debug \
  -DCMAKE_BUILD_TYPE=Debug \
  -DOPENPIT_RUNTIME_LIBRARY="$PWD/target/debug/libopenpit_ffi.dylib"
cmake --build bindings/cpp/build-debug --config Debug
ctest --test-dir bindings/cpp/build-debug --output-on-failure

# JavaScript:
cd bindings/js
npm install
npm run build
npm test
```

</details>

<!-- markdownlint-enable MD013 MD024 MD033 -->

<!-- markdownlint-disable MD013 MD024 MD033 -->

<details>
<summary>Windows</summary>

### Prerequisites

- [rustup](https://rustup.rs/) - Rust toolchain and target
  `x86_64-pc-windows-msvc`
- [cargo-nextest](https://nexte.st/docs/installation/pre-built-binaries/) if you
  run Rust tests through `just`
- [Python `>=3.10`](https://www.python.org/downloads/) as `python` for
  repository build/test recipes, generated API artifacts, and Python bindings
- [Go `1.22`](https://go.dev/dl/) if you build or test Go bindings
- [golangci-lint](https://golangci-lint.run/welcome/install/) if you lint Go
- [CMake `>=3.21`](https://cmake.org/download/), `>=4.2` with Visual Studio
  2026, if you build or test C++ bindings and examples
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/)
  with MSVC C++ tools if you build or test C++ bindings and examples
- [LLVM](https://github.com/llvm/llvm-project/releases) if you build or test Go
  through CGo, lint C++, or use `clang`/`lld`; the recipes format C++ with the
  clang-format pinned in `requirements.txt`, from the project venv
- [Doxygen](https://www.doxygen.nl/download.html) and
  [Graphviz](https://graphviz.org/download/) if you generate the C++ reference
  docs
- Optional: [Just 1.56.0 or newer](https://just.systems/) if you use recipe
  shortcuts

Set up the Rust target:

```powershell
rustup target add x86_64-pc-windows-msvc
```

```powershell
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r .\requirements.txt
```

The repository build recipes use this local Python environment for helper
scripts, generated API artifacts, and Python tooling such as `maturin` and
`pytest`.

### Build

#### SDK

With [Just](https://just.systems/):

```powershell
just build-debug
```

Manual:

```powershell
cargo build --workspace --target x86_64-pc-windows-msvc
```

#### Python

With [Just](https://just.systems/):

```powershell
just python-develop-debug
```

Manual:

```powershell
.\.venv\Scripts\python.exe -m maturin develop `
  --manifest-path bindings/python/Cargo.toml `
  --target x86_64-pc-windows-msvc
```

The recommended Python test flow is to run `maturin develop` before `pytest`.
This runs against the current checkout (including a dirty worktree).

#### Go

The Go SDK consumes the native runtime through CGo. Build the FFI library first:

```powershell
cargo build -p openpit-ffi --locked --target x86_64-pc-windows-msvc
```

Go tests then expect the path to that library through
`OPENPIT_RUNTIME_LIBRARY_PATH`. The variable is needed only for local
development inside the `pit` repository - consumers installing the SDK with
`go get` do not need to set it.

#### C++

The C++ binding is a header-only C++17 SDK. In-repo builds link it against the
locally built native runtime:

With [Just](https://just.systems/):

```powershell
just build-cpp-debug
just build-examples-cpp-debug
```

Manual:

```powershell
cargo build -p openpit-ffi --locked --target x86_64-pc-windows-msvc
cmake -S bindings/cpp -B bindings/cpp/build-debug `
  -DCMAKE_BUILD_TYPE=Debug `
  -DOPENPIT_RUNTIME_LIBRARY="$PWD\target\x86_64-pc-windows-msvc\debug\openpit_ffi.dll" `
  -DOPENPIT_RUNTIME_IMPORT_LIBRARY="$PWD\target\x86_64-pc-windows-msvc\debug\openpit_ffi.dll.lib"
cmake --build bindings/cpp/build-debug --config Debug
```

### Tests

With [Just](https://just.systems/):

```powershell
# All tests:
just test-all-debug

# Rust:
just test-rust-debug

# Python:
just test-python-debug
just test-python-unit-debug
just test-python-integration-debug

# Go:
just test-go-debug
just test-go-race

# C++:
just test-cpp-debug
just test-examples-cpp-debug
```

Manual:

```powershell
# All tests:
cargo test --workspace --target x86_64-pc-windows-msvc
.\.venv\Scripts\python.exe -m maturin develop `
  --manifest-path bindings/python/Cargo.toml `
  --target x86_64-pc-windows-msvc
.\.venv\Scripts\python.exe -m pytest bindings/python/tests

# Rust:
cargo test --workspace --target x86_64-pc-windows-msvc

# Python
.\.venv\Scripts\python.exe -m maturin develop `
  --manifest-path bindings/python/Cargo.toml `
  --target x86_64-pc-windows-msvc
.\.venv\Scripts\python.exe -m pytest bindings/python/tests
.\.venv\Scripts\python.exe -m pytest bindings/python/tests/unit
.\.venv\Scripts\python.exe -m pytest bindings/python/tests/integration

# Go:
cargo build -p openpit-ffi --locked --target x86_64-pc-windows-msvc
$env:OPENPIT_RUNTIME_LIBRARY_PATH = `
  (Resolve-Path target\x86_64-pc-windows-msvc\debug\openpit_ffi.dll)
$env:CGO_ENABLED = "1"
$env:CC = "clang -fuse-ld=lld"
$env:CXX = "clang++ -fuse-ld=lld"
Push-Location bindings\go
go test ./...
go test -race ./...
Pop-Location

# C++:
cargo build -p openpit-ffi --locked --target x86_64-pc-windows-msvc
cmake -S bindings/cpp -B bindings/cpp/build-debug `
  -DCMAKE_BUILD_TYPE=Debug `
  -DOPENPIT_RUNTIME_LIBRARY="$PWD\target\x86_64-pc-windows-msvc\debug\openpit_ffi.dll" `
  -DOPENPIT_RUNTIME_IMPORT_LIBRARY="$PWD\target\x86_64-pc-windows-msvc\debug\openpit_ffi.dll.lib"
cmake --build bindings/cpp/build-debug --config Debug
ctest --test-dir bindings/cpp/build-debug --output-on-failure --build-config Debug
```

</details>

<!-- markdownlint-enable MD013 MD024 MD033 -->
