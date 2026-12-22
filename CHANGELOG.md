# Pump & Dump changelog

## [0.7.0](https://github.com/cursssed/PumpDump/releases/tag/v0.7.0)

### Fixed

- Added an XInput fallback for phone navigation when the game misses controller input under Wine or Proton.
- Fixed BuckMe-to-SOL purchases when the displayed balance spans two bank entries. The plugin uses the VISE debit transaction when available and retains support for VISE 0.9.5.

Thanks to [@kgbcupcake](https://github.com/kgbcupcake) for reporting both issues, sharing the original patch and providing Proton test results in [#1](https://github.com/cursssed/PumpDump/issues/1). The [initial adaptation](https://github.com/cursssed/PumpDump/commit/1816110) adds input deduplication and checks debit failures before falling back.
