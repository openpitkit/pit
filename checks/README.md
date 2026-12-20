# checks

Deterministic checks for the invariants this project states in prose but no
language linter enforces: domain value types, unagreed fallbacks, reachable
panics, identifier privacy, binding isolation, text hygiene.

`clippy`, `go vet`, `golangci-lint`, `ruff`, `black` and `eslint` are not
duplicated here. Anything they already catch belongs to them.

## How to run

From the repository root, after creating the local Python environment and
installing `requirements.txt` as described in the
[root README](../README.md#local-build-and-test):

```sh
.venv/bin/semgrep scan --config checks/semgrep --error --quiet \
  --metrics=off --disable-version-check .
```

The [justfile](../justfile) defines all fixture runs in the `check-semgrep`
recipe. Run `just check-semgrep` for the scan and fixtures.

The target is a prerequisite of `lint-all`, so `check-debug`, `check-release`
and `check-full` run it too. In CI it is the `Invariant checks` job of the
verify workflow: the per-language jobs run per-language targets, and none of
those reach `lint-all`.

The scanner is declared in `checks/requirements.txt`, next to the rules; the
repository-root `requirements.txt` includes that file, so
`just _ensure-python-env` still provisions everything in one step.

No native Windows build of the scanner is published, so the dependency is marked
off Windows and the target fails there instead of reporting a pass it never ran.
Run the gate from macOS, Linux, or WSL.

## Scope

The rules carry no `paths.include` unless the invariant itself is scoped to one
area, so a rule sees every text file in the repository: sources of every
language, tests, Markdown, YAML, JSON, the justfiles, CI definitions.

What stays out of scope is named once, in `.semgrepignore` at the repository
root - generated output, caches, third-party trees, machine-written manifests.
That file lives at the root because the scanner reads it only from the working
directory. Its presence replaces the scanner's bundled default ignore list,
which excludes test files; this project does not, because a message asserted in
a test is the message a user sees.

## Rules

- `semgrep/text-style.yml` - ASCII punctuation, no invisible characters, no
  emoji, no narrating comments, and an 80-character limit on standalone code
  comments and starred block continuations, including indentation. URL-only
  lines with a scheme are exempt, including URLs in angle brackets or
  parentheses. Standalone lines starting with `//go:` after indentation are also
  exempt. The regex skips unstarred block continuation lines and can interpret
  `/*` or `*/` inside a string as a comment delimiter. For Python comments and
  docstrings, Ruff W505 exempts single-word lines and lines ending in a URL or
  pragma when that URL or pragma starts before the length limit. Configured task
  tags are exempt when Ruff's `ignore-overlong-task-comments` is enabled (off
  here).
- `semgrep/isolation.yml` - no reference to unpublished material, no tracker
  identifiers or tracker links, no absolute paths into a home directory, no
  binding documenting itself by pointing at a sibling.
- `semgrep/privacy.yml` - account and account-group identifiers never rendered
  into a message.
- `semgrep/js-binding-arguments.yml` checks explicitly annotated public
  wasm-bindgen functions for coercible primitive parameters, including methods
  declared in macros. It does not resolve type aliases or implicit exports.
- `semgrep/financial-types-rust.yml` - domain value types instead of `f64`, no
  raw `Decimal` in a public signature, no numeric casts in policy calculations.
  Active money rules reject `f32`/`f64` tokens in core parameter code, the C ABI
  and JS decimal/Leverage bindings, including macro bodies and out-pointers.
  Leverage's token-rule exemptions are core `from_f64`, `value`, `STEP` and its
  test module, C ABI `OPENPIT_PARAM_LEVERAGE_STEP`, and JS `value` and `step`.
  Only `JsLeverage::from_float` is exempt from JS reader checks. Money methods
  inside Leverage remain guarded. Asset's serde primitive-name list and the JS
  `parse_safe_integer` signature with `MAX_SAFE_INTEGER` are named exemptions.
  Member exemptions use four-space indentation and unindented impl braces; `\K`
  keeps preceding members outside the exempt range. Text matching does not
  resolve aliases or expand macros; comment/string filtering handles
  ordinary/raw strings and non-nested block comments, but not nested block
  comments or character literals. JS also rejects explicit
  `fromFloat`/`fromFloatRounded` export names, literal float-helper calls and
  numeric reads through `as_f64`, `unchecked_into_f64`, `require_number`,
  `Number` or `value_of`, including explicit-path `JsValue::as_f64` calls. A
  number read is allowed only in an immediate return through
  `parse_safe_integer`, optionally rendered as decimal input text. The regex
  recognizes these two return forms with an optional literal error hint;
  aliases, indirect reads and computed export names need review. Direct
  `Leverage::from_f64` calls remain allowed. The C generator rule checks literal
  `DECIMAL_PARAM_*SIGNATURE(S)` tables before header generation; aliased values
  and computed signatures need review. A C caller can still silently convert a
  float to an integer argument of `openpit_create_param_<money>_from_int64`: the
  C++ wrapper deletes those overloads, but the C header cannot prevent C's
  implicit conversion.
- `semgrep/financial-types-go.yml` - domain value types instead of `float64` in
  the Go binding packages. Active money rules reject `float32`/`float64` in
  exported signatures throughout `bindings/go/param/*.go` (excluding tests) and
  wrappers in every `bindings/go/internal/native/*.go` file (excluding tests).
  Only `NewLeverageFromFloat32` and `(Leverage) Value` signatures are exempt;
  Leverage margin calculations remain guarded. Regex signatures do not resolve
  aliases; comments/strings in signatures can produce hits, and anonymous struct
  braces end a match. Native wrappers are identified by money names in their
  name or signature, or by `CalculateMarginRequired`; aliases and renamed
  helpers without those names need review.
- `semgrep/financial-types-cpp.yml` - active rejection of `float`/`double` and
  removed float trait members in all `openpit/param/**/*.hpp` headers. Integer
  factories, including the deleted `is_floating_point_v<Scalar>` overloads,
  remain allowed; only Leverage's `Step`, `FromFloat` and `Value` members are
  exempt. Their ranges use two-space indentation and the class closing brace;
  `\K` keeps preceding members outside the exemption. Regexes do not resolve
  aliases or template instantiations and cannot infer newly named `auto`
  members' types. Ordinary strings and non-nested comments are filtered; raw
  strings are not parsed.
- `semgrep/financial-types-python.yml` - active rejection of PyO3 money float
  factories, `__float__`, float scalar operands and float-reader calls. Text
  matching reaches macros but does not expand them or resolve aliases; it does
  not parse nested block comments or raw strings. Only Leverage's exact
  multiplier factory/getter bodies, float readers, input parser and step
  constant are exempt. Money arguments inside its impl remain guarded. Helper
  exemptions require unindented closing braces. `PyFloat` refusal checks remain
  allowed. All public wrapper `.py` and `.pyi` modules are in scope. Python
  syntax checks `float` names in the eight money class bodies; the literal
  `leverage: Leverage | int | float` argument remains allowed. A separate regex
  rejects literal single-line union annotations naming money and `float`,
  including quoted annotations; multiline unions, `typing.Union` and aliases
  need review. Separate Leverage annotations remain allowed.
- `semgrep/fallbacks-rust.yml` - no unagreed fallback, no catch-all arm over a
  domain enum, no panic on a reachable path.
- `semgrep/errors-go.yml` - no discarded error, no error checked and then
  dropped.
- `semgrep/async-exceptions-cpp.yml` - no unreported or unpropagated catch-all
  exceptions in the C++ async engine without explicit approved containment.
- `semgrep/ci-versions.yml` - workflows and composite actions load CI pins
  through `load-ci-versions`, which rejects missing or empty required pins.
- `semgrep/naming.yml` - flags generic parameter declarations with a single
  capital, an all-caps name (digits permitted), or a two-character name in Rust,
  Go, C++ and JavaScript/TypeScript. Abbreviations such as `Rep` and `Pred` are
  checked in review. Known limits of the regexes:
  - Go: the type matcher anchors on the declared name, including in groups, and
    treats ambiguous `[Name * Other]` forms as array lengths. The pointer
    exception looks for a type keyword or `[` as the first token after `*`, so
    `*<-chan` constraints are missed. A block comment on the same line between
    `type` or `(` and the declared name hides the declaration. The rule runs in
    regex mode on `*.go` paths, because the pinned Go parser rejects generic
    aliases. So it also reads comments and string literals, and files below a
    directory whose name ends in `.go`.
  - TypeScript: a call with a short type argument right before a colon is
    reported as a declaration. Examples are a call in a ternary branch, a `case`
    label, a constructor call and an angle-bracket assertion (`todook` fixtures
    in `tests/naming.ts`). An unnamed generic call signature can be reported on
    the line above it.
- `semgrep/unknown-keys-js.yml` - closed JS options and init readers check for
  unknown keys on the object they read. Open payload adapters and protocol
  probes have named exemptions. Readers of closed custom-policy callback results
  are outside the rule's scope. The rule recognizes direct literal reads and
  calls to known reader helpers. It looks for a guard in an enclosing block on
  the same receiver expression. Known limits include aliases, calls across
  functions, check order, and whether the allowlist matches the set of keys
  read.
- `semgrep/wall-clock-bounds.yml` - no upper bound on wall-clock time in a test:
  a loaded machine breaks it while the code is correct. In Python and C++ the
  bound is on a measured duration, in Go and Rust on the wait for an event. The
  measured time is `<clock>() - x`, compared directly or through a variable, in
  a Python `assert` or in the GoogleTest `LT`/`LE`/`GT`/`GE` macros. A literal
  number or chrono duration as `x` makes a past time point, which is not
  reported. Python clocks are `monotonic`, `perf_counter`, `time` and their
  `_ns` forms. In C++ any qualified `now()` counts, so clock aliases are covered
  and a CPU-time clock with a `now()` would be reported too. The C++ rule is a
  regex, because the pinned C++ parser rejects a whole file over a range-for
  with a structured binding; it reports the first bound on each measured
  variable. Known limits: a converted duration (`duration_cast`, `* 1000`), a
  value measured in another function, a variable assigned in several branches, a
  C++ variable initialized in parentheses (`elapsed(now() - x)`) or captured
  under its own name before the bound (`[elapsed = elapsed]`), a negated
  comparison, `EXPECT_TRUE` and `unittest` assertions need review. So does every
  test in a C++ file where one test body has several thousand lines: past its
  backtracking limit the engine drops the whole file, reports nothing in it and
  does not fail. A past time point taken with a named constant
  (`now() - kGrace`) is reported although it is correct.

  A wait is reported when its expiry fails the test:
  - Go, in `*_test.go`: a `select` arm that receives, with or without assigning
    the value, from `time.After(..)`, from the `C` of a `time.NewTimer(..)`, or
    from a variable declared with `:=` from either, and calls `Fatal*`, `Error*`
    or `FailNow` in its own body; an `if time.Now().After(deadline)` with such a
    call in its own body; the loop `for !ready && time.Now().Before(deadline)`
    directly followed by `if !ready` with such a call in its own body. The call
    counts only on `t` or on a field path that ends in `.t`, such as `d.t`,
    because a logger has an `Error` method too; a test handle under any other
    name needs review. The value may be assigned only to an identifier or a
    dotted path (`v :=`, `v, ok =`, `s.v =`); an arm with any other target, such
    as `ts[i] = <-..` or `*p = <-..`, needs review. A channel taken from a named
    timer in a separate statement (`deadline := timer.C`, then `<-deadline`) is
    not recognised and needs review. Nor is a timer call split over lines with a
    comment after its opening parenthesis (`case <-time.After( // deadline`, the
    argument on the next line); it needs review too. In a structural pattern
    `...` also reaches nested blocks. So the bodies of the deadline `if` and of
    the `if` after the loop are matched with ellipsis metavariables
    (`$...BEFORE`), which do not, and the body of an arm is told by its gofmt
    indentation. The failure call in an arm is therefore found by text: a block
    comment or a multi-line raw string that holds such a call at the body's
    indentation is reported even in the timer arm of a correct probe, and such a
    site needs review.
  - Rust, in `crates/`: `recv_timeout(..)` followed by `.expect(..)` or
    `.unwrap()`, on any receiver; `assert!(rx.recv_timeout(..).is_ok())` and
    `assert_eq!(rx.recv_timeout(..).is_ok(), true)`, only on a plain dotted path
    written on one line, such as `rx` or `self.rx`. In `assert_eq!` the literal
    `true` must be the whole second argument: `true ^ x` may be a probe and is
    not reported. An assertion on any other receiver, such as `receivers[0]` or
    `rx.lock().unwrap()`, needs review. So does a receiver split across lines,
    as rustfmt may write `assert!(self` / `.rx` / `.recv_timeout(..)`, and a
    wait hidden by a comment: between `recv_timeout(..)` and the `.expect(..)`,
    `.unwrap()` or `.is_ok()` after it, or inside an assertion's parentheses
    before the wait or directly after its `.is_ok()` or `true`. A nested block
    comment (`/* outer /* inner */ ... */`) is skipped only up to its first
    `*/`, and a raw byte string holding a quote (`br#"" ..."#`) is not treated
    as inert text, so a wait written inside either can be reported and needs
    review. If either leaves an unpaired quote, it can also hide a real wait
    that follows it, up to the next quote and again after later strings. The
    rule is a regex, because the pinned Rust parser misreads method chains
    inside macros.

  A probe that expects no event until its timer fires is correct and is not
  reported. Known limits, which need review: a failure reported through a
  channel or an error variable; a failure in a block nested in the timer arm, in
  the deadline `if` or in the `if` after the loop; a context that is only the
  test's own timer, in a `select` or in `Await(ctx)`; a retry counter with a
  sleep; a timer or deadline checked in any other form; a condition variable
  (`wait_timeout*`), whose result is a value the test checks later, so the wait
  alone does not tell a bound from a probe; waits in C++, Python and JavaScript.
  In Go a variable declared from a timer counts as a timer for its whole scope,
  so a receive from it is still reported after the variable is reassigned from
  another `time.Time` channel.

  There is no rule for a short time-to-live that a test expects to be still
  fresh. It would report correct tests that only expect expiry or override the
  value, and it cannot compute a value that comes through a variable or from the
  cascade of defaults.

- `semgrep/tests/` - regression fixtures for `ci-versions.yml`,
  `financial-types-rust.yml` (Rust and Python generator sources),
  `financial-types-go.yml` (Go), `financial-types-cpp.yml` (C++),
  `financial-types-python.yml` (Rust and Python stubs, including quoted wrapper
  annotations), `js-binding-arguments.yml`, `fallbacks-rust.yml`,
  `async-exceptions-cpp.yml`, `resolve-once-rust.yml`, `naming.yml`,
  `unknown-keys-js.yml` and `wall-clock-bounds.yml` (Python, C++, Go and Rust),
  plus comment-width fixtures for `text-style.yml`. `errors-go.yml` has no
  fixture. `just check-semgrep` runs `semgrep --test` over them after the
  repository scan; they hold deliberate violations.

## The agreement markers

Two markers, each named after what it approves, both read from the line directly
above the construct.

`identifier-in-rendered-message` matches the identifier type names as well as
the variable spellings, so a type that renders itself - a `Display`, a
`__repr__` - lands in the gate and is marked in place:

```rust
// identifier(approved): the repr of the identifier type is the identifier
format!("AccountId(value={:?})", self.value())
```

Defining those away in the rule instead would take every literal mention of an
identifier type out of the gate along with them.

`unapproved-fallback` and `unapproved-catch-all` do not forbid the construct.
They forbid an _unagreed_ one. Agreement is recorded on the line directly above,
in the comment syntax of the language:

```rust
// fallback(approved): unbounded by design, the caller rejected a stale book
let age = quote.age().unwrap_or(Duration::ZERO);
```

Directly above is literal: both rules read the raw text and look at exactly one
preceding line, so a marker wrapped over two lines leaves the rule firing. Keep
it on one line, or put the explanation in the lines above the marker.

`panic-on-reachable-path` takes no marker. It needs the syntax tree to keep
inline `mod tests` blocks out of scope, and the scanner drops comments before
the tree is built, so a marker there would be invisible and silently
ineffective. An approved exception is recorded instead by naming the file in
that rule's `paths.exclude`, with the reason - a decision that shows up in the
diff.

The marker records a decision that was taken. It never silences a false
positive: a rule that fires on correct code is narrowed instead, in the rule
file, with the reason in a comment.

When the scanner misreports one specific construct, that narrowing can be a
signature-level `pattern-not` inside the rule. It records the exception beside
the rule itself, where the diff shows it, without widening the exemption.

## Operation snapshots

`resolve-once-rust.yml` requires policy paths to read the operation account,
group and currency through their context. Registry reads are limited to the
shared snapshot resolver, public administrative/accessor implementations and the
live group-block predicate. Payload account reads are limited to engine entry
points and standalone context construction. Inline and dedicated tests remain
test sites. The rule has no baseline; its positive and negative fixtures run in
`check-semgrep`.

The per-call cache rule matches `.iter().find(...)`, `.iter().find_map(...)` and
`.iter().position(...)`, including collection aliases. Its scope is the cache
module, excluding test code. Instrument, quote and service lookups use keyed
maps; an unbounded scan there makes retune sweeps quadratic. Keyed lookup
complexity also remains a source-review invariant: this targeted rule is not an
exhaustive complexity check.

## The baseline

Bringing the whole repository to zero is not the goal, and never was. Existing
code is worked out of the gate as development reaches it. The instrument is
file-granular: a baseline entry suspends its rule for the whole listed file,
code added to it later included, until the entry is cleared. That is the price
of this mechanism, and the reason the list has to stay short.

A file that carries pre-existing findings is listed in that rule's
`paths.exclude` under a `# Baseline:` comment that names the pending work in
words and, in one line, what is actually wrong. The entry is a debt, not a
verdict: it says the code was never reviewed against the rule, not that the
construct was approved.

Two rules follow from that.

- **A file leaves the list when the work reaches it**, and only then. The
  finding is resolved the way the rule prescribes - an explicit refusal, or a
  marker recording the decision - and the line is deleted in the same change.
- **The list never grows for new code.** A finding in a file that is not on the
  list is a defect in the change that produced it. Adding a line to make it go
  away is the one move this whole mechanism exists to prevent.

The exclusions live in the rules rather than in the repository-root
`.semgrepignore` on purpose: that file removes a path from every rule at once,
and a file with one unagreed fallback still has to answer to the other rules.
