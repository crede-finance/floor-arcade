# Floor Arcade

One loan, seen from each side. Choose a role or press **Enter** for First Steps.
All prices, auctions and payments are simulated. The games work offline without a wallet.

```sh
make play
```

![Floor Arcade menu, practice, dealer and daily screens](assets/hero.gif)

## Borrower · Wick Shift

Get cash against your stock and keep the tokens. In **First Steps**, pick two days
to swap, then press **Enter**. Keep the ordinary loan above the sale line.
Later you choose how much protection to buy, compare two possible endings
and decide whether to repay. **Today** opens a different borrower puzzle each UTC day.

## Dealer · Last Bid

Buy the stock after a missed repayment and sell it for more. Start with **Warm-up**.
Compare selling 20 tokens in one pool with splitting the sale. Then bid on two
lots, sell what you win and decide whether you can afford a third.
Try four auctions on **HyperCore** or challenge a second player on one keyboard.

## Lender · Wick Shift

Get back what you lent. In **Paid in Full**, pick the sale price that repays
you exactly. In **Perfect Storm**, work out what a particular loss would take.
In **Credit Committee**, choose a loan that can repay you even if the put is late.

## Extra · Trader

Bet against an ordinary loan outside Floor. In **Steal the Bounce**,
arrange a dip that sells the stock before it recovers.

![Steal the Bounce in Phosphor](assets/steal-the-bounce.png)

## Start a specific game

```sh
make play ARGS="--list"
make play ARGS="two-futures"
make play ARGS="daily --date 2026-12-15"
make play ARGS="hypercore"
make play ARGS="last-bid-2 --duel --code 42"
```

**M** returns to the role menu. **Esc** goes back. **?** explains the current game.
**H** reveals the next hint where offered. **T** changes the palette, **S** toggles
all sound and **J** cycles music through all, menu and off. **Q** asks before quitting.
Your two progress files stay separate. Use `--save-dir DIR` to try a fresh pair.

## Install and run

Use stable Rust 1.100 or newer. On Debian and Ubuntu install `pkg-config`
and `libasound2-dev`. Run `make build` for `bin/floor-arcade` or
`cargo run --locked --release` to play without Make. Add `DEBUG=1` to
`make play` for a debug build.

[Release archives](https://github.com/crede-finance/floor-arcade/releases)
contain one program per platform. Extract the archive and run `./floor-arcade`
or `.\floor-arcade.exe` on Windows. Use `floor-arcade --list` for all names.

Minimum size is 64 × 24. Wide layouts start at 120 columns.
Use `--mono --ascii` for plain text, `--still` to skip motion,
`--mute` for silence or `--no-music` to keep only sound effects.

[Wick Shift guide](docs/wick-shift.md) · [Last Bid guide and recorded quotes](docs/last-bid.md) · [Screens](docs/previews/README.md) · [Contributing](CONTRIBUTING.md) · [Floor lightpaper](https://github.com/crede-finance/floor/blob/main/LIGHTPAPER.md)

The [separate browser prototype](docs/reference/README.md) explores four more
loan scenarios. Open `docs/reference/floor-arcade-mock.html` locally to try them.

[Apache License 2.0](LICENSE)
