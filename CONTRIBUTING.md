# Contributing to Pump & Dump

Pump & Dump is a Rust plugin for the in-game phone. You can help by reproducing an issue, testing a fix on your setup, improving documentation or sending a patch.

## Report a problem

Search [existing issues](https://github.com/cursssed/PumpDump/issues) first. Use the [bug report template](.github/ISSUE_TEMPLATE/bug_report.md) for a new report.

- Give the plugin version or commit, VISE and runner versions, game profile and operating system. On Linux, include the Wine or Proton version.
- Start from a known screen and list the exact actions, expected result and observed result. For controller issues, include the device and any input remapping.
- For data problems, include the affected market, tab, UTC time and a short excerpt from the [diagnostic logs](README.md#reporting-an-issue). Remove personal paths and account details.

Never share game saves, `wallet.key`, snapshot files, profile folders, game assets or credentials. Use synthetic data when reproducing a balance or save issue.

## Prepare a change

For a larger change, open an issue first to agree on scope. For a small fix, branch from the intended target and keep unrelated cleanup separate. Read the [code map](docs/architecture.md) to find the module responsible for the behavior.

Preserve compatibility with existing story saves and VISE 0.9.5. Keep trades simulated and all account data local. Document any new external requests in the [network overview](README.md#network-requests).

## Building and testing

Tested on Windows x64 in Git Bash with Rust 1.100.1, the `x86_64-pc-windows-gnu` target and [MinGW-w64 GCC 16.2 POSIX SEH MSVCRT](https://github.com/niXman/mingw-builds-binaries/releases/tag/16.2.0-rt_v14-rev1) on PATH. Use GNU dlltool and GNU ld from the same toolchain. Rebuild dependencies after switching linkers. Cargo.lock pins dependency versions.

```bash
bash build.sh        # build/PumpDump.asi
bash build.sh test   # unit tests + standalone VISE test host
bash build.sh live   # live provider checks
cargo run --locked --release --example gallery --features gallery  # offline phone screens
```

The default command builds `build/PumpDump.asi`. The `test` command runs unit tests and loads the plugin in a standalone VISE test host. The host opens the app and contacts public data providers. The rendering test writes a preview with sample data to `build/preview.png`. The `live` command checks quotes and icon downloads and saves the market lists to `build/markets.png`.

In game, verify the icon, screen transition, arrow keys, return to the phone menu and account persistence after a restart.

Pushing a version tag such as `v0.6.0` runs the [Windows release workflow](.github/workflows/release.yml). It tests the plugin, builds release notes from commits since the previous reachable version tag and publishes `PumpDump.asi` with its SHA-256 checksum. GitHub commit authors and recognized co-authors appear in the credits.

## Verify the affected behavior

See [building and testing](#building-and-testing) for the tested Windows setup. Documentation changes only need a check of the affected text and links.

| Change | Useful evidence |
| --- | --- |
| Plugin code | Run `bash build.sh test`. Include a regression test that fails on the original bug when practical. |
| Phone UI or input | Compare the affected screens with the [gallery](#building-and-testing). Check opening, navigating, going back and reopening. Identify which controls you tested in game. |
| Trading or storage | Use a disposable profile. Check partial sales, P&L, failed transfers, switching stories and restoring a previous save. |
| Market data | Test stale responses and cooldowns offline. Use `bash build.sh live` when you need to verify public endpoints. Report any provider failures. |

The standalone VISE host opens the app and may contact public providers. For offline unit tests alone, use `cargo test --locked --release --lib` in a compatible Windows build environment.

## Submit a pull request

Use the [PR template](.github/pull_request_template.md). Link the issue, describe the user-visible change, list checks you ran and identify anything still unverified. Attach screenshots for visual changes. Keep generated builds, logs and test profiles out of Git.

Credit contributors whose code or research you adapted. Link the original patch or report and retain applicable license notices. If AI tools helped with implementation or review, describe their role and what you verified yourself.

The original guide came from [VODKA](https://github.com/skuza-oss/vodka/blob/da4549a766325faecbd58d7c0b830b1614d2b44b/CONTRIBUTING.md). See [VODKA-LICENSE](VODKA-LICENSE).
