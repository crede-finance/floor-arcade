# Contributing to Floor Arcade

Tell us which puzzle you tried, what you expected and where the rules became
unclear. Include the UTC date for a daily and the terminal size for a layout issue.

## Build and verify

Use current stable Rust with edition 2024. The workspace requires Rust 1.100
or newer. On Debian or Ubuntu install `pkg-config` and `libasound2-dev`.
Node.js runs the offline browser regression suite.

| Command | Purpose |
| --- | --- |
| `cargo run --locked` | Play Wick Shift |
| `make last-bid` | Play Last Bid, optionally with `ARGS="--duel --shift 2"` |
| `cargo test --locked --bin last-bid` | Check Last Bid controls, saves, layouts and two-player handoff |
| `cargo test -p floor-engine` | Iterate on the loan rules and puzzles |
| `make check` | Format check, Clippy, workspace tests and browser regressions |
| `make build` | Build both optimized executables in `bin/` on Unix |
| `make audit` | Check Cargo.lock against RustSec with cargo-audit |

There are no mandatory commit hooks. Run focused tests during development
and `make check` before opening a PR. CI audits dependencies and runs native
tests and packaging on Linux, macOS and Windows. A push to main with a new
stable version in the root Cargo.toml triggers a release after all four builds
pass. The first push with the manifest also qualifies. The release job creates
the corresponding tag at the tested commit, with one archive per game per
platform and SHA-256 checksums for all eight.
Existing tags are skipped. A manual run on main can retry an unreleased version.

## Reading the engine

`cargo doc --workspace --no-deps --open` builds the annotated API. Start
with [the round example](crates/engine/src/lib.rs) to see how to stage a
swap. The [auction example](crates/engine/src/auction.rs) follows a standing
bid from grace to recovery. Both examples run in the test suite.

The [Last Bid engine](crates/engine/src/last_bid.rs) moves from promises to
fills, inventory, and a final receipt. Keep the [recorded quotes](crates/engine/src/last_bid/practice.rs)
separate from the fictional shifts. The [solver](crates/engine/tests/last_bid.rs)
enumerates both endings for every affordable decision. Verify the same
paths in the [terminal client](src/bin/last-bid/main.rs) at 64 × 24 and
120 × 24, including a duel. Keep the first receipt private until both players finish.

[The shared renderer](src/display.rs) measures terminal cells before applying
[the palettes](src/theme.rs). The browser mock is the color reference.
Keep its CSS tokens and the Rust palette test in sync. After Wick Shift visual changes,
record `assets/hero.gif` from the terminal using a fresh save and a past UTC
daily. At 120 columns, show the practice wick on the menu, a role filter
in board select, a pending swap, both example wicks in the Field Guide,
the Loan Desk, a Dutch auction receipt and both strike screens. Show
the stacked replay at 80 × 32, then widen the same terminal to 120 columns for
the side-by-side comparison. Capture `assets/steal-the-bounce.png` from the
untouched first board in Phosphor at 120 × 32. Keep campaign solutions out of the recording.

The [wide menus](src/view/cabinet.rs) share [puzzle previews](src/view/previews.rs).
Only draw a starting week when it is public. Verify that changing the hidden
bell leaves the preview unchanged. The [practice example](src/view/demo.rs)
should finish immediately with `--still` and never count as an attempt.

The [wide layouts](src/view/wide/mod.rs) share the same 120-column
breakpoint. The Loan Desk and Field Guide have separate cursors so inspecting
a low never stages a swap or spends a hint. Keep the two possible bells
indistinguishable through the last candle. Render receipts from the submitted
[desk outcome](crates/engine/src/desk.rs) so a late put cannot enter the
cash available at sale. The [layout tests](src/view/tests/wide.rs) check
the intermediate heights where labels and spacing change.

The [bid chart](src/view/bidding.rs) previews each buyer in isolation.
Only submission resolves competition. The [strike chart](src/view/strikes.rs)
receives the public `Outlook` so it can draw the forecast or both possible
prices without seeing the chosen ending. Check resizing at 119 and 120
columns with a selection in progress.

The [price diagrams](src/view/plot.rs) reserve a separate row for the sale
line. Check both the crossing in Practice and a low just above the line at
64 × 24. A safe low must stay visibly above the threshold, even if the gap
is a few cents. The arrow keys should inspect a day without staging a move.
In the [wide planner](src/view/planner.rs), check the first sale on the
reordered week. The second swap compares against the first staged week.
Both closing prices must remain possible until the bell.

[The menu score](src/sound/score.rs) generates one sample at a time. The
audio tests exercise a whole loop and its fade without opening a device.

## Rust design

- Keep loan arithmetic, puzzle rules, round transitions and scoring in
  [floor-engine](crates/engine/src/lib.rs). Pass dates and decisions into
  that library. Other clients can drive the same rounds without a terminal.
- Keep clocks, keyboard input, display, audio and storage in the terminal clients
  and their [shared library](src/lib.rs).
  Preserve terminal restoration on exit. Sound and persistence failures
  should leave the game playable.
- Represent mutually exclusive states with enums. Use domain types for
  amounts and choices, exhaustive matches for decisions, `Option` for absence
  and `Result` for failures. Prefer iterator transformations and pure functions
  where they clarify intent. Use small explicit loops for stateful searches.
- Use integer micro-USDC. Round for display only, except for protocol rounding
  at the accounting boundary. Comments should explain business rules and
  invariants that the types cannot express.
- Keep puzzles solvable with progressive hints that teach without revealing
  the winning keys. Exercise new paths through both the solver and keyboard.
  Check small terminals and reveal timing. Explain protocol simplifications.
- Simulation only. Never request keys, seed phrases, funds or wallet access.
  Never send transactions. Label synthetic inputs and avoid financial advice.

## Pull requests

Open an issue first for larger changes. Keep each PR to one logical change
and use [Conventional Commits](https://www.conventionalcommits.org/).
Include the lockfile when dependencies change. Leave build artifacts out.

Contributions are licensed under section 5 of the [Apache License 2.0](LICENSE).
