# Last Bid

Two loans default at once. You can buy both lots, but another auction is
coming. How much cash will you still have when it opens?

Run `./last-bid` or `.\last-bid.exe` in a terminal at least 64 columns wide
and 24 rows tall. At 120 columns the desk and the market sit side by side.
In a source checkout, use `make last-bid` or `cargo run --locked --bin last-bid`.

## Five more?

Press **P** to practice. Imagine you paid 97% of a HyperCore spot bid for 20
wNVDAx. Use **← →** to compare selling through HYPE with sending five tokens
directly to USDC and the other 15 through HYPE. **Enter** locks the route.

Before you can sell, someone offers you five more. The screen shows what
five would fetch on their own. But you already have tokens headed through
those pools. How much does adding five actually increase the sale proceeds?
Choose **Pass** or **Buy** and press **Enter** to see the trade ticket.

<details>
<summary>Check the practice numbers</summary>

The exercise uses Uniswap v4 quotes from Elysium block 25,509,207 on
15 December 2026 at 22:52 UTC. A nearby HyperCore NVDAX/USDC snapshot
showed 31.29 tokens bid at \$119.85. The purchase at 97% of that bid is
hypothetical. The spot bid is a benchmark for this exercise.

| Exact input | Quoted USDC out |
| --- | ---: |
| 5 direct | 587.601944 |
| 5 via HYPE | 591.072383 |
| 15 via HYPE | 1,752.366247 |
| 20 via HYPE | 2,311.340309 |
| 25 via HYPE | 2,423.620740 |

Every quote starts from the same pool state. The direct and HYPE routes use
different pools. Two sales through HYPE share depth, so the game quotes
their combined size once.

The 20 tokens cost \$2,325.09. Selling all 20 through HYPE loses \$13.75.
The split earns \$14.88. Five more would earn \$9.80 alone, yet adding them
to the split changes the total to a \$7.42 loss. Pool fees and price impact
are included. Gas, financing costs and execution risk are excluded. These
are gross results from recorded quotes. No trades were executed.

</details>

Practice is unscored. **R** retries it. **Enter** on the ticket opens shift 1.

## Work a shift

Press **1**, **2** or **3** at the menu. Each shift starts with \$1,200 and
uses fictional prices, rivals and fills. There is no timer. Replay a shift
and the same decisions produce the same results.

### 1. Commit cash

**↑ ↓** or **Tab** selects A or B. **1** passes, **2** promises 95% of the
settlement price and **3** promises 97%. Press **Enter** to lock both.
You see rival ranges before locking. The exact bids and settlement follow.

Each promise covers all five tokens. The desk reserves enough for a
settlement as high as \$125 per token. That ties up \$593.75 at 95% or
\$606.25 at 97%. You cannot promise the same dollar twice.

The higher bidder buys the whole lot at their own percentage. A tie goes
to the rival. Unused reserves return immediately. Each promise costs \$1
at the end of the shift, even if you lose the auction. These advance
commitments are a game rule. Lot C uses Floor's Dutch auction curve.

### 2. Sell or bridge

When A and B default, both puts have settled. The desk pays only for
lots it wins. Choose an exit and press **Enter**.

| Key | Exit | Cash available for C |
| --- | --- | --- |
| **1** | Sell all inventory locally | Add the full local quote. Ten tokens can move the price more than five. |
| **2** | Bridge five for 24 hours | Add only the local proceeds from any excess inventory. |
| **3** | Bridge five and short five | Also set aside \$100 of margin until delivery. |

The short opens after purchase at the settlement price. Its result is five
times the opening price minus five times the covering price, less \$5 in
costs. The delivery columns already include this result on the hedged row.
The game assumes the short stays open and margin returns at delivery.
The buyer's short is separate from the borrower's put.

### 3. Bid on C

An older loan reaches its auction while your bridge is still pending.
Its put has yet to settle 25 hours after expiry, so the auction uses the
\$120 strike as its reference. The ask starts at 105% of reference.
After 72 minutes the price is 94%, or \$564 for the whole lot.

Compare the fresh local exit with the ask. **1** passes. **2** buys and
resells immediately. Press **Enter** to close the shift. You must cover
the entire ask with available cash before resale.

### Read the receipts

The desk adds local and delivered proceeds, the short result and any C
resale spread, then subtracts purchases of A and B and reservation fees.
It runs that calculation twice, for a selloff and a rally. **The lower
profit is your score.** Meet the target in both endings to earn a star.

Press **V** to follow the loans separately. For A and B, sale proceeds and
put payments go to the vault up to the amount due. The borrower gets any
surplus. If you bought C, its \$564 sale leaves \$6 due. The late \$30 put
covers that gap and returns \$24 to the borrower. If you passed, C stays
listed. The put is held, principal remains outstanding and no loss has
been realized. None of the put goes to the auction buyer.

## Two players, one keyboard

Highlight a shift and press **D**. From practice on the menu, **D** picks
shift 1. Play privately, then pass the keyboard when the handoff appears.
Player two presses **Enter** and gets identical cash, rivals, quotes and
endings. Both receipts appear after the second turn. The higher score wins.
Equal scores tie. **Tab** switches players on either receipt. **R** starts
a rematch. Duels leave solo records alone.

## Keys and options

| Key | Action |
| --- | --- |
| **?** | Open the field guide. Use **↑ ↓** to scroll and **Enter** to return. |
| **H** | Reveal up to three hints for the current decision. |
| **R** | Restart a solo shift or practice, or replay a finished duel. |
| **M** or **Esc** | Return to the menu, abandoning the current run. In a panel, close it first. |
| **C** | Print a completed shift card to terminal scrollback. |
| **T** | Cycle Amber, ANSI BBS, CGA Neon, Teletype and Phosphor. |
| **S** / **J** | Toggle audio / toggle menu music from the title. |
| **Q** | Ask to quit. Confirm with **Y** or **Enter**. |

```sh
./last-bid --practice
./last-bid --duel --shift 2
./last-bid --shift 3 --theme phosphor --no-music
./last-bid --ascii --mono --mute --save ./last-bid.json
```

With Cargo, put options after `cargo run --locked --bin last-bid --`.
The game remembers solo bests and preferences in its own local
`progress.json`. Use a separate `--save` path for a fresh desk. An unreadable
profile leaves the session playable without overwriting the file.
