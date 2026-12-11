```
        ██████████  ██            ██████      ██████    ████████
        ██░░░░░░░░░ ██░         ██ ░░░░░██  ██ ░░░░░██  ██░░░░░░██
        ████████    ██░         ██░     ██░ ██░     ██░ ████████ ░░
        ██░░░░░░░   ██░         ██░     ██░ ██░     ██░ ██░░░░██░
        ██░         ██████████   ░██████ ░░  ░██████ ░░ ██░    ░██
         ░░          ░░░░░░░░░░    ░░░░░░      ░░░░░░    ░░      ░░

    ██████    ████████      ████████    ██████    ████████    ██████████
  ██ ░░░░░██  ██░░░░░░██  ██ ░░░░░░░░ ██ ░░░░░██  ██░░░░░░██  ██░░░░░░░░░
  ██████████░ ████████ ░░ ██░         ██████████░ ██░     ██░ ████████
  ██░░░░░░██░ ██░░░░██░   ██░         ██░░░░░░██░ ██░     ██░ ██░░░░░░░
  ██░     ██░ ██░    ░██   ░████████  ██░     ██░ ████████ ░░ ██████████
   ░░      ░░  ░░      ░░    ░░░░░░░░  ░░      ░░  ░░░░░░░░    ░░░░░░░░░░

                        H O L D   T H E   F L O O R
                a seven-day loan should give you seven days

                            >>  COMING SOON  <<
```

<p align="center">
  <img src="assets/hero.gif" width="719" alt="Floor Arcade in the Phosphor theme. The elevator rides past the four floors, then one simulated week plays out on two loans: a wick sells the unhedged loan at the low, the price recovers, and the Floor loan holds to expiry.">
</p>

<p align="center">
  <a href="#-press-start"><img alt="Press start: coming soon" src="https://img.shields.io/badge/press%20start-coming%20soon-33ff66?style=for-the-badge&labelColor=031a09"></a>
  <img alt="Written in Go for the terminal" src="https://img.shields.io/badge/go-terminal%20arcade-33ff66?style=for-the-badge&labelColor=031a09">
  <a href="LICENSE"><img alt="License: Apache 2.0" src="https://img.shields.io/badge/license-apache%202.0-33ff66?style=for-the-badge&labelColor=031a09"></a>
</p>

<p align="center"><b>An arcade game for your terminal. Four floors, four games, one loan.</b></p>

A wick tags your liquidation line, you get sold at the low, and the price is
back by the close. 💥 Now play the same week again with a floor under you.

**Floor Arcade** teaches how [Floor](https://github.com/crede-finance/floor)
loans work by putting you in every seat at the table. You post tokenized stock,
pick a strike, and a put bought once and held to expiry means there is **no
liquidation during the term**. Then you price that put at the desk, bid on a
loan that was never repaid, and run the vault that funds it all. By the top
floor you will know how a put-backed loan works, what it costs you, and where
it can still go wrong.

## 👾 PRESS START

Floor Arcade is on its way. The screens on this page come from the design
prototype, and the Go build is next. Hit **Watch → Custom → Releases** at the
top of this page to hear the moment the first build lands. 🔔

```sh
# coming soon: these will work once the first release is out
go install github.com/crede-finance/floor-arcade/cmd/floor-arcade@latest
floor-arcade
```

You will need a terminal of at least 64 columns by 32 rows. Everything on
screen is plain characters (ASCII, box drawing and block elements), built to
run in an ordinary terminal.

## 🏢 FOUR FLOORS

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

Start at 1F and ride the elevator up. The floors follow one loan from start to
finish: hold it, price it, default on it, fund it. Each floor reuses the
numbers from the one below.

<p align="center">
  <img src="assets/floors.png" alt="One screen from each floor, each in a different theme. 1F HOLD in Amber: the unhedged loan is sold at the low on candle 11 while the Floor loan holds to expiry. 2F DESK in ANSI BBS: during a selloff the 95 percent strike has no size and the 85 percent strike gives the biggest wire. 3F GAVEL in CGA Neon: a lot price counts down under the market bid while rivals close in. 4F BOOK in Teletype: a recovery waterfall where a short hedge payment and thin bids leave the vault 700 dollars short.">
</p>
<p align="center"><sub>1F HOLD in Amber · 2F DESK in ANSI BBS · 3F GAVEL in CGA Neon · 4F BOOK in Teletype</sub></p>

### 1F HOLD: ride the week

**You are** the borrower, twice. One simulated week of 28 candles hits two
loans at once: an ordinary loan with a liquidation line, and a Floor loan with
a put underneath. Pick how high to build the floor, then hit SPACE to top up
the ordinary loan when the line gets close. About ten seconds a round.

**You learn** that a wick can liquidate a loan even when the price recovers by
the close, that the strike is the height of your floor, and that on a calm
week the put is pure cost. Those honest rounds stay in: sometimes the
unhedged loan wins by exactly the premium.

### 2F DESK: max the wire

**You are** the borrower at quote time, with five markets to get through, from
*Quiet Tuesday* to *Everyone Wants Protection*. Screen prices are on display,
but the price for your full size is hidden. Spend three size quotes, fund one
strike, and see how much cash actually lands in your wallet.

**You learn** that the strike sets the loan size, what the lender's buffer is
for, why your size costs more than the screen, why a higher LTV can mean a
smaller wire, and that no put at size means no loan.

### 3F GAVEL: the falling-price auction

**You are** a bidder on a loan that was never repaid. The lot price slides from
105% of the reference toward 50% while rival bots watch the same tape. Hit
SPACE below the market bid, but before a rival does. Three lots, a few
seconds each.

**You learn** what happens after a default: the grace period, how the Dutch
auction runs, what a late hedge settlement changes, and why every dollar of a
bidder's discount comes out of the lender's recovery.

### 4F BOOK: the lender's seat

**You are** the vault, with $30,000 and four loan requests. Fund or pass, watch
the week play out, then step through the recovery waterfall for every loan
that defaults.

**You learn** that the hedge is in place before principal goes out, and that
what a lender is really judging is the hedge desk's settlement record, the
depth of bids and the headroom under the buffer. Lenders can lose money on
this floor, and the game shows you exactly how.

## 📟 MAN PAGES

Twelve manual pages unlock from what happens to you, not from reading. You get
the page on wicks when a wick sells you.

```
 man floor  pages unlock as you play each floor

 >  1  THE TERM                      1F HOLD
    2  SOLD AT THE LOW               1F HOLD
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
 │  A Floor loan has no liquidation during the term. A price  │
 │  drop alone cannot force a sale before expiry, so a        │
 │  seven-day loan gets its seven days.                       │
 │                                                            │
 └────────────────────────────────────────────────────────────┘

         MAN PAGES 4/12 unlocked · play to learn more
```

## 🏆 SCORE CARDS

Finish a floor and press C. The card is plain left-aligned text, so it pastes
cleanly into a post, a chat or an issue, and the replay code names the exact
week you played.

```
FLOOR ARCADE 1F // HOLD THE FLOOR
Flash wick · NVDAx (sim) · 7d · put 90% · 38 bps
low -45.0%  close +6.0%  70% LTV both
unhedged: SOLD on candle 11 (-59.2%)
floor:    held to expiry (+18.3%)
replay W-90-7-e593
testnet simulation · not advice
```

## 🎮 CONTROLS

```
[↑↓]      pick a floor              [ENTER]   play
[←→]      move the strike (1F)      [SPACE]   top up · buy the lot
[Q]       size quote (2F)           [F] [P]   fund or pass (4F)
[C]       score card                [M]       manual
[T]       theme                     [S]       sound
[ESC]     back to the menu
```

## 📺 FIVE THEMES

Phosphor, Amber, ANSI BBS, CGA Neon and Teletype. Press T to switch. Every
screen on this page wears one of them.

## 💾 WHY A GAME

Most people meet liquidation for the first time when it happens to them. Floor
Arcade lets you meet it in ten seconds with nothing on the line, then shows you
what changes when a loan has no liquidation during its term. It keeps the
parts that are less fun to hear, too: the put costs money, a hedge desk can
pay late, and a thin market can leave a lender short. Knowing all of that
before Floor launches is the point.

## 💡 ON THE WISHLIST

Ideas from the design notes, not promises yet:

- **Daily floor**: one seed a day for everyone, so score cards are comparable.
- **Duel**: two strikes on the same replay code.
- **Maker**: sit on the options desk and quote puts at size.
- **Keeper**: run expiry on a clock, inside the grace and settlement deadlines.
- **Bad tape**: a boss week that chains all four floors on one crash seed.

Want one of these first? [Open an issue](https://github.com/crede-finance/floor-arcade/issues).

## 🤝 CONTRIBUTING

Ideas, bug reports and pull requests are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) first: the game is simulation only and
never touches real keys or funds.

## 📜 LICENSE

[Apache License 2.0](LICENSE).

<p align="center"><sub>testnet simulation · not advice · illustrative prices, no real funds</sub></p>
