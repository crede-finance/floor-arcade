# Contributing to Floor Arcade

Tell us which puzzle you tried, what you expected and where the rules became
unclear. Include the UTC date for a daily and the terminal size for a layout issue.

## Build and verify

Use current stable Rust with edition 2024. The workspace requires Rust 1.100
or newer. On Debian or Ubuntu install `pkg-config` and `libasound2-dev`.
Node.js runs the offline browser regression suite. On macOS, Cargo also
uses Python 3's standard library to exercise both games in disposable
terminals. These tests run muted and use temporary saves.

| Command | Purpose |
| --- | --- |
| `make play` | Open Floor Arcade. Pass a game name in `ARGS`, such as `ARGS="last-bid-2 --duel"` |
| `make play DEBUG=1` | Run a debug build with the same options |
| `cargo test --locked --bin floor-arcade` | Check menu, controls, saves, layouts and two-player handoff |
| `cargo test --locked --test terminal` | Check Ctrl-C, terminal restoration and hangups in both games on macOS |
| `cargo test -p floor-engine` | Iterate on the loan rules and puzzles |
| `make check` | Format check, Clippy, workspace tests and browser regressions |
| `make build` | Build the optimized executable in `bin/` on Unix |
| `make audit` | Check Cargo.lock against RustSec with cargo-audit |

There are no mandatory commit hooks. Run focused tests during development
and `make check` before opening a PR. CI audits dependencies and runs native
tests and packaging on Linux, macOS and Windows. A push to main with a new
stable version in the root Cargo.toml triggers a release after all four builds
pass. The first push with the manifest also qualifies. The release job creates
the corresponding tag at the tested commit, with one floor-arcade archive per
platform and SHA-256 checksums for all four.
Existing tags are skipped. A manual run on main can retry an unreleased version.

## Reading the engine

`cargo doc --workspace --no-deps --open` builds the annotated API. Start
with [the round example](crates/engine/src/lib.rs) to see how to stage a
swap. The [auction example](crates/engine/src/auction.rs) follows a bid from grace to recovery. Both examples run in the test suite.

The [Last Bid engine](crates/engine/src/last_bid.rs) moves from promises to
fills, inventory, and a final receipt. Keep the [practice quotes](crates/engine/src/last_bid/practice.rs)
separate from the fictional rounds. The [solver](crates/engine/tests/last_bid.rs)
enumerates both endings for every affordable decision. Run
`cargo test --locked -p floor-engine --test last_bid generated_markets -- --nocapture`
to see the counts for each round. Check that some markets require each
inventory size, some require giving up immediate proceeds to afford C,
and every fixed opening has a losing matchup. Verify the same
paths in the [terminal client](src/dealer/app.rs) at 64 × 24 and
120 × 24, including a duel. Keep the first receipt private until both players finish.

For [HyperCore](docs/last-bid.md#hypercore), run
`cargo test --locked -p floor-engine --test hypercore`. The [desk tests](crates/engine/tests/hypercore.rs)
exercise both inventory choices and all three instant delivery settings.
Check that a stock refill cannot pay for the same sale twice and that a native
sale only pays on delivery. Keep the three original rounds and existing saves playable.

## Screens and captures

Keep the [menu order](src/menu.rs) independent of the saved star slots.
The [terminal loop](src/main.rs) owns the terminal, audio and input. Both
clients return to the same menu. Test with a disposable `--save-dir`.
Use [layout tests](src/view/tests.rs) and [dealer tests](src/dealer/tests.rs)
to check 64 × 24, 80 × 32, both sides of 120 columns and 132 × 40.
Exercise ASCII, monochrome and static mode, including the third hint.

[The shared renderer](src/display.rs) measures terminal cells before applying
[the palettes](src/theme.rs). Keep the browser mock's color tokens and the
Rust palette test in sync. Refresh [previews](docs/previews/README.md) and
`assets/hero.gif` after visual changes. Record the role menu, a pending practice
swap, help, a bill, the lender sale and both put screens. Use a past daily for
the stacked and side-by-side results. Keep campaign solutions out of the recording.
Capture the untouched trader puzzle in Phosphor at 120 × 32 for
`assets/steal-the-bounce.png`.

The [put table](src/view/strikes.rs) compares public outcomes only.
[Prices](src/view/plot.rs) must stay visibly above the sale line even for
a gap of a few cents. Inspecting a day should never stage a swap or spend
a hint. Verify that changing the hidden final price leaves every frame
unchanged until the reveal. Use the submitted [desk outcome](crates/engine/src/desk.rs)
so a late put cannot enter the cash available at sale.

[The menu score](src/sound/score.rs) reuses the melody for its echo.
The [gameplay scores](src/sound/level.rs) mix 128 samples at a time in note
order. Frequently repeated notes share samples within a track. Reserve their
storage before playback and keep fades and volume changes in the
[stream](src/sound/music.rs) so they still respond to input on every sample.
Run `cargo test --locked --lib -p floor-arcade` to compare the optimized mix
with direct synthesis and check the full loops, fades, action cues and
[animation timing](src/feedback.rs) without opening an audio device.
Keep hidden results out of the sound and animation until the replay or
second player's turn is complete.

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
- Provide three hints per decision. Point to a number, explain the tradeoff,
  then give a move without exposing hidden prices. Exercise new paths through both the solver and keyboard.
  Check small terminals and reveal timing. Explain protocol simplifications.
- Simulation only. Never request keys, seed phrases, funds or wallet access.
  Never send transactions. Label synthetic inputs and avoid financial advice.

## Pull requests

Open an issue first for larger changes. Keep each PR to one logical change
and use [Conventional Commits](https://www.conventionalcommits.org/).
Include the lockfile when dependencies change. Leave build artifacts out.

Contributions are licensed under section 5 of the [Apache License 2.0](LICENSE).
