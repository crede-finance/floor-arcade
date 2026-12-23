# Floor Arcade previews

[Open the current gallery](index.html) locally to browse the role menu, borrower puzzles,
dealer warm-up, lender sale and the same past daily result at 80 and 120 columns.
The [recording](../../assets/hero.gif) follows the same terminal screens.

## First-time playtest

Start a fresh local session with `make play ARGS="--save-dir $(mktemp -d)"`.
Let a new player see only the terminal. Ask them to play as the dealer.
Watch which row they choose and whether they reach the first sale unaided.

Next open `make play ARGS="closing-bell --save-dir $(mktemp -d)"`.
At each step ask what they are trying to do, what would count as success,
and what one figure on the screen means. Try the cash amount, a day's gap
from the sale line, then the average. Let them explain each before advancing.
