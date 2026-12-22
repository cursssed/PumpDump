# Pump & Dump code map

Start with the behavior you want to change. Keep each screen, provider operation and save boundary independently testable.

| Area | Entry points | Responsibility |
| --- | --- | --- |
| App state | [app](../src/app/mod.rs), [navigation](../src/app/navigation.rs), [amount](../src/app/amount.rs) | Handle actions, focus, exact amounts and presets |
| Orders | [orders](../src/app/orders.rs), [ledger](../src/domain/ledger.rs) | Validate quotes, calculate fills and P&L, retain trade history |
| Market data | [schedule](../src/network/schedule.rs), [quotes](../src/network/quotes.rs), [feed](../src/app/feed.rs) | Choose the next request, fetch without holding the app lock, apply results to the active session |
| Providers | [catalog](../src/providers/catalog.rs), [discovery](../src/providers/discovery.rs), [quotes](../src/providers/quotes.rs), [charts](../src/providers/charts.rs), [icons](../src/providers/icons.rs) | Map provider responses to app data |
| HTTP | [http](../src/providers/http.rs), [throttle](../src/providers/throttle.rs) | Bound responses and coordinate per-provider spacing and cooldowns |
| UI | [screens](../src/ui/screens), [canvas](../src/ui/canvas.rs), [theme](../src/ui/theme.rs), [chrome](../src/ui/chrome.rs) | Compose the phone frame and draw controls |
| Game | [VISE](../src/platform/vise/mod.rs), [phone](../src/platform/vise/phone.rs), [handset](../src/platform/vise/handset.rs), [bank](../src/platform/vise/bank.rs) | Own the ABI, input, render targets and BuckMe transfers on the script tick |
| Storage | [saves](../src/app/saves.rs), [story](../src/platform/vise/story.rs), [snapshot](../src/storage/snapshot.rs), [settings](../src/storage/settings.rs) | Bind a ledger to a story generation and store quick-order preferences separately |

## Runtime boundaries

The [runtime](../src/app/runtime.rs) handles commands and renders frames. The [network worker](../src/network/mod.rs) runs while the app is visible. A visibility change cancels pending requests. Check the session again after an await. Historical bars are for display only. Fills require a fresh quote.

The ledger is a candidate until the VISE script tick acknowledges the transfer and story write. An uncertain transfer locks trading until reload. Never retry a debit through the legacy path unless the native is missing.

## Save compatibility

Preserve the VISE key `pumpdump.ledger.v1`, the `PumpDump` data directory, `wallet.key`, the `PDS2` envelope and the inner `PDMP` v1 format. Large ledgers use a digest reference to `snapshots/*.pds`. Keep the read path for earlier Windows DPAPI saves. A missing key or snapshot must leave the account locked.

Run `bash build.sh test` before merging. For storage changes, use disposable data to check both inline and external saves against the previous build. Switch story generations and compare balances, holdings, trade history and lifetime P&L. For layout changes, run `cargo run --locked --release --example gallery --features gallery` and compare the resulting frames under `build/screens`.
