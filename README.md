# Floor Arcade

Two offline terminal games about [Floor](https://github.com/crede-finance/floor).

| Game | Play from source | Your job |
| --- | --- | --- |
| [Wick Shift](docs/wick-shift.md) | `cargo run --locked` | Rearrange a week of prices and play both sides of a loan. |
| [Last Bid](docs/last-bid.md) | `cargo run --locked --bin last-bid` | Bid against other buyers and keep enough cash for the next auction. |

## Press start

[Releases](https://github.com/crede-finance/floor-arcade/releases) are where the
macOS, Linux and Windows builds go. Extract the archive for your game and
run `./wick-shift` or `./last-bid`. On Windows run `.\wick-shift.exe` or
`.\last-bid.exe`. The source commands above use stable Rust.

Linux builds need `pkg-config` and the ALSA development headers, available as
`libasound2-dev` on Ubuntu. Both games start at 64 × 24 and have wide
layouts at 120 columns. They share five themes and keep separate saves.
All trades are simulated. Only Last Bid practice uses recorded quotes.
Neither game needs a wallet, account or network connection to play.

## Last Bid

**You found an exit for 20 tokens. Would you buy five more?**

Try **P** for a routing puzzle built from recorded wNVDAx quotes. Then take
a seat at the auction desk. Two loans default together. Commit 95% or 97% of
settlement, or pass. Sell locally, bridge inventory, or hedge the crossing.
A third lot arrives before the bridge clears.

Play three shifts solo or press **D** on a shift to challenge someone at the
same keyboard. Both players get the same market. The higher score wins, and
your weaker ending sets your score.

## Wick Shift

**Can you steal a rebound without changing where the price ends up?**

In **Wick Shift**, you get seven days of price moves and a loan against 50 tokens.
Rearrange the week so a dip forces a margin sale just before the price recovers.
Then switch sides and try to keep the tokens.

![Wick Shift in five terminal themes. Change a wick in the Field Guide, inspect a loan, time a Dutch auction bid and watch both loans play out side by side.](assets/hero.gif)

The same dip can’t end a [Floor](https://github.com/crede-finance/floor) loan.
You paid for time. What was it worth? Choose a put before seeing the week,
compare the two bills, then take the lender’s seat when a borrower walks away.

### Wick Shift controls

- **Enter** starts practice or continues your campaign. **?** explains the rules. **H** gives a hint.
- **← →** inspect a day for free. Press two day numbers to swap their moves and wicks.
- **B** opens the 12 puzzles. **Tab** filters by role. **D** plays today's UTC challenge.
- **T** cycles Amber, ANSI BBS, CGA Neon, Teletype and Phosphor. The game remembers your choice.
- **J** toggles the original menu music. **S** mutes all audio, including the chimes.
- **C** prints a shareable card and keeps your session open.

Follow the price down to **▼** and back to the **◆** close. An **X** on the
dashed sale line marks the moment margin sells, even on a day that ends higher.

At **120 columns or wider**, watch the practice wick cross the sale line
on the title screen. Press **B** and use **↑ ↓** to preview each puzzle’s
goal, moves and scoring before you play.

On a wide price board, press **Space** to pick a card. Use **← →** to see how
its low would change on another day. The week on the left stays put until
you press **Space** again to stage the swap. **U** undoes it.

Try **?** on that board. Use **↑ ↓** in the Field Guide to make the wick
deeper or shallower without changing the close. Watch the **X** appear and
disappear. Press **V** for the Loan Desk and use **↑ ↓** to inspect your
own week, day by day. Neither costs a hint. **Enter** returns to your draft.

On wide terminals both loans replay side by side. Margin candles fade after
a sale while Floor follows the tokens through expiry. Open **V** again to
compare financing costs and see how much of the rebound you missed.
At **80 × 32** the charts stack.

| Role | Your challenge |
| --- | --- |
| Play the villain | Force a sale on a wick or wipe out the surplus in a Dutch auction. |
| Save margin | Keep every low above the sale line, sometimes with two swaps. |
| Inside Floor | Balance cash and coverage, price the full position, or decide whether to repay, rebuy or fund. |

A solve earns a star. The second rewards the lowest eligible financing cost,
then the fewest swaps, or the best decision on a desk puzzle. Earn the third
by doing it on your first attempt without a hint. Best scores stay on your machine.

[Wick Shift guide](docs/wick-shift.md) · [Last Bid guide](docs/last-bid.md) · [Floor lightpaper](https://github.com/crede-finance/floor/blob/main/LIGHTPAPER.md) · [Contributing](CONTRIBUTING.md)

## More experiments

The [browser prototype](docs/reference/README.md) explores four other games.
HOLD puts two loans on the same candles. DESK prices protection, GAVEL runs a
Dutch auction and BOOK puts your lending decisions to the test.
Open `docs/reference/floor-arcade-mock.html` locally to try them.

![HOLD, DESK, GAVEL and BOOK in the separate browser prototype](assets/floors.png)

[Apache License 2.0](LICENSE)
