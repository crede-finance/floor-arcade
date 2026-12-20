# Four floors in the browser

**You are the borrower.** Press **Enter** to compare two loans through a price drop. This is the separate, offline browser prototype. For the Rust terminal games,
see [Wick Shift](../wick-shift.md) and [Last Bid](../last-bid.md).

Candle 11 hits **\$99**. Your ordinary loan sells at **\$157.62** on the
way down. The candle closes at **\$158.29**. The price is back above the
line. Your tokens are gone.

On the same tape, the [Floor](https://github.com/crede-finance/floor)
borrower holds through the week. The stock finishes at \$190.80 and the
\$162 put pays **\$0**. So what did the \$34.54 put cost buy?

**Time.** Floor matches a put to the collateral and expiry before the loan
funds. A price drop alone can't force a sale during the term. The borrower
still has to repay to reclaim the tokens.

Open the [playable HTML mock](floor-arcade-mock.html) locally
in a browser. Press **Enter** for HOLD, **↓** for *Flash dip* and **Enter**
again. Leave Space alone to see the sale. Candle closes vary by
seed. Try *Slow grind* next and see if two early repayments save the tokens.

The mock previews a 64 × 32 character
screen with ASCII, box drawing and block elements. Prices, fills and balances
are simulated. No wallet or real funds are involved.

```
           ┌──────────────────────────────────────────────┐
   │   4F  │ BOOK  LENDER     fund or pass                │
   │       ├──────────────────────────────────────────────┤
   │   3F  │ GAVEL DEALER     buy before a rival          │
   │       ├──────────────────────────────────────────────┤
   │   2F  │ DESK  BORROWER   maximize cash today         │
   │       ├──────────────────────────────────────────────┤
  ▐█▌  1F  │>HOLD  BORROWER   compare two loans           │
   │       ╘══════════════════════════════════════════════╛
   ╧
    teaches: the term, dips, put strike, put cost
```

Start at 1F or jump straight to the lender's seat. Each floor has its own
loans and scenarios. What you learn carries upstairs.

<p align="center">
  <img src="../../assets/floors.png" alt="Four simulated rounds. HOLD shows an ordinary loan sale at $157.62 on candle 11. DESK shows that 85% beats 90% by $17.29 and the 95% put strike lacks size. GAVEL shows the falling auction price against a market bid. BOOK shows a full $3,000 put plus a $4,800 sale, leaving a $700 loan loss and $16.30 of missed interest.">
</p>
<p align="center"><sub>1F HOLD in Amber · 2F DESK in ANSI BBS · 3F GAVEL in CGA Neon · 4F BOOK in Teletype</sub></p>

### 1F HOLD — ride the week

Post 50 tokens worth \$180 each. Borrow \$6,300 against them twice. Pick a
put strike, then watch the same 28 six-hour candles hit both loans.

**Ordinary loan.** In this model, the first dip to touch or cross the sale line
sells the whole position at the line. The sale costs another 7.5% of debt.
Interest compounds every six hours. Press **Space** to repay \$750 from a
\$1,500 set aside and lower the line. On some paths even two payments won't
save you.

**Floor.** At the 90% put strike, the \$34.54 put cost comes out of the
advance. You get **\$6,265.46** now and owe **\$6,312.08** in seven days.
The amount due is fixed at funding. The token can trade below the put strike all
week. Only the expiry price determines the put payoff.

HOLD assumes you repay Floor from separate funds and the put settles in
full. Repayment unlocks the collateral. A borrower who repays can receive any
put payout once it settles. Both returns use \$2,700 of starting equity
and count the put cost or outside early payments once. Your best Floor
return goes on the scoreboard.

### 2F DESK — max the wire

You need cash today. Check up to three full-size quotes per market and pick
a put strike. Miss the cash target or fail to fund and you score zero. The
biggest eligible wire earns 100 points.

Here, the amount borrowed **plus interest** must fit under 95% of the floor value
(tokens × put strike). A higher put strike can support more debt and still put less
in your wallet. In *Everyone wants protection*, the 90% put strike wires
\$6,780.85. The 85% put strike wires **\$6,798.14**. At 95% there's only enough
put coverage for 25 of your 50 tokens, so the loan can't fund.

### 3F GAVEL — beat the other dealers

**Now switch sides. You are the dealer.** Buy the whole lot below the simulated resale price before a rival does.

Press **Space** to buy the entire lot. Wait for the ask to drop below the
market bid and a rival might beat you to it. Your score is the simulated
resale bid minus what you paid.

With these settings, borrowers can repay through six hours after expiry.
After grace, an unpaid loan with a settled put can go to auction using the
settlement price. If the put is still pending, the auction must wait until
more than 24 hours after expiry. It uses the put strike only if the put is
still unsettled **when the auction opens**. The reference then stays fixed.

The ask falls from 105% to 50% of that reference over six hours and stays
there. No buyer means no sale. The loan remains outstanding and even
a settled put can't be distributed to the lending vault yet.

### 4F BOOK — take the lender's seat

**Now switch sides. You are the lender.** You have \$30,000 and four requests. **F** funds one, **P** passes. Selecting individual loans is a game mechanic. Floor reserves cash at request and
requires a matched put before disbursing the put cost and net advance.
Passed loans show what would have happened without changing your cash.

**Can a lender lose money when the put pays in full?** Fund the first
request and pass on the other three to play the Floor lightpaper example.

```
100 tokens at $100  ·  $90 put strike  ·  7 days at 10% APR
$8,500 amount borrowed - $125 put cost           $8,375.00 wired
$8,500 amount borrowed + $16.30 interest        $8,516.30 due

Borrower misses repayment. The stock settles at $60.
  Full put       100 x ($90 - $60)      +$3,000.00
  Auction sale   100 x $48              +$4,800.00
                                         ---------
  Lender receives                         $7,800.00
  Loan loss                           $700.00
  Interest missed                           $16.30
```

Selling \$12 below settlement costs \$1,200 across the lot. The \$9,000
floor value was only \$500 above the amount borrowed. That's where the **\$700
loan loss** comes from. This request uses the protocol test's
55-minute auction. The ask reaches exactly \$48 per token after 25 minutes.

After a sale, resolution pays the lending vault the loan first, then interest.
The borrower gets the surplus. A lower bid eats into that surplus first.
The treasury must deliver the **full** payoff for settlement. On loan four,
the put arrives after resolution. Step forward to see the lending vault collect
what it's still owed before the borrower receives the rest.

### 📟 Man pages

Twelve pages unlock as you play. Get sold on a dip and you'll find the
explanation waiting in the manual.

```
 man floor  pages unlock as you play each floor

 >  1  THE TERM                      1F HOLD
    2  SOLD ON A DIP                1F HOLD
    3  WHAT THE PUT STRIKE PROTECTS    1F HOLD
    4  WHAT THE PUT COSTS      1F HOLD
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
 │  also receive the put payment once the put settles.         │
 │                                                            │
 │                                                            │
 └────────────────────────────────────────────────────────────┘

         MAN PAGES 4/12 unlocked · play to learn more
```

### 🏆 Score cards

Press **C** after a round to open the card and **C** again to copy it.
The HOLD week code records the path, put strike, term and seed. The last line
also lists any early repayments by the candle they preceded.

```
FLOOR ARCADE 1F // HOLD THE FLOOR (sim)
Flash dip · NVDAx · 7d · put 90% · 38 bps
lowest price -45.0%  close +6.0%  70% starting LTV
ordinary loan  sold at $157.62 on candle 11 (-59.1%)
Floor   repaid $6,312.08 · put $0.00 (+18.3%)
net returns on $2,700 · put cost $34.54
week W-90-7-e5aa · no early payments
```

### 🎮 Controls

```
[↑↓]      pick a floor              [ENTER]   play
[←→]      move the put strike (1F)      [SPACE]   repay $750 · buy lot
[Q]       size quote (2F)           [F] [P]   fund or pass (4F)
[C]       score card                [M]       manual (menu)
[T]       theme                     [S]       sound (menu)
[ESC]     back to the menu
```

### 📺 Five themes

Phosphor, Amber, ANSI BBS, CGA Neon and Teletype. Press T to switch. Every
screen on this page wears one of them.
