# Four floors in the browser

This is the separate, offline browser prototype. For the Rust terminal games,
see [Wick Shift](../wick-shift.md) and [Last Bid](../last-bid.md).

Candle 11 hits **\$99**. Your margin position sells at **\$157.62** on the
way down. The candle closes at **\$158.29**. The price is back above the
line. Your tokens are gone.

On the same tape, the [Floor](https://github.com/crede-finance/floor)
borrower holds through the week. The stock finishes at \$190.80 and the
\$162 put pays **\$0**. So what did the \$34.54 premium buy?

**Time.** Floor matches a put to the collateral and expiry before the loan
funds. A price drop alone can't force a sale during the term. The borrower
still has to repay to reclaim the tokens.

Open the [playable HTML mock](floor-arcade-mock.html) locally
in a browser. Press **Enter** for HOLD, **↓** for *Flash wick* and **Enter**
again. Leave Space alone to see the sale. Candle closes vary by
seed. Try *Slow grind* next and see if two early repayments save the tokens.

The mock previews a 64 × 32 character
screen with ASCII, box drawing and block elements. Prices, fills and balances
are simulated. No wallet or real funds are involved.

```
           ┌──────────────────────────────────────────────┐
   │   4F  │ BOOK  run the vault: fund or pass            │
   │       ├──────────────────────────────────────────────┤
   │   3F  │ GAVEL buy the lot as the price falls         │
   │       ├──────────────────────────────────────────────┤
   │   2F  │ DESK  max the wire at the quote desk         │
   │       ├──────────────────────────────────────────────┤
  ▐█▌  1F  │>HOLD  ride the week on your floor            │
   │       ╘══════════════════════════════════════════════╛
   ╧
    teaches: the term, wicks, strike height, premium as cost
```

Start at 1F or jump straight to the lender's seat. Each floor has its own
loans and scenarios. What you learn carries upstairs.

<p align="center">
  <img src="../../assets/floors.png" alt="Four simulated rounds. HOLD shows a margin sale at $157.62 on candle 11. DESK shows that 85% beats 90% by $17.29 and the 95% strike lacks size. GAVEL shows the falling auction price against a market bid. BOOK shows a full $3,000 put plus a $4,800 sale, leaving a $700 principal loss and $16.30 of missed interest.">
</p>
<p align="center"><sub>1F HOLD in Amber · 2F DESK in ANSI BBS · 3F GAVEL in CGA Neon · 4F BOOK in Teletype</sub></p>

### 1F HOLD — ride the week

Post 50 tokens worth \$180 each. Borrow \$6,300 against them twice. Pick a
strike, then watch the same 28 six-hour candles hit both loans.

**Margin.** In this model, the first low to touch or cross the 80% LTV line
sells the whole position at the line. The sale costs another 7.5% of debt.
Interest compounds every six hours. Press **Space** to repay \$750 from a
\$1,500 reserve and lower the line. On some paths even two payments won't
save you.

**Floor.** At the 90% strike, the \$34.54 put premium comes out of the
advance. You get **\$6,265.46** now and owe **\$6,312.08** in seven days.
The amount due is fixed at funding. The token can trade below the strike all
week. Only the expiry price determines the put payoff.

HOLD assumes you repay Floor from separate funds and the hedge settles in
full. Repayment unlocks the collateral. A borrower who repays can claim any
put payout once it settles. Both returns use \$2,700 of starting equity
and count the premium or outside margin payments once. Your best Floor
return goes on the scoreboard.

### 2F DESK — max the wire

You need cash today. Check up to three full-size quotes per market and pick
a strike. Miss the cash target or fail to fund and you score zero. The
biggest eligible wire earns 100 points.

Here, principal **plus interest** must fit under 95% of the floor value
(tokens × strike). A higher strike can support more debt and still put less
in your wallet. In *Everyone wants protection*, the 90% strike wires
\$6,780.85. The 85% strike wires **\$6,798.14**. At 95% there's only enough
put coverage for 25 of your 50 tokens, so the loan can't fund.

### 3F GAVEL — beat the other bidders

Press **Space** to buy the entire lot. Wait for the ask to drop below the
market bid and a rival might beat you to it. Your score is the simulated
resale bid minus what you paid.

With these settings, borrowers can repay through six hours after expiry.
After grace, an unpaid loan with a settled put can go to auction using the
settlement price. If the hedge is still pending, the auction must wait until
more than 24 hours after expiry. It uses the strike only if the hedge is
still unsettled **when the auction opens**. The reference then stays fixed.

The ask falls from 105% to 50% of that reference over six hours and stays
there. No buyer means no sale. The principal remains outstanding and even
a settled put can't be distributed to the vault yet.

### 4F BOOK — take the lender's seat

You have \$30,000 and four requests. **F** funds one, **P** passes. This
underwriting role is a game mechanic. Floor reserves cash at request and
requires a matched hedge before disbursing the premium and net advance.
Passed loans show what would have happened without changing your cash.

**Can a lender lose money when the put pays in full?** Fund the first
request and pass on the other three to play the Floor lightpaper example.

```
100 tokens at $100  ·  $90 strike  ·  7 days at 10% APR
$8,500 principal - $125 premium           $8,375.00 wired
$8,500 principal + $16.30 interest        $8,516.30 due

Borrower misses repayment. The stock settles at $60.
  Full put       100 x ($90 - $60)      +$3,000.00
  Auction sale   100 x $48              +$4,800.00
                                         ---------
  Vault recovers                         $7,800.00
  Principal lost                           $700.00
  Interest missed                           $16.30
```

Selling \$12 below settlement costs \$1,200 across the lot. The \$9,000
floor value was only \$500 above principal. That's where the **\$700
principal loss** comes from. This request uses the protocol test's
55-minute auction. The ask reaches exactly \$48 per token after 25 minutes.

After a sale, resolution pays the vault principal first, then interest.
The borrower gets the surplus. A lower bid eats into that surplus first.
The treasury must deliver the **full** payoff for settlement. On loan four,
the put arrives after resolution. Step forward to see the vault collect
what it's still owed before the borrower receives the rest.

### 📟 Man pages

Twelve pages unlock as you play. Get sold on a wick and you'll find the
explanation waiting in the manual.

```
 man floor  pages unlock as you play each floor

 >  1  THE TERM                      1F HOLD
    2  SOLD ON A WICK                1F HOLD
    3  STRIKE IS THE FLOOR HEIGHT    1F HOLD
    4  THE PREMIUM IS THE PRICE      1F HOLD
    5  ░░░░░░░░░░░░░░░░░░░░          2F DESK
    6  ░░░░░░░░░░░░░░░░░░░░          2F DESK
    7  ░░░░░░░░░░░░░░░░░░░░          2F DESK
    8  ░░░░░░░░░░░░░░░░░░░░          2F DESK
    9  ░░░░░░░░░░░░░░░░░░░░          2F DESK
   10  ░░░░░░░░░░░░░░░░░░░░          3F GAVEL
   11  ░░░░░░░░░░░░░░░░░░░░          3F GAVEL
   12  ░░░░░░░░░░░░░░░░░░░░          4F BOOK

 ┌─ THE TERM ─────────────────────────────────────────────────┐
 │                                                            │
 │  A price drop cannot force a sale during the term. The     │
 │  amount due is fixed at funding. Repay from separate       │
 │  funds to reclaim the tokens. A borrower who repays can    │
 │  also claim the put payoff once the hedge settles.         │
 │                                                            │
 │                                                            │
 └────────────────────────────────────────────────────────────┘

         MAN PAGES 4/12 unlocked · play to learn more
```

### 🏆 Score cards

Press **C** after a round to open the card and **C** again to copy it.
The HOLD week code records the path, strike, term and seed. The last line
also lists any margin repayments by the candle they preceded.

```
FLOOR ARCADE 1F // HOLD THE FLOOR (sim)
Flash wick · NVDAx · 7d · put 90% · 38 bps
low -45.0%  close +6.0%  70% starting LTV
margin  sold at $157.62 on candle 11 (-59.1%)
Floor   repaid $6,312.08 · put $0.00 (+18.3%)
net returns on $2,700 · premium $34.54
week W-90-7-e5aa · no margin paydowns
```

### 🎮 Controls

```
[↑↓]      pick a floor              [ENTER]   play
[←→]      move the strike (1F)      [SPACE]   repay $750 · buy lot
[Q]       size quote (2F)           [F] [P]   fund or pass (4F)
[C]       score card                [M]       manual (menu)
[T]       theme                     [S]       sound (menu)
[ESC]     back to the menu
```

### 📺 Five themes

Phosphor, Amber, ANSI BBS, CGA Neon and Teletype. Press T to switch. Every
screen on this page wears one of them.
