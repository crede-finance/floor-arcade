// Run with node --test docs/reference/floor-arcade-mock.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { join } = require('node:path');
const vm = require('node:vm');

const html = readFileSync(join(__dirname, 'floor-arcade-mock.html'), 'utf8');
const readme = readFileSync(join(__dirname, 'README.md'), 'utf8');
const source = html.match(/<script>([\s\S]*?)<\/script>/)[1];

// Run the actual inline game with a deterministic clock, keyboard and price path.
function arcade(seed = 0xe5aa, saved = {}) {
  const elements = {}, events = {};
  let tick;
  const document = {
    body: {},
    getElementById(id) { return elements[id] ??= { style: {}, clientWidth: 683 }; },
    addEventListener(type, cb) { events[type] = cb; }
  };
  const ctx = vm.createContext({
    localStorage: { getItem: () => JSON.stringify(saved), setItem() {} },
    document, matchMedia: () => ({ matches: true }),
    setInterval(cb) { tick = cb; }, setTimeout() {},
    ResizeObserver: class { observe() {} },
    random: () => (seed + .25) / 65536
  });
  vm.runInContext('Math.random = random;\n' + source, ctx);
  return {
    ...vm.runInContext('({ E: ENG, DESKS })', ctx),
    press(...keys) { for (const key of keys) events.keydown({ key, target: {}, preventDefault() {} }); },
    advance(n) { for (let i = 0; i < n; i++) tick(); },
    screen() { return elements.scr.innerHTML.replace(/<[^>]+>/g, '').replaceAll('&lt;', '<'); },
    card() { return elements.card.textContent; },
    assignment() { return elements.who.textContent + ' ' + elements.goal.textContent; }
  };
}

test('the menu announces each role change before play and keeps the role during a round', () => {
  const game = arcade();
  assert.match(game.assignment(), /^You are the borrower\..*Press Enter/);
  game.press('ArrowUp');
  assert.match(game.assignment(), /^You are the borrower\..*most cash/);
  game.press('ArrowUp');
  assert.match(game.assignment(), /^Now switch sides\. You are the dealer\./);
  assert.match(game.screen(), /GAVEL DEALER/);
  game.press('Enter');
  assert.match(game.assignment(), /dealer\..*whole lot/);
  game.press('Escape', 'ArrowUp', 'Enter');
  assert.match(game.assignment(), /^Now switch sides\. You are the lender\./);
  game.press('Escape', 'ArrowDown', 'ArrowDown');
  assert.match(game.assignment(), /^Now switch sides\. You are the borrower\./);
});

test('old margin best is retired without erasing the other browser records', () => {
  const best = { hold: 0.99, desk: 400 };
  const old = arcade(1, { rules: 2, best });
  assert.match(old.screen(), /not played yet/);
  old.press('ArrowUp');
  assert.match(old.screen(), /your best: 400 pts/);
  assert.match(arcade(1, { rules: 3, best }).screen(), /your best: \+99\.0% on Floor/);
});

const loan = { q: 100, K: 90, P: 8500, repay: 8516.301370 };
test('BOOK follows the lightpaper from quote to principal loss and missed interest', () => {
  const { press, advance, screen, card } = arcade();
  press('ArrowUp', 'ArrowUp', 'ArrowUp', 'Enter');
  assert.match(screen(), /\$125 · borrower nets \$8,375 if funded/);
  assert.match(screen(), /\$8,500 · repay \$8,516\.30/);
  press('f', 'p', 'p', 'p');
  advance(84);
  assert.match(screen(), /idle \$21,500\.00 · lent \$8,500/);
  press('Enter');
  const sale = screen();
  assert.match(sale, /minute 25 of 55/);
  assert.match(sale, /expiry \$60\.00 · put strike \$90\.00/);
  assert.match(sale, /put payoff +\$3,000\.00/);
  assert.match(sale, /lot sale +\$4,800\.00/);
  assert.match(sale, /100 x \$48\.00/);
  assert.match(sale, /lender gets \$7,800\.00/);
  assert.match(sale, /loan loss +\$700\.00/);
  assert.match(sale, /missed interest +\$16\.30/);
  press('Enter', 'Enter', 'Enter', 'Enter');
  assert.match(card(), /cash \$29,300\.00 · outstanding \$0\.00/);
  assert.match(card(), /realized result -\$700\.00/);
});

test('grace and pending settlement use strict cutoffs, reference locks at opening', () => {
  const { E } = arcade();
  const open = (auctionAt, settledAt) => E.openAuction(loan, { ST: 60, auctionAt, settledAt });
  assert.equal(open(6, 1), null);
  assert.equal(open(6.01, 1).ref, 60);
  assert.equal(open(24, null), null);
  assert.equal(open(24.01, null).ref, 90);
  const pending = E.bid(loan, open(25, null), 48);
  assert.equal(pending.payoff, 0);
  assert.equal(pending.final.toVault, 4800);
  assert.equal(pending.final.badDebt, 3700);
  assert.equal(open(26, 25).ref, 60);
  const auction = open(25, 26);
  assert.equal(auction.ref, 90);
  assert.equal(E.auctionPrice(auction, 0), 94.5);
  assert.equal(E.auctionPrice(auction, 6), 45);
  assert.equal(E.auctionPrice(auction, 90), 45);
  assert.equal(E.bid(loan, auction, 92).payoff, 0);
  const settledDuringAuction = E.bid(loan, auction, 48);
  assert.equal(settledDuringAuction.ref, 90);
  assert.equal(settledDuringAuction.payoff, 3000);
  assert.equal(settledDuringAuction.late, false);
});

test('missing and below-minimum bids cannot release even a fully settled put', () => {
  const { E } = arcade();
  const auction = E.openAuction(loan, { ST: 60, auctionAt: 7, settledAt: 1 });
  for (const bid of [null, 29.99]) {
    const x = E.bid(loan, auction, bid);
    assert.equal(x.sold, false);
    assert.equal(x.outstanding, loan.P);
    assert.equal(x.payoff, 3000);
    assert.equal(x.atSale, undefined);
  }
  assert.equal(E.bid(loan, auction, 30).sale, 3000);
  assert.equal(E.bid(loan, auction, 99).sale, 6300);
});

test('unearned interest is separate from loss and discounts consume surplus first', () => {
  const { E } = arcade();
  const partial = E.waterfall(loan, 8505);
  assert.equal(partial.badDebt, 0);
  assert.equal(partial.interestPaid, 5);
  assert.equal(partial.missedInterest, 11.301370);
  const lot = { q: 50, K: 162, P: 7680.270713, repay: 7695 };
  const auction = E.openAuction(lot, { ST: 150, auctionAt: 7, settledAt: 1 });
  for (const [price, surplus] of [[148.5, 330], [146.5, 230]]) {
    const x = E.bid(lot, auction, price);
    assert.equal(x.final.toVault, lot.repay);
    assert.equal(x.final.surplus, surplus);
  }
});

test('GAVEL shows a full put on the selloff and separates sale from late payment', () => {
  const { press, advance, screen } = arcade();
  press('ArrowUp', 'ArrowUp', 'Enter', 'Enter');
  advance(24);
  press(' ');
  assert.match(screen(), /sale \$7,325\.00 \+ put \$600\.00 = \$7,925\.00/);
  assert.match(screen(), /borrower surplus \$230\.00/);
  press('Enter', 'Enter', ' ');
  assert.match(screen(), /put \$2,500\.00/);
  press('Enter', 'Enter');
  assert.match(screen(), /reference \$162\.00 \(put strike\)/);
  advance(100);
  press(' ');
  assert.match(screen(), /put still pending at resolution/);
  assert.match(screen(), /\+36h put · lender \$1,665\.00 · borrower \$535\.00/);
  assert.match(screen(), /final · lender paid in full/);
});

test('BOOK credits only funded loans, and only credits late cash once it arrives', () => {
  const { press, advance, screen, card } = arcade();
  press('ArrowUp', 'ArrowUp', 'ArrowUp', 'Enter', 'p', 'p', 'f', 'f');
  advance(84);
  assert.match(screen(), /idle \$23,217\.26 · lent \$6,800/);
  press('Enter', 'Enter', 'Enter');
  assert.match(screen(), /idle \$28,629\.86 · lent \$0/);
  assert.match(screen(), /loan loss +\$1,387\.40/);
  press('Enter');
  assert.match(screen(), /Lender \+\$1,400\.44 · borrower \+\$219\.56/);
  assert.match(screen(), /lender paid in full/);
  press('Enter');
  assert.match(card(), /cash \$30,030\.30 · outstanding \$0\.00/);
});

test('HOLD shows a sale at the line, keeps the due fixed and reproduces the README card', () => {
  const { press, advance, screen, card } = arcade();
  press('Enter', 'ArrowDown', 'Enter');
  assert.match(screen(), /wire \$6,265\.46 · fixed due \$6,312\.08/);
  advance(33);
  assert.match(screen(), /Lowest price \$99\.00 · sold at \$157\.62 · candle close \$158\.29/);
  assert.doesNotMatch(screen(), /SPACE|put owes|FLOOR ENGAGED/);
  press(' ');
  advance(48);
  assert.match(screen(), /fixed due \$6,312\.08/);
  advance(3);
  assert.match(screen(), /repaid \$6,312\.08 · put \$0\.00/);
  assert.match(card(), /week W-90-7-e5aa · no early payments/);
  assert.ok(readme.includes(card()));
  press('Escape');
  assert.match(screen(), /your best: \+18\.3% on Floor/);
});

test('HOLD checks the payoff at expiry and accounts for both early repayments', () => {
  const { press, advance, screen, card } = arcade(1);
  press('Enter', 'ArrowDown', 'ArrowDown', 'ArrowDown', 'Enter', ' ', ' ', ' ');
  assert.match(screen(), /debt \$4,800\.00/);
  assert.match(screen(), /cash set aside \$0/);
  assert.doesNotMatch(screen(), /SPACE/);
  advance(81);
  assert.match(screen(), /Below the put strike/);
  assert.doesNotMatch(screen(), /put owes|put paid/);
  advance(3);
  assert.match(card(), /ordinary loan  held to expiry/);
  assert.match(card(), /put \$1,980\.00/);
  assert.match(card(), /week G-90-7-0001 · \$750 before candle 1, 1/);
});

test('DESK requires full size and gives 100 only to a best eligible wire', () => {
  const { E, DESKS, press, screen, card } = arcade();
  for (const desk of DESKS) {
    for (const k of [70, 75, 80, 85, 90, 95]) {
      const q = E.quote(desk, k);
      assert.ok(q.repay <= q.maxRepay);
      const next = E.cash(q.P + .000001);
      assert.ok(E.cash(next + E.interest(next, desk.days)) > q.maxRepay);
    }
  }
  assert.equal(E.quote(DESKS[3], 95).wire, null);
  press('ArrowUp', 'Enter');
  for (const k of [95, 95, 90, 90, 95]) {
    if (k === 95) press('ArrowUp');
    press('Enter');
    if (screen().includes('EVERYONE WANTS PROTECTION')) {
      assert.match(screen(), /NO SIZE/);
      assert.match(screen(), /\+99 pts · \$17\.29 less/);
      assert.match(screen(), /best wire 85% at \$6,798\.14/);
    }
    press('Enter');
  }
  assert.match(card(), /total 498\/500/);
});
