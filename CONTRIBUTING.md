# Contributing to Floor Arcade

Thanks for your interest. The project is at an early stage and the game code
has not been published yet, so the most useful contributions right now are
ideas and feedback opened as issues.

## Ground rules

- **Simulation only.** The game must never ask for, read or handle real keys,
  seed phrases or funds, and must never send a transaction to any network.
- **Label what is simulated.** Prices, fills and balances in the game are
  made up for teaching purposes and the UI should say so.
- **Teach accurately.** Game mechanics should match how Floor loans behave.
  If a mechanic simplifies the protocol, say where and why in the pull
  request.
- **No advice.** Do not add copy that reads as a recommendation to buy, sell,
  borrow or lend anything.

## Pull requests

1. Open an issue first for anything larger than a small fix, so the approach
   can be agreed before you spend time on it.
2. Keep each pull request to one logical change, with
   [Conventional Commits](https://www.conventionalcommits.org/) messages.
3. For Go changes, run `gofmt`, `go vet`, `golangci-lint run` and
   `go test ./...` before you push, and add tests for new behavior.
4. Do not commit build artifacts or binaries.

## Licensing of contributions

This project is licensed under the [Apache License 2.0](LICENSE). As set out
in section 5 of that license, any contribution you intentionally submit for
inclusion is provided under the same terms, with no additional conditions.
