# Wick Shift

You start as the **borrower**. Get cash for your stock and keep the tokens.
Run `make play` and press **Enter** for First Steps. Pick two different days
by number to swap them. Look for **SAFE**, then press **Enter**.

You took the same loan twice to compare what happens on the same week of prices.
An **ordinary loan** can sell your stock early. Traders call it a margin loan.
Touch the sale line even once and the ordinary loan sells. The line rises
as interest builds. A Floor loan lets you wait through the dip. You still
need to repay to get your stock back.

## Read the week

The top row numbers the days. The trace follows the price, the downward
arrow marks the lowest price that day, and the diamond marks the close.
**X** marks the sale. Each card carries a change in dollars and a possible
dip. Moving a gain earlier can lift a later dip. A second swap uses the
order left by the first. The total change for the week stays the same.

- **← →** inspects a day for free. **Space** picks it. You can also type two day numbers.
- **U** or **Backspace** undoes a pick or a swap. **Enter** submits your week.
- **V** opens the bill. In a wide terminal use **↑ ↓** to inspect another day.
- **?** opens help. **Esc** returns. **M** opens the main menu.
- **R** retries. After a miss read which step to fix. **C** prints a card with the command to play.

## Choose a put

A **put** pays you if the stock finishes below a chosen price, the **put strike**.
For each token the payment is the difference between the put strike and the
final price, or zero when the price finishes at or above the put strike.
You pay the put cost today even if the put never pays you.

In **The Squeeze**, all offers leave the same cash. A dearer put means
borrowing more, which can move the sale line. In **The House Edge**, look
for a payment smaller than the put cost. **Headroom** asks how much cash
you can take today and what protection will cost at the end.
The forecast endpoints show possible payments. They do not predict the final price.

## Two Futures, Closing Bell and the daily

Run `make play ARGS="two-futures"`, `make play ARGS="closing-bell"` or
`make play ARGS="daily"`. To replay a past UTC date use
`make play ARGS="daily --date 2026-12-15"`.

1. **Choose protection.** Use **↑ ↓** or the offer number, then **Enter**.
   Both endings count equally. First check any cash or put payment targets.
   A **×** marks a missed target. **Enter** explains the shortfall and lets
   you pick again without spending an attempt or a hint.
   Then compare the averages of the eligible offers. An amount ahead means
   that the put paid more than interest and the put cost together.
   For the highlighted offer, **V** shows the full comparison and both sums.
   A falling stock price can still leave your tokens worth less.
2. **Keep the ordinary loan alive.** Swap days to stay above the sale line.
   These swaps cannot change your chosen put or either possible ending.
   After day seven, one more price change sets the final price.
3. **Check the result.** A block spans the open and close, the arrow marks
   the lowest price and the star marks the final price. The ordinary loan
   sells on the dashed line. The double line marks the put strike.
   The bill shows what happened and what the other ending would have cost.

For example, a \$171 put at a final price of \$158 pays
(\$171 − \$158) × 50 = \$650. Subtract \$119.46 for the put and \$12.08
interest to end \$518.46 ahead on the loan. The stock itself lost
(\$180 − \$158) × 50 = \$1,100. Closing Bell uses different put costs.

## When the borrower does not repay

**Walk Away?** is the last borrower puzzle. Compare the total you would
spend to repay, to buy the stock back at auction, or to let it go.
A dealer can buy the whole lot. The [dealer game](last-bid.md) uses
separate examples. A change of role opens a card before play resumes.

As **lender**, you want to get back what you lent. In **Paid in Full**
and **Perfect Storm**, subtract the put payment from what you are owed.
Pick a sale price per token. Multiply it by the number sold to check
the result. The lending vault receives the amount lent first, then interest.
The borrower gets any surplus. **Credit Committee** asks you to check
the available puts and repayment from the sale alone if the put is late.

As **trader** in **Extra**, you are outside Floor. In **Steal the Bounce**,
arrange an early sale followed by a recovery that same day.

## Stars and hints

Practice is unscored. Solving a puzzle earns one star. Earn a second for
the best eligible decision or the best average with the fewest swaps.
Earn a third by doing that on the first attempt. **H** shows where to look,
then what to change, then the move. Hints follow your current order and
tell you when to undo a pick or a swap. The first hint on each step is free.
Hints two and three cap the run at two stars. Your best scores stay on
this machine. Replaying a daily keeps its attempt history.

All weeks and offers are simulations. The [screen gallery](previews/README.md)
shows the compact and wide layouts. See the [arcade guide](../README.md)
for display, sound and save options.
