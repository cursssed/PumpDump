# Pump & Dump changelog

## 0.7.3 (unreleased)

- Read both BuckMe accounts when VISE reports that the combined balance function is missing. Require both reads to succeed before allowing a purchase.
- Record bank availability, Wallet refusals and phone input state for [issue #2](https://github.com/cursssed/PumpDump/issues/2). Host messages are classified locally without copying their text.

## [0.7.2](https://github.com/cursssed/PumpDump/releases/tag/v0.7.2)

### Fixed

- Fixed SOL purchases failing with "BuckMe unavailable" when the combined bank balance exceeds $999,999,999.
- BuckMe balances above the limit can now be spent, while the $999,999,999 per-transaction limit and withdrawal restrictions remain in place.
- Improved BuckMe error logging to include the reason for balance read failures without exposing the player's balance.

## [0.7.1](https://github.com/cursssed/PumpDump/releases/tag/v0.7.1)

- Expanded Stocks from 10 to 25 companies. SOL is now available through Wallet only. Existing SOL positions remain sellable.
- Switch both Buy and Sell between SOL and percentages. Each side remembers its size in each mode. SOL presets now go up to 1,000,000.
- Back takes priority over other buttons. Hold Back for one second to exit from any screen.
- Phone controls unlock after 300 ms even if the game delays restoring the screen.
- Wallet now shows how to move from choosing an amount to confirming Buy SOL or Withdraw. Navigation hints stay visible during notifications.

## [0.7.0](https://github.com/cursssed/PumpDump/releases/tag/v0.7.0)

### Fixed

- Added an XInput fallback for phone navigation when the game misses controller input under Wine or Proton.
- Fixed BuckMe-to-SOL purchases when the displayed balance spans two bank entries. The plugin uses the VISE debit transaction when available and retains support for VISE 0.9.5.

Thanks to [@kgbcupcake](https://github.com/kgbcupcake) for reporting both issues, sharing the original patch and providing Proton test results in [#1](https://github.com/cursssed/PumpDump/issues/1). The [initial adaptation](https://github.com/cursssed/PumpDump/commit/1816110) adds input deduplication and checks debit failures before falling back.
