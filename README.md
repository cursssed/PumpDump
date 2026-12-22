<p align="center">
<img src="docs/images/icon.png" width="140" alt="Pump & Dump" />
</p>

<h1 align="center">Pump & Dump</h1>

<p align="center">
<b>A memecoin trading terminal in-game phone.</b><br>
Live market quotes. Fake money. Real adrenaline.<br>
No Solana wallet. No API keys.
</p>

<p align="center">
<b>Download</b><br><br>
<a href="https://github.com/cursssed/PumpDump/releases/latest/download/PumpDump.asi"><img src="https://img.shields.io/badge/Download_PumpDump.asi-22C55E?style=for-the-badge&logo=windows&logoColor=white" alt="Download PumpDump.asi"/></a>
<a href="#installation"><img src="https://img.shields.io/badge/How_to_install-1c1c1f?style=for-the-badge" alt="How to install"/></a>
</p>

<p align="center">
<a href="https://github.com/cursssed/PumpDump/releases/latest"><img src="https://img.shields.io/github/v/release/cursssed/PumpDump?style=flat-square&color=1c1c1f&label=version" alt="Version"/></a>
<a href="https://github.com/cursssed/PumpDump/releases"><img src="https://img.shields.io/github/downloads/cursssed/PumpDump/total?style=flat-square&color=1c1c1f&label=downloads" alt="Downloads"/></a>
<a href="https://github.com/cursssed/PumpDump/stargazers"><img src="https://img.shields.io/github/stars/cursssed/PumpDump?style=flat-square&color=1c1c1f&label=stars" alt="Stars"/></a>
<img src="https://img.shields.io/badge/platform-Windows_x64-1c1c1f?style=flat-square" alt="Platform"/>
<img src="https://img.shields.io/badge/built_with-Rust-1c1c1f?style=flat-square&logo=rust" alt="Rust"/>
</p>

<p align="center">
<a href="#installation"><b>Install</b></a> |
<a href="#first-trade-and-controls"><b>Controls</b></a> |
<a href="#troubleshooting"><b>Troubleshooting</b></a> |
<a href="#network-requests"><b>Privacy</b></a> |
<a href="#development"><b>Development</b></a>
</p>

---

<p align="center">
<img src="docs/images/banner.png" width="100%" alt="Pump & Dump: coins list, chart, wallet and portfolio on the in-game phone" />
</p>

> [!NOTE]
> **Network access.** Opening the app sends HTTPS requests to [external services](#network-requests) for quotes, historical prices, token lists, holder counts and icons. Providers can see your public IP, request times and the token addresses requested. Balances, orders, trade history and game saves stay local.

---

## See it live

### Coins. Memecoins, crypto and stocks in one list

<img src="docs/images/coins.png" width="100%" alt="Coins list with Trending, Movers, New and Most holders" />

Pump.fun and PumpSwap memecoins, nine major cryptocurrencies and ten tokenized stocks. Cycle through **Trending**, **Movers**, **New** and **Most holders**, and watch the list refresh in the background.

### Charts. Buy and sell in two clicks

<img src="docs/images/trade.png" width="100%" alt="Token chart with Buy and Sell controls" />

Open a coin, pick **Buy** or **Sell**, set the amount and confirm. The chart shows five-minute history and tracks the live quote.

### Wallet. BuckMe in, SOL out

<img src="docs/images/wallet.png" width="100%" alt="Wallet screen exchanging BuckMe dollars for SOL" />

Exchange in-game BuckMe dollars for simulated SOL, and withdraw back to BuckMe whenever you want. Each story save starts with 0 SOL until you fund it.

---

## Why you will like it

| | Real trading app | Pump & Dump |
|---|:---:|:---:|
| Risk of losing real money | yes | **no** |
| Needs a Solana wallet or keys | yes | **no** |
| Lives inside the game | no | **yes** |
| Live prices | yes | **yes** |
| Memecoins, crypto and stocks in one place | rarely | **yes** |
| Saves tied to your story save | no | **yes** |
| Encrypted local account | n/a | **yes**, XChaCha20-Poly1305 |

### What is inside

- **Three markets**: Pump.fun and PumpSwap memecoins, BTC, ETH, SOL, XRP, ADA, AVAX, LINK, DOT and LTC, plus xStocks for Apple, NVIDIA, Microsoft, Amazon, Tesla, Meta, Netflix, Coinbase, Robinhood and McDonald's
- **Live quotes** from DEX Screener, GeckoTerminal, Jupiter, Kraken and Coinbase, with fallbacks
- **Realistic execution**: 0.3% fee, constant-product pricing, delayed fills and expiring orders
- **Wallet** that swaps BuckMe dollars and SOL, with a receipt for every withdrawal
- **Portfolio and P&L**: unrealized P&L per position, realized P&L per sale, win rate
- **Quick orders** that save automatically and are shared across saves
- **Story-save integration**: your account is written with the game save, and old saves restore old accounts
- **Local diagnostics log** that never uploads anything

### Light and safe

Install one plugin, `PumpDump.asi`. Network requests run in the background. VISE links the simulated account to your story save. The app never asks for wallet credentials or signs blockchain transactions.

---

## Requirements

- Windows x64, [VODKA](https://github.com/skuza-oss/vodka) and game profile `1.0.2.1`
- [VISE 0.9.5 for Windows x64](https://github.com/letilav0/VISE/releases/tag/v0.9.5) with GameUI enabled
- Internet access for price updates

## Installation

1. Back up your story saves and exit the game completely. If VISE already works, skip to step 3.
2. Extract the **VISE Runner Bundle** and run `Install-VISE.cmd`. Choose **Install / Update VISE** and select the folder containing the `vodka.exe` your launcher uses. Choose **None** if you don't need a trainer. Keep the bundled `xinput1_4.dll` next to `vodka.exe`.
3. Remove any old copies of Pump & Dump from `mods` and `plugins`. Copy only **`PumpDump.asi`** into the `plugins` folder next to `vodka.exe`.
4. Launch the game, open the phone, select the green-and-white **Pump & Dump** capsule and use the phone's **Select** action.

---

## First trade and controls

| Action | Keyboard | Gamepad |
|---|---|---|
| Move | Arrow keys | D-pad |
| Confirm | Shift / Enter | A / Cross |
| Back | R | B / Circle |
| Fixed amount, cycle list | Space | Y / Triangle |
| Next / previous list | Tab | RB, R1 / LB, L1 |

1. From **Coins**, press ← to open **Wallet**. Check the BuckMe balance and SOL/USD quote. **Direction** switches between buying SOL and withdrawing to BuckMe. **Use balance** cycles through 10%, 25%, 50% and 100%. For a fixed amount, press **Space / Y / Triangle**. Type whole dollars or use ← → to choose a digit and ↑ ↓ to change it. Back cancels editing. Select applies the amount, then confirm **Get** separately to transfer it. Press **Space / Y / Triangle** again outside the editor to return to percentages. Transfers use whole dollars, rounded down, and leave the fractional balance in place. Wallet displays a receipt for a successful withdrawal.
2. Press → to return to **Coins**. Choose a token and confirm to open its chart. Use ← → to choose **Buy** or **Sell** and ↑ ↓ to adjust the amount. Confirm to submit immediately.
3. After a buy fills, **Open position** shows the current value and unrealized P&L in USD. The app converts your SOL cost basis at the current SOL/USD rate.

<details>
<summary><b>Markets, lists and navigation</b></summary>

<br>

On the **Coins** list, press **Tab** or **RB / R1** to cycle forward and **LB / L1** to cycle backward. These controls leave an open chart unchanged.

In the memecoin list, use **Space / Y / Triangle** to cycle through **Trending**, **Movers** (largest absolute 24-hour changes), **New** and **Most holders**. The last ranks Pump.fun tokens within Jupiter's 100 trending tokens over 24 hours. Lists refresh independently and can overlap. A mint appears only once per list. Different mints can share a name.

| Market | Assets | List values |
|---|---|---|
| Coins | Pump.fun and PumpSwap memecoins | Market cap and 24-hour change |
| Crypto | BTC, ETH, SOL, XRP, ADA, AVAX, LINK, DOT and LTC | USD price and change since midnight UTC |
| Stocks | Apple, NVIDIA, Microsoft, Amazon, Tesla, Meta, Netflix, Coinbase, Robinhood and McDonald's [xStocks](https://xstocks.com/) | Solana token price and 24-hour change |

The app checks stock mint addresses against a fixed catalog. Prices reflect the token pools and can differ from exchange-listed shares. All three markets use the same simulated SOL balance, portfolio and history. The app requests five-minute history for the selected asset and visible Crypto and Stocks mini charts. The last point tracks the live quote. History never sets the execution price.

The bottom tabs cycle right through **Coins → Portfolio → Profile → Wallet → Coins**. Open a holding in **Portfolio** to sell it. Back returns from a chart to the list and keeps pending orders active. Back on a main tab closes the app. Closing the app or phone cancels unfilled orders without charging your account.

In **Profile**, confirm the top switch to toggle between two views.

- **Trade history**: scroll with ↑ ↓ through the last 500 fills, newest first. Each sale shows realized P&L in SOL after subtracting the average cost of the units sold. The chart tracks cumulative realized P&L by sale and includes earlier gains in its starting value. Win rate counts profitable sales among the retained fills, including partial exits.
- **Quick orders**: choose one of nine buy amounts from 0.01 to 10 SOL and a sell fraction of 10%, 25%, 50% or 100%. Changes here and on the chart save automatically.

</details>

<details>
<summary><b>Order execution</b></summary>

<br>

- A buy spends the selected amount of SOL. A sell uses the selected fraction of your tokens. The app requests a new quote after at least 1.5 seconds. A sudden price drop can wipe out most of a position. The live feed never adds artificial crashes.
- The simulation applies a 0.3% fee and a constant-product model with half the reported liquidity on each side. For Crypto, the simulation estimates pool size as 1% of the rolling 24-hour volume times the volume-weighted price from Kraken. This is a gameplay approximation. Buying SOL on a chart opens a simulated position separate from the SOL available in Wallet. It does not reproduce each contract's bonding curve or affect real pools.
- Orders require liquidity, a token quote received within 20 seconds and a SOL/USD rate received within 150 seconds. Providers may cache responses. Unfilled orders expire after 15 seconds.
- **Portfolio** rechecks holdings while open, including tokens that have left the lists. When both pool sources confirm no liquidity, the position shows $0.00 and a 100% loss. A failed request alone cannot zero a position.

</details>

---

## Troubleshooting

| Problem | What to do |
|---|---|
| The icon is missing | Press ↓ on the bottom row to check the next page. Look for `loaded plugin 'PumpDump.asi'` in the latest `vise.log` next to `vodka.exe`. If the entry is missing, check the runner folder and any `plugins_dir` override in `vise.ini`. |
| `vise.log` is missing or out of date | Check that the VISE copies of `xinput1_4.dll` and `vise_core.dll` are next to `vodka.exe`. If VODKA is in `Program Files`, exit the game, right-click `vodka.exe` and select **Run as administrator** for a test launch. For normal launches, grant your account write access to `vise.log` alone under **Properties → Security**. |
| The app shows `Offline`, `SOL/USD offline` or `Last known` | Check your connection and keep the app open while it retries. Open a coin to refresh its price. Direct access to the Pump.fun website is optional. |
| Story account unavailable | Wait for Story Mode to finish loading. Check that VISE Save Blob is active, then restore the matching `wallet.key` and `snapshots` folder before reloading the save. |
| BuckMe unavailable or transfer declined | Check your in-game bank account, available balance and SOL rate. Reopen Wallet after the bank balance refreshes. If the transfer outcome is unclear, reload a known good save before trading again. |
| The chart only shows live quotes | The provider may be rate limited or the pool may be too new. Leave the chart open for another attempt. |

---

## Story saves and backups

> [!IMPORTANT]
> **Save your game after trading.** VISE includes SOL, open positions, realized P&L and trade history in the next story save. Loading an older save restores its account, even in the same slot. Pending orders are canceled and market prices refresh. Exiting before saving discards changes since the last save.

**Back up your story saves, `%LOCALAPPDATA%\PumpDump\wallet.key` and the entire `snapshots` folder together.** The app creates a random key on the first successful account write. New saves use XChaCha20-Poly1305. Large accounts also need their matching snapshot files. Losing the key prevents recovery. Anyone with the key can read and modify the account, so keep it private.

### Moving to another PC or Wine / Proton

Copy the key and snapshots to the same relative location inside the destination Windows profile or the game's Wine prefix. Preserve any existing key separately before changing profiles. New saves are independent of Windows DPAPI. The plugin is still a Windows x64 ASI and has not been verified under Wine or Proton.

For an old DPAPI save, load it under the original Windows account with the updated mod, complete a trade or exchange, then save the game in a new slot. Repeat for each old save you want to move. Loading alone leaves the original encryption intact.

Only order presets are shared across saves, in `%LOCALAPPDATA%\PumpDump\settings.json`. On upgrade the app can read the two presets from `paper.json`. It leaves the old file untouched and ignores its balance, positions and trades.

---

## Reporting an issue

Every installation writes a local log. Reproduce the problem, note the time and open `%LOCALAPPDATA%\PumpDump` in File Explorer. Attach the relevant UTC lines from `PumpDump.log` or `PumpDump.previous.log` to the [bug report](.github/ISSUE_TEMPLATE/bug_report.md). Remove any personal information first. Never attach `wallet.key`, snapshots, `paper.json` or game saves. The app never uploads logs automatically.

---

## Market data

GeckoTerminal supplies trending and new pools. Jupiter supplies holder counts. [DEX Screener](https://docs.dexscreener.com/api/reference) supplies Pump.fun and PumpSwap pools and quotes, with [GeckoTerminal](https://api.geckoterminal.com/docs/index.html) as a fallback. Search results cover a subset of launches. PumpSwap discovery uses the `pump` address suffix. The app draws Crypto icons locally, loads Stocks icons from the xStocks catalog CDN and fetches visible memecoin logos from the DEX Screener CDN, keeps up to five in memory and shows a shortened ticker when an image is unavailable.

SOL/USD updates roughly once a minute through Coinbase, with Kraken and CoinGecko as fallbacks. Each market caches its list separately. The selected list refreshes about every 45 seconds. Opening a chart pauses list updates and refreshes the selected coin about every 3 seconds. The worker prioritizes orders over background refreshes. Icons load separately. HTTP 429 pauses requests to that provider according to `Retry-After`.

Polling runs only while the app is open. Closing it cancels requests and clears the icon cache. On reopening, the app waits for fresh data. A loading animation appears on first launch. If providers are unreachable, the app retries, preserves your portfolio and labels stale estimates **Last known**.

### Network requests

The app uses HTTPS GET with user agent `PumpDump/1.0`. The URLs below include the search terms and query parameters sent to each provider. `{mint}` is a public Solana token address.

<details>
<summary><b>Full list of requests</b></summary>

<br>

| Purpose | URL |
|---|---|
| Trending and new pools | `https://api.geckoterminal.com/api/v2/networks/solana/trending_pools?include=base_token` |
| | `https://api.geckoterminal.com/api/v2/networks/solana/new_pools?include=base_token` |
| Holder ranking | `https://api.jup.ag/tokens/v2/toptrending/24h?limit=100` |
| Pool history | `https://api.geckoterminal.com/api/v2/networks/solana/pools/{pool}/ohlcv/minute?aggregate=5&limit=100&currency=usd&token=base` |
| Crypto and SOL history | `https://api.kraken.com/0/public/OHLC?pair={pair}&interval=5&since={unix-seconds}` |
| Token lists | `https://api.dexscreener.com/latest/dex/search?q=pumpfun` |
| | `https://api.dexscreener.com/latest/dex/search?q=pumpswap` |
| List fallbacks | `https://api.geckoterminal.com/api/v2/networks/solana/dexes/pump-fun/pools?include=base_token` |
| | `https://api.geckoterminal.com/api/v2/networks/solana/dexes/pumpswap/pools?include=base_token` |
| Crypto list | `https://api.kraken.com/0/public/Ticker?pair=XBTUSD,ETHUSD,SOLUSD,XRPUSD,ADAUSD,AVAXUSD,LINKUSD,DOTUSD,LTCUSD` |
| Crypto quote | `https://api.kraken.com/0/public/Ticker?pair={pair}` (one pair from the list above) |
| Stocks list | `https://api.dexscreener.com/tokens/v1/solana/{comma-separated-mints}` |
| Stock logo | `https://cdn.prod.website-files.com/655f3efc4be468487052e35a/{image-id}_{ticker}.png` |
| Token quote | `https://api.dexscreener.com/tokens/v1/solana/{mint}` |
| Quote fallback | `https://api.geckoterminal.com/api/v2/networks/solana/tokens/{mint}/pools?include=base_token` |
| SOL/USD | `https://api.coinbase.com/v2/prices/SOL-USD/spot` |
| Rate fallbacks | `https://api.kraken.com/0/public/Ticker?pair=SOLUSD` |
| | `https://api.coingecko.com/api/v3/simple/price?ids=solana&vs_currencies=usd` |
| Token icon | `https://cdn.dexscreener.com/tokens/solana/{mint}.png?format=png` |
| Optional icon redirect | `https://cdn.dexscreener.com/cms/images/{image-id}?width=64&height=64&quality=90&format=png` |

The exact stock mint addresses and image paths are in [STOCKS](src/providers/catalog.rs). Only memecoin icon requests follow a redirect, at most once and only under `https://cdn.dexscreener.com/cms/images/`. The last row shows an example. The CDN supplies the image path and query parameters, which can vary.

</details>

---

## Development

Contributions are welcome. For larger changes, open an issue first. See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

### Building and testing

Tested on Windows x64 in Git Bash with Rust 1.100.1, the `x86_64-pc-windows-gnu` target and [MinGW-w64 GCC 16.2 POSIX SEH MSVCRT](https://github.com/niXman/mingw-builds-binaries/releases/tag/16.2.0-rt_v14-rev1) on PATH. Use GNU dlltool and GNU ld from the same toolchain. Rebuild dependencies after switching linkers. Cargo.lock pins dependency versions.

```bash
bash build.sh        # build/PumpDump.asi
bash build.sh test   # unit tests + standalone VISE test host
bash build.sh live   # live provider checks
cargo run --locked --release --example gallery --features gallery  # offline phone screens
```

The default command builds `build/PumpDump.asi`. The `test` command runs unit tests and loads the plugin in a standalone VISE test host. The host opens the app and contacts public data providers. The rendering test writes a preview with sample data to `build/preview.png`. The `live` command checks quotes and icon downloads and saves the market lists to `build/markets.png`.

In game, verify the icon, screen transition, arrow keys, return to the phone menu and account persistence after a restart.

Pushing a version tag such as `v0.6.0` runs the [Windows release workflow](.github/workflows/release.yml). It tests the plugin and publishes `PumpDump.asi` and its SHA-256 checksum on GitHub Releases.


### Implementation notes

[nirholas/pump-fun-sdk](https://github.com/nirholas/pump-fun-sdk) served as a reference for its separation of bonding curve and AMM quotes. The SDK requires Node.js. [pump-stream](https://github.com/blixvip/pump-stream) focuses on WebSocket events and [pumpfun-api](https://github.com/no-limit-nodes/pumpfun-api) uses a separate Python server. Pump & Dump uses reqwest and Tokio directly and bundles none of these three projects.

---

## Credits

App registration and frame uploads use [VISE GameUI](https://github.com/letilav0/VISE/blob/5f08670876891d680828b344b8e0f765ee5199f9/docs/ui/c-abi.md). Handset rendering adapts dazacode's [Phone Kit](https://github.com/dazacode/phone-kit) and draws on research by vise-trailer and Palmshift. See `PHONE-KIT-LICENSE` and `VISE-LICENSE`.

[@kgbcupcake](https://github.com/kgbcupcake) contributed the original [Proton controller and split BuckMe balance fixes](https://github.com/cursssed/PumpDump/issues/1). See the [changelog](CHANGELOG.md) for the adapted changes.

The original contribution guide came from [VODKA](https://github.com/skuza-oss/vodka/blob/da4549a766325faecbd58d7c0b830b1614d2b44b/CONTRIBUTING.md). See [VODKA-LICENSE](VODKA-LICENSE) for its license.

Pump & Dump is a game mod with simulated trading. It is not financial advice and does not trade real assets.

---

portwatch verif: 
portwatch-verify-tlnpr11mnyml