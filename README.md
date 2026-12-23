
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
  <a href="#installation">Install</a> ·
  <a href="#first-trade-and-controls">Controls</a> ·
  <a href="#story-saves-and-backups">Backups</a> ·
  <a href="#troubleshooting">Troubleshooting</a> ·
  <a href="#network-requests">Privacy</a>
</p>

<img src="docs/images/banner.png" width="100%" alt="Pump &amp; Dump on the in-game phone, showing markets, a price chart, Wallet and Portfolio">

> [!NOTE]
> **Network access** · While the app is open, it requests prices, charts and icons from [public services](#network-requests). Your balances, orders, trade history and saves stay local.

## Installation

**Windows x64** · **Story Mode** · [VODKA](https://github.com/skuza-oss/vodka) · Game profile `1.0.2.1` · [VISE 0.9.5](https://github.com/letilav0/VISE/releases/tag/v0.9.5) with GameUI

1. Close the game and [back up your saves](#story-saves-and-backups).
2. If you need VISE, extract the Runner Bundle and run `Install-VISE.cmd`. Select **Install / Update VISE** and choose the folder containing the `vodka.exe` you launch. You can choose **None** for the trainer.
3. [Download **PumpDump.asi**](https://github.com/cursssed/PumpDump/releases/latest/download/PumpDump.asi) and place it in the `plugins` folder next to `vodka.exe`. When updating, replace the previous file and remove duplicate copies of Pump & Dump from `mods` or `plugins`.
4. Start Story Mode, open your phone and select the green-and-white **Pump & Dump** capsule.

## First trade and controls

**1 · Fund your wallet**<br>
From **Coins**, press **←** to open **Wallet**. With **BuckMe → SOL** selected, press **↓** and use **Shift / A / Cross** to cycle through percentages. Press **↓** again to highlight **Buy SOL**. For an exact amount, press **Space / Y / Triangle**, enter the amount and apply it. Confirm **Buy SOL** to pay from BuckMe.

**2 · Open a position**<br>
Press **→** to return to **Coins**. Open an asset, choose **Buy** with **← →**, set the amount with **↑ ↓** and confirm. The order uses a fresh quote after a short delay. Prices can move before it fills.

Select the square **SOL / %** button to the left of **Buy**, or press **Space / Y / Triangle** to switch both buttons. A percentage uses available SOL for buys and held tokens for sells. A SOL sale targets the amount you receive after fees and price impact. If the latest quote cannot cover it, the sale is cancelled.

**3 · Take profit or cut a loss**<br>
Open a holding in **Portfolio**, choose **Sell** and select a size. Review realized P&L in **Profile**. To cash out, reverse the direction in **Wallet** and confirm the transfer to BuckMe.

| Action | Keyboard | Xbox / PlayStation |
| --- | :---: | :---: |
| Navigate | Arrow keys | D-pad |
| Confirm | Shift or Enter | A / Cross |
| Back | R | B / Circle |
| Exit from any screen | Hold R for 1 second | Hold B / Circle for 1 second |
| Next market | Tab | RB / R1 |
| Previous market | — | LB / L1 |
| Change memecoin ranking or edit a Wallet amount | Space | Y / Triangle |

<details>
<summary><b>Exact amounts, quick orders and pending trades</b></summary>

- **Wallet** · Type a whole dollar amount or move between digits with ← → and adjust them with ↑ ↓. Back cancels editing. Press Space or Y / Triangle again outside the editor to return to percentages.
- **Profile** · Select the top switch to move between **Trade history** and **Quick orders**. Set separate Buy and Sell sizes from 0.01 to 1,000,000 SOL or 10% to 100%. Switch modes with Space or Y / Triangle.
- **Orders** · Each fill includes a 0.3% fee. Low liquidity can worsen your price. Leaving a chart keeps an order active. Closing the app cancels unfilled orders.
- **SOL** · Use **Wallet** to exchange BuckMe and SOL. Existing SOL positions can still be sold from **Portfolio**.

</details>

## Inside the app

### Markets

<img src="docs/images/coins.png" width="100%" alt="Market tabs and memecoin rankings">

Browse Pump.fun and PumpSwap tokens, major crypto and tokenized stocks. Switch between **Trending**, **Movers**, **New** and **Most holders**.

### Trading

<img src="docs/images/trade.png" width="100%" alt="Price chart and open position">

Follow five-minute price history and see your open position change in USD. Tokenized stock prices can differ from the underlying shares.

### Wallet

<img src="docs/images/wallet.png" width="100%" alt="BuckMe and SOL exchange">

Check the SOL rate, exchange BuckMe and get a receipt when you withdraw.

### Profile

<img src="docs/images/profile.png" width="100%" alt="Profile with profit and loss history">

Track realized P&L in SOL, win rate and your last 500 fills.

## Story saves and backups

> [!IMPORTANT]
> **Save your game after trading.** Loading an older story save restores its SOL, positions and trade history. Prices refresh when you reopen the app. Quick order presets are shared across saves.

Back up your story saves together with **`wallet.key`** and the **`snapshots`** folder, if present, in `%LOCALAPPDATA%\PumpDump`. The key is created when you first save account data. Keep it private. Losing it can make the account unrecoverable.

<details>
<summary><b>Moving to another PC or a Wine / Proton prefix</b></summary>

Copy the key and snapshots to the same location in the destination Windows profile or game prefix. Back up any existing key before replacing it.

For saves from 0.6.0, load each one under the original Windows account with the updated mod, complete a trade or exchange and save to a new slot before moving it.

</details>

## Troubleshooting

| Problem | Try this |
| --- | --- |
| Missing phone icon | Press ↓ on the last row to check the next page. Check for `loaded plugin 'PumpDump.asi'` in `vise.log` next to `vodka.exe`. If missing, verify the runner folder and VISE plugin path. |
| Missing or outdated `vise.log` | Check that VISE is installed beside the runner. In `Program Files`, try launching VODKA once as administrator to check for a permissions issue. For everyday use, allow your account to write to the log. |
| Offline, stale prices or missing history | Check your connection and leave the chart open for another attempt. New pools may have little history. **Last known** marks a stale quote. |
| Story account unavailable | Wait for Story Mode to load. If the account stays locked, restore the matching key and snapshots before reloading the save. |
| BuckMe transfer declined | Check your balance and SOL rate. Reopen Wallet after the balance refreshes. If you cannot tell whether a transfer went through, reload a known good save before trying again. |

### Reporting an issue

[Open a bug report](https://github.com/cursssed/PumpDump/issues/new?template=bug_report.md) with the steps and time in UTC. Include the relevant lines from `PumpDump.log` or `PumpDump.previous.log` in `%LOCALAPPDATA%\PumpDump`. Remove personal details. Never attach keys, snapshots, profiles or game saves.

## Network requests

The app requests market data only while open. Providers can see your IP address, request times and the public token addresses you look up. Logs stay on your device.

<details>
<summary><b>View all external URLs</b></summary>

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
| Crypto list | `https://api.kraken.com/0/public/Ticker?pair=XBTUSD,ETHUSD,XRPUSD,ADAUSD,AVAXUSD,LINKUSD,DOTUSD,LTCUSD` |
| Crypto quote | `https://api.kraken.com/0/public/Ticker?pair={pair}` (one pair from the list above or SOLUSD for existing positions) |
| Stocks list | `https://api.dexscreener.com/tokens/v1/solana/{comma-separated-mints}` |
| Stock logo | `https://cdn.prod.website-files.com/655f3efc4be468487052e35a/{image-id}_{ticker}.png` |
| Token quote | `https://api.dexscreener.com/tokens/v1/solana/{mint}` |
| Quote fallback | `https://api.geckoterminal.com/api/v2/networks/solana/tokens/{mint}/pools?include=base_token` |
| SOL/USD | `https://api.coinbase.com/v2/prices/SOL-USD/spot` |
| Rate fallbacks | `https://api.kraken.com/0/public/Ticker?pair=SOLUSD` |
| | `https://api.coingecko.com/api/v3/simple/price?ids=solana&vs_currencies=usd` |
| Token icon | `https://cdn.dexscreener.com/tokens/solana/{mint}.png?format=png` |
| Optional icon redirect | `https://cdn.dexscreener.com/cms/images/{image-id}?width=64&height=64&quality=90&format=png` |

The [stock catalog](src/providers/catalog.rs) lists individual token addresses and logo paths. The final row is an example of a token icon redirect. Its image ID and query parameters can vary.

</details>

## Credits

Thanks to [@kgbcupcake](https://github.com/kgbcupcake) for the [Proton controller and BuckMe fixes](https://github.com/cursssed/PumpDump/issues/1), and to [VISE](https://github.com/letilav0/VISE), [Phone Kit](https://github.com/dazacode/phone-kit), vise-trailer and Palmshift for the phone integration and research.

[Changelog](CHANGELOG.md) · [Contributing](CONTRIBUTING.md) · [License](LICENSE) · [Phone Kit](PHONE-KIT-LICENSE) · [VISE](VISE-LICENSE) · [VODKA](VODKA-LICENSE)

---

portwatch verif: 
portwatch-verify-tlnpr11mnyml
