# spot_table (C++)

Runs a scenario table through two OpenPit engines - a sequential one and a
parallel async one - and prints how fast each was. Use it to get a feel for the
engine's speed without writing any code.

## Build & run

From the repository root (this builds the native library and the example, then
runs the bundled `coverage` scenario):

```sh
just run-examples-cpp-table-debug
```

Other tables, and a soak run:

```sh
# Pick a table.
just run-examples-cpp-table-debug examples/tables/spot/coverage.md
# Build and smoke test.
just test-examples-cpp-debug
```

[Just](https://just.systems/) is optional. From the repository root:

```sh
cargo build -p openpit-ffi --release
RT="$PWD/target/release/libopenpit_ffi.dylib"   # .so on Linux, .dll on Windows
cmake -S examples/cpp -B examples/cpp/build \
  -DCMAKE_BUILD_TYPE=Release -DOPENPIT_RUNTIME_LIBRARY="$RT"
cmake --build examples/cpp/build --config Release -j
./examples/cpp/build/spot_table/spot_table --table examples/tables/spot/coverage.md
ctest --test-dir examples/cpp/build -C Release --output-on-failure
```

`--table` is required. Add `--min-duration 3m` to repeat-run for at least the
given time (soak / sustained-load).

## Reading the report

You get one block per engine - **sync** (sequential) and **async** (parallel):

- **operations** - orders/fills/etc. applied (price ticks excluded)
- **accounts** - distinct accounts touched
- **total time** - wall-clock to run the whole scenario
- **order check** - pre-trade decision latency, as n / min / avg / max
- **reports** - fill-application latency, as n / min / avg / max
- **result** - `ALL PASS`, or the first row that disagreed (line, account,
  action)

The two engines' numbers are **not** comparable: async times the full
submit-to-result round trip (dispatch + queue wait), sync times the direct call.

A repeat run prints progress every ~10 s and ends with a host summary plus
per-engine aggregates over all iterations.

A `FILL` settles one quantity order in full. Volume orders exercise admission
only. The runner does not model fills for them.

The scenario table format is documented in
[`examples/tables/spot/README.md`](../../tables/spot/README.md).
