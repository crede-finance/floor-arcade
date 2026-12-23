# Last Bid

You are the **dealer**. Buy stock when a borrower misses repayment and
sell it for more. Run `make play`, choose **Dealer**, then **Warm-up**.
All trades are simulated and offline. No real money changes hands.

## Five more?

You already bought 20 stock tokens. Decide how to sell them on Elysium.
Compare using the HYPE pool with splitting the sale between two pools.
Then decide whether to buy five more **before** selling the first 20.
Compare the extra sale proceeds with the extra purchase price. Each
additional token can fetch less in a pool.

This unscored warm-up uses recorded quotes, separate from a Floor loan.
**R** retries. **Enter** on the ticket takes you to the first dealer round.

<details>
<summary>Check the practice numbers</summary>

The [practice table](../crates/engine/src/last_bid/practice.rs) uses recorded
Uniswap v4 pool quotes from Elysium block 25,509,207, mined on
15 December 2026 at 22:52:00 UTC. Replaying the five calls at that block
reproduced every amount below to six decimal places.

Only the reported HyperCore NVDAX/USDC spot bid of \$119.85 for 31.29 tokens
remains unverified. The original order book snapshot is unavailable.
The game assumes a hypothetical purchase at 97% of that bid.

| Exact input | Quoted USDC out |
| --- | ---: |
| 5 direct | 587.601944 |
| 5 via HYPE | 591.072383 |
| 15 via HYPE | 1,752.366247 |
| 20 via HYPE | 2,311.340309 |
| 25 via HYPE | 2,423.620740 |

To check the quotes independently, run these optional read-only calls
with Foundry's `cast` and an Elysium mainnet RPC that serves the historical
block. Each call prints the USDC amount in millionths first, then a gas
estimate. For example, `587601944` means 587.601944 USDC. The game itself
uses the recorded values and works offline.

```sh
quoter=0x379F556c5a748BD7Cc9baF0F7A344094Ac1814f5
stock=0x11265018bf2d5a99fb71efae73ad670203c1df44
usdc=0xb47c4c8f73f009cc0c0d3f92b388d13e293f0b65
zero=0x0000000000000000000000000000000000000000
hook=0xd4410c4cb192892320fa370367af7a98510e3de3
direct="($usdc,8388608,50,$hook,0x)"
via="($zero,3000,60,$zero,0x),($usdc,3000,60,$zero,0x)"
practice_quote() {
  cast call --rpc-url https://rpc.elysium.kinetiq.xyz --block 25509207 \
    "$quoter" 'quoteExactInput((address,(address,uint24,int24,address,bytes)[],uint128))(uint256,uint256)' \
    "($stock,[$1],${2}000000000000000000)"
}
practice_quote "$direct" 5
for size in 5 15 20 25; do
  practice_quote "$via" "$size"
done
```

Every quote starts from the same pool state. The direct and HYPE routes use
different pools. Two sales through HYPE share depth, so the game quotes
their combined size once.

The 20 tokens cost \$2,325.09. Selling all 20 through HYPE loses \$13.75.
The split earns \$14.88. Five more would earn \$9.80 alone, yet adding them
to the split changes the total to a \$7.42 loss. On the all-HYPE route,
the quote shows a sharp drop in available liquidity after 20. The last five add
only \$112.28 to proceeds against \$581.27 in extra cost. The total loss is
\$482.74, calculated before rounding. Pool fees and price impact
are included. Gas, borrowing costs and execution risk are excluded. These
are results before network fees from the practice table. No trades were executed.

</details>

## Three rounds

Run `make play ARGS="last-bid-1"` to start the first round directly.
Each round uses a separate simulated Elysium market. After the last bid,
the price falls in one ending and rises in the other. Your score is the
lower profit. Meet the goal in both endings.

1. **Bid on two lots.** Each lot holds five tokens. Use **↑ ↓** for A or B.
   **1** passes. **2** bids 95% of the reference price. **3** bids 97%.
   Press **Enter** to submit both. The higher price buys first and your
   rival wins ties. Each bid costs \$1 at close, even if it loses.
2. **Sell what you win.** Sell here for cash now or bridge five tokens
   and sell them in an hour. If you have ten and bridge five, the rest
   sell here immediately. From round two, you can also lock today's price.
   You bet on a fall to cancel out a price change. A deposit comes back
   on delivery. Round three tests when to take the ordinary bridge.
3. **Buy a third lot if you have cash left.** Lot C arrives in 30 minutes.
   Its sale pays immediately. Money still crossing the bridge cannot help.
   Check the purchase price against the cash available before choosing.

In the fixed rounds, five tokens at 97% of \$120 cost \$582. The game sets
aside 5 × \$125 × 97% = \$606.25 for a possible price increase. Unused
cash returns when the auctions finish. Lower a bid or pass to free cash.
**×** explains a blocked choice. Arrows skip it. With only Pass available,
press **Enter**.

**H** first points out a number, then explains the tradeoff, then suggests
a move. These rounds score in dollars. Hints do not alter your profit.
At the result, press **V** for your bill. It lists what you bought, how
the sales add up, the fees and the calculation for the lower profit.
From your bill, **L** switches to the lender's view of the same sale.
Press **Esc** to return to your bill.
The lending vault receives the amount lent first, then interest.
The borrower receives anything left. **C** prints a card with the command
to replay this market. **R** retries.

## Numbered markets

Press **N** in the dealer list or after a round to advance the market.
**0** in the list restores the fixed rounds. You can also run
`make play ARGS="last-bid-2 --code 42"`. Each number from 1 through 9999
has its own bids, prices and records. Numbered markets and duels always
offer all three sale routes when you can afford them.

The forecast uses a \$120 reference. The final price runs from \$120 to
\$123. A dollar more raises sale quotes by \$5 per lot. Your bid costs
95% or 97% of that increase. Lot C has its own price. Check the rival
ranges and the difference between selling five and ten together.

These advance bids are game rules. In
[Floor](https://github.com/crede-finance/floor/blob/main/contracts/src/FloorMarket.sol),
a dealer pays the current auction price for the whole lot, as in lot C.

## Two players, one keyboard

Highlight a round in the dealer list and press **D**. **Two players** opens round one. Play privately, then pass the keyboard when the handoff appears.
Player two presses **Enter** and gets identical cash, rivals, quotes and
endings. Both receipts appear after the second turn. The higher score wins.
Equal scores tie. **Tab** switches players on either receipt. **R** starts
a rematch on the same market. Duels leave solo records alone.

Press **Y** to confirm passing on both lots or abandoning an unfinished
duel. **Esc** cancels either prompt. Locked bids stand until the turn ends.

## HyperCore

Run `make play ARGS="hypercore"`. As the **dealer**, choose a purchase price
and a resale route for each lot. Earn \$28 across four auctions without
changing your campaign records. The auctions start at
0, 30, 60 and 80 minutes. Time advances only when you lock a decision.

Start with **1** for \$1,500 cash or **2** to deposit \$640 for five leased
tokens on HyperCore. **F** switches instant delivery between a \$3 fee,
free and unavailable. Press **Enter** to start the auctions. On this screen
and at each auction, **H** points to a number, explains a tradeoff and
then suggests a move for your current cash and stock.

Pick **1** to pass, **2** to buy at 95% or **3** to buy at 97% of the reference price. Use **← →** to cycle
prices and **↑ ↓** to choose how to sell. Press **Enter** to buy or pass.
You can plan the exit first. With Pass selected, the preview uses the
highest price you can afford.

The game marks unavailable prices and exits with **×** and shows why on
the same row. Each blocked price shows your cash shortfall. The **Sell my five** row
shows whether you skipped the lease or when your tokens will refill.
Arrows skip disabled choices, and pressing a disabled price’s number leaves
your selection alone.

You need the full price in cash, even with a fast bridge. If neither price is
affordable, each exit shows the minimum cash needed to buy. Press
**Enter** once to pass and advance the clock.

Your rival also sells on HyperCore. It accepts the first whole percentage that meets its minimum profit
at the current HyperCore quote for five. Ties go to the rival. Passing or
losing the auction costs nothing in HyperCore mode.

| Exit | Cash and inventory |
| --- | --- |
| Sell these on Elysium | Sell five immediately at the displayed local quote. |
| Move these to HyperCore, then sell | Sell at the price available 60 minutes later. |
| Use a fast bridge to HyperCore | Receive the current HyperCore proceeds less the selected fee. |
| Sell my five on HyperCore | Sell five leased tokens now. The purchase replaces them in 60 minutes. |

A refill due at an auction arrives before you choose a price. Selling from stock at minute
zero leaves no stock for minute 30. At minute 60 the five replacement
tokens become available. A native transfer started at minute 30 pays at
minute 90, after the last auction.
Compare cash after a win with the next purchase price.
The next quote assumes a bid of 97% of the reference price with no instant fee.

At close all transfers finish and the deposit returns. **If sold later** shows what
each purchase alone would have earned after a one-hour transfer. Changing a sale
could also change which later bids you can afford. The separate 95% comparison
starts with cash only, takes native delivery and skips unfunded bids.
If you miss the goal, check which lot lost money or which opportunity you missed.
Press **R** to try another setup.

### What comes from the study?

The 16 December 2026 bridge study modeled 84 opportunities. An active
competitor took 83 before a dealer waiting for 95% could participate. The one
remaining purchase lost money. This is a simulation with indicative books,
not a sample of executed auctions or an estimate of future losses.

The [engine](../crates/engine/src/last_bid/hypercore.rs) uses four rounded
five-token results from the study. Dates are UTC decision dates. The
original active payments become fictional 97% bids. The residual keeps 95%.

| 2026 case | Payment | Immediate profit | One-hour profit |
| --- | ---: | ---: | ---: |
| Dec 4 | \$714.91 | +\$3.90 | −\$0.99 |
| Dec 3 | \$750.12 | +\$3.97 | +\$5.91 |
| Nov 12 | \$831.93 | −\$34.37 | −\$37.46 |
| Dec 1 | \$756.20 | +\$3.28 | +\$4.69 |

For HyperCore exits, reducing the payment by a dollar raises modeled profit
by \$1.005 because the study includes a 0.5% cost on the payment. Instant
fees are extra. Local exits use a fixed net quote, so a dollar saved
on the bid adds one dollar to profit.
The order, spacing, rival thresholds, local depth, lease and target are
fictional. The game assumes immediate cash return after sale, reliable
credit at the stated times and no additional borrowing cost. It makes no
live precompile calls and establishes no bridge eligibility, fees or latency.

## Controls and saves

Use **?** for help, **Esc** to go back one level and **M** for the menu.
The original Last Bid records stay in their own file. Use `--save-dir DIR`
for disposable saves. See [Floor Arcade](../README.md) for sound, display
and installation options.
