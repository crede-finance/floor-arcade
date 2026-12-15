# Wick Shift

## Start with one card

A day opens at \$180. Its card says `+5` with a wick of `↓25`. The price
closes at \$185, but first it dips to \$155. A margin loan with a \$158 sale
line is gone before the recovery.

```text
$185                             +-- CLOSE
                                /
$180    OPEN --+               /
               |              /
$158    LINE --X-------------/------
               |            /
$155           +-----------+    LOW
```

Add the move to the open for the close. Subtract the wick from the **lower**
of the open and close for the low. Each close becomes the next open. Swapping
days moves the wick along with its card. The sum of the moves stays fixed.

**Practice** keeps three cards from the start of a week. Keep every low
above the sale line. **Steal the Bounce** flips the goal. The first low
that forces a sale must recover above the line by that day's close.

![The opening board in Phosphor. The week is on the left. The enlarged day four wick stops $10.33 above the sale line.](../assets/steal-the-bounce.png)

Follow the path from the opening price on the left. **▼** marks the bottom
of a wick and **◆** marks the close. Only the first touch of the dashed sale
line sells the tokens. Look for an **X** there. On ASCII terminals, `v` and
`*` mark the wick low and close.

The highlighted day starts on the first sale or, if the loan survives,
the closest low. The readout shows the exact gap even when a few cents
make the difference. Use **V** to check how the sale line rises with interest.

## Controls

| Key | Action |
| --- | --- |
| Enter | Begin practice or resume, lock an offer, submit a plan, skip a replay or advance |
| P / B / D | Practice, board list or UTC daily |
| Tab, arrows, Enter | Filter the board list by role, highlight a puzzle, play it |
| Up / Down, K or offer number | Highlight a quote or a desk decision before committing |
| Two day numbers | Trade their moves. A second pair is allowed when the counter says so |
| Left / Right, Space | Inspect a day for free, then pick it. Pick another to swap the two cards |
| U or Backspace | Cancel the first pick or undo one swap |
| ? / H / V | Read the rules, ask for a progressive hint or inspect the loan |
| R | Restart. Reopening offers after seeing the path uses an attempt |
| C | Print a spoiler-free card. Enter returns to the game |
| T | Cycle the five color themes |
| J / S | Toggle menu music separately or mute all audio |
| M / Q | Open the menu or confirm quitting |

After a miss you can press a number immediately. The first key counts toward
your new plan or quote. You can scroll long panels with the arrow keys.

## Set up the cabinet

Try `wick-shift --theme amber` in a true-color terminal at 80 × 32 or larger.
Use `bbs`, `cga`, `teletype` or `phosphor` for the other palettes.

At **120 columns** or more, use **↑ ↓** on the main menu to preview a game.
On a new campaign, watch day two of practice. Margin sells at the **X**.
Floor still holds the tokens when the price recovers. Press **Enter** at
any point to play. Once you solve a campaign board, **Continue** previews
the first unsolved puzzle.

Press **B** to browse the campaign. **Tab** cycles through roles. On a
wide screen, the board numbers stay in place and the arrows skip dimmed
rows. The right pane shows the goal, the starting conditions and what
you control. On a narrower screen the list shows only matching puzzles.

On wide price boards, the week and a close-up of one day sit side
by side. The two charts have different price scales. Follow the numbers
to see how close the low came to a sale.

1. Press **Space** to pick the highlighted card. Use **← →** to try it on
   another day. **IF SWAPPED** shows the new open, low and sale line. The
   week on the left stays put while you explore.
2. Read **Low − line**. A positive gap means the low stayed above the line.
   Zero or a negative gap triggers a sale if the loan is still open.
3. Press **Space** again to stage the swap. **WAS** and **NOW** compare
   the same card before and after the move. **U** cancels a pick or undoes
   the last swap. Only **Enter** submits the plan.

Two day numbers still stage a swap directly. Narrower terminals show the
selected day's details below the week. Resizing keeps your picks.

### Explore without spending a hint

On a wide screen **?** opens an illustrated Field Guide for the current
decision. On a price board, use **↑ ↓** to switch the example low between
\$155 and \$160. The sale line stays at \$158. Both days close at \$185,
but only one costs you the tokens. **H** reveals one clue at a time.

Press **V** to open the Loan Desk. Before locking a strike, you can check
the highlighted offer against the forecast or both possible bells. Once
you have a week, **↑ ↓** selects a day in the table. The chart below it
tracks the low against that day's sale line. **OUT** means margin sold
on an earlier day. Press **Enter** to return with your picks intact.
On narrower screens **↑ ↓** scrolls long panels.

### Compare choices and outcomes

Use **↑ ↓** to compare choices before pressing **Enter**.

- **Dutch auction** — Follow the dashed bid line to **◆**, then down to
  the time in minutes and seconds. That's the first moment the ask is low
  enough. Another buyer could take the lot first. A bid below the minimum
  never meets the ask.
- **Strike selection** — The horizontal axis shows the token price at
  expiry. The vertical axis shows the put payout for all 50 tokens. Move
  the strike to see the premium, cash today and financing cost change.
  Two **◆** marks show two possible endings. A bracket shows a continuous
  forecast range. The final price stays hidden while you compare offers.
- **Credit Committee** — Check whether all 100 puts are available. Follow
  the timeline to see which funds can reach the vault when the lot sells.
  The receipt separates proceeds at sale from a possible late put payment.
- **Headroom** — Compare the small trade quote with the premium for 100
  puts. The bar shows the 5% buffer. Follow the remaining 95% down through
  interest and premium to see how much you can actually spend.

On a wide replay, both charts advance together. On a two-ending board,
each chart marks both possible prices with **?** until the closing bell.
The **`<*>`** marks the actual print. The Loan Desk now includes the payout
and both financing costs.

Resize the pane on the results screen to compare the same replay. At 120
columns or more, margin sits on the left and Floor on the right. Narrower
panes stack the charts. When there’s too little height to stack them, as at
64 × 24, you get a single price path and both financing costs.

Both charts use the same price scale. The dashed line is the sale threshold.
The double line marks the put strike. Faded margin candles show the prices
after a sale. The lost rebound or avoided decline appears separately from
the cost of borrowing. Press **V** for the detailed bill.

After all 12 boards, compare your best stars by puzzle and role. **C**
prints a card without your solution. **Q** pauses for confirmation.
Press **N** or **Esc** to keep playing.

Use `--still` to see the finished practice diagram and skip replay animations.
The score loops on the main menu and fades when play starts. `--no-music`
keeps the game chimes. `--mute` starts without opening an audio device.
The T, J and S keys save your choices alongside your stars. Launch flags
apply to the current session.

Use `--ascii` for a font without box drawing or block characters. `--mono` or
a nonempty `NO_COLOR` starts without colors. You can enable them explicitly
with T or `--theme`. Older terminals may approximate the RGB values.

## Compare the bills

Margin sells at the first daily low that reaches 80% loan-to-value. The
line is accrued debt divided by 0.8 times the 50-token quantity. The sale
executes at that line. Financing cost is interest through the sale day
or through expiry if held. The missed rebound is the price move after the
sale times 50. It is separate from interest. This model omits penalties and
slippage. The browser HOLD experiment uses a different margin model.

Floor charges simple interest at 10% APR for all seven days, rounded up once
to a millionth of a dollar. Price alone cannot force a sale during the term.
The borrower repays from separate funds to reclaim the tokens. On the price
boards the put settles in full. You cannot sell it during the week.

```text
Cash now       = principal - premium
Put payout     = tokens x max(strike - expiry price, 0)
Financing cost = interest + premium - put payout
```

A negative financing cost means the put paid more than interest and premium
combined. The tokens may still have lost value. Picking a strike before
the week makes this a bet on the ending. A perfect replay is hindsight.

Most margin comparisons use \$6,300 principal for both loans. **The Squeeze**
fixes Floor cash at \$6,250 instead. Covering the premium requires more principal
and raises the comparison loan's sale line. **Headroom** borrows the maximum.
The 5% buffer limits principal **plus interest** to 95% of tokens times strike.
A small screen quote can understate the premium to cover the full position.

## When the borrower defaults

Repayment stays open through six hours after expiry. After grace, a settled
put lets the market start a Dutch auction at 105% of the settlement reference.
If still unpaid and unsettled after 24 hours, it can open against the strike.
The reference stays fixed. The ask falls to 50% and stays there. The protocol
example in Credit Committee uses six hours. The three bidding puzzles compress
the descent to 55 minutes to make whole-dollar price steps easy to read.

Buyers wait for the first affordable ask, bidding for the entire lot. The
rival wins a tie. The **◆** on the descending ask shows when your bid could
fill if the lot is still available. Limits simulate willing buyers, not orders stored on-chain.
An unsold lot leaves principal outstanding. Even a paid put waits for a sale.
At resolution the vault takes principal, then interest. The borrower gets
the surplus. A later put first covers any remaining vault claim.

A defaulter who wins the auction gets the tokens back. Compare the sale less
surplus against the full repayment less the put. A rival can win instead.
The lending and bidding choices are simulations of economic incentives.

## Stars and daily challenges

One star marks a solution. Two reward the lowest eligible financing cost,
then the fewest swaps. On the desks the second star rewards the best decision.
A first-attempt solution at that standard without **H** earns three.
**?** and **V** are free. Restarting a solved board begins a fresh run.
Only your best result is saved. Practice is unscored.

**Two Futures** and **Closing Bell** show both possibilities before funding.
Your choice must cover the downside and keep the margin loan safe in both.
An extra print after day seven sets the actual payout and score. It stays
the same through retries on a given UTC date. The daily also shuffles the week.

```sh
wick-shift --board 3
wick-shift --daily --date 2026-12-15
wick-shift --practice --mute --mono --still
```

The terminal uses the local application data directory for `progress.json`.
Use `--save PATH` for a separate profile. No scores leave the machine.

[Explore the underlying loan](https://github.com/crede-finance/floor/blob/main/LIGHTPAPER.md) · [Back to Floor Arcade](../README.md)
