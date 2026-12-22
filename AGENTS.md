# Working on Pump & Dump

## Scope and history

- Check the active branch, requested base and working tree before editing. Preserve unrelated work and local instructions. Keep private machine settings out of Git.
- Follow the requested commit and publication scope. A branch push, a pull request and a release are separate actions. Pushing a version tag triggers the [release workflow](.github/workflows/release.yml).
- Credit adapted contributions and preserve third-party notices. Follow [CONTRIBUTING.md](CONTRIBUTING.md) when preparing a change for review.

## Code boundaries

Use the [code map](docs/architecture.md) to locate the owning module. Keep modules focused on one responsibility. Extract shared behavior when two screens or providers need it.

- Keep trade calculations in `domain`, navigation and order state in `app`, and rendering in `ui`. A screen draws the state supplied by the app.
- Keep VISE calls in `platform/vise`. Access phone resources and BuckMe on the script tick. Preserve the single `PumpDump.asi` installation and compatibility with VISE 0.9.5.
- Keep provider I/O in the background worker. Release the app lock before awaiting a request. Discard responses from inactive sessions. Preserve request priorities, cooldowns and fresh execution quotes.
- Keep trades fictional. Never collect wallet credentials, sign transactions or transmit player balances, order history or saves. Update the README when network destinations change.

## Saves and player safety

- Use the VISE story API. Preserve the save identifier, existing ledger fields, key location and snapshot formats. Test old saves and story switching with disposable fixtures.
- Confirm the story generation and balance before transferring funds. Only a missing debit native permits the legacy path. An ambiguous transfer must lock trading until reload.
- Leave real saves, installed plugins and private logs untouched during tests. Keep generated artifacts and personal data out of commits.

## Verification

Choose checks that exercise the change. See [building and testing](CONTRIBUTING.md#building-and-testing) for commands and [the contribution guide](CONTRIBUTING.md#verify-the-affected-behavior) for examples. Check the final diff and report failures, skipped checks and any remaining in-game verification. Distinguish simulated host results from tests on a real game or controller.
