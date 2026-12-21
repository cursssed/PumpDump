//! Offline gallery rendered through the handset drawing code, without a running game.
use crate::{
    market::{CRYPTO, STOCKS},
    model::App,
    now, view, Coin, Order,
};
use image::{imageops, RgbaImage};
use std::path::Path;
use windows_sys::Win32::Graphics::GdiPlus::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

struct Album {
    frames: Vec<RgbaImage>,
}
impl Album {
    fn shot(&mut self, a: &mut App, title: &str) {
        let icons = a.feed.icons.clone();
        let mut px = view::draw(a);
        a.feed.icons = icons;
        for c in px.chunks_exact_mut(4) {
            c.swap(0, 2)
        }
        let frame = RgbaImage::from_raw(360, 720, px).unwrap();
        frame
            .save(format!(
                "build/screens/{:02}-{title}.png",
                self.frames.len() + 1
            ))
            .unwrap();
        self.frames.push(frame);
    }
    fn finish(self) {
        let mut sheet = RgbaImage::from_pixel(
            4 * 372 + 12,
            732 * (self.frames.len() as u32).div_ceil(4) + 12,
            image::Rgba([38, 40, 44, 255]),
        );
        for (i, frame) in self.frames.iter().enumerate() {
            let i = i as i64;
            imageops::replace(&mut sheet, frame, 12 + i % 4 * 372, 12 + i / 4 * 732);
        }
        sheet.save("build/screens.png").unwrap();
        println!("Rendered {} screens", self.frames.len());
    }
}

pub fn render() {
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..Default::default()
    };
    let mut token = 0;
    assert_eq!(
        unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) },
        Ok
    );
    std::fs::create_dir_all(Path::new("build/screens")).unwrap();
    let mut album = Album { frames: Vec::new() };
    let mut a = App::default();
    a.visible(true);
    album.shot(&mut a, "loading");
    a.feed.lists[0].list_failed = true;
    a.feed.rate_failed = true;
    album.shot(&mut a, "offline");
    a.feed.lists[0].list_failed = false;
    a.feed.rate_failed = false;
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    a.bank = Some(2750);
    a.wallet.sol = 5.;
    let mut ids = Vec::new();
    for (section, items) in [
        vec![
            ("demo1", "MINT", "Mint Club"),
            ("demo2", "ECHO", "Echo Park"),
            ("demo3", "NITE", "Night Ferry"),
            ("demo4", "MNGO", "Mango"),
            ("demo5", "SHRMP", "Disco Shrimp"),
        ],
        CRYPTO.iter().take(5).map(|r| (r.0, r.2, r.3)).collect(),
        STOCKS.iter().take(5).map(|r| (r.0, r.1, r.2)).collect(),
    ]
    .into_iter()
    .enumerate()
    {
        for (i, (id, symbol, name)) in items.into_iter().enumerate() {
            let mint = if section == 1 {
                format!("kraken:{id}")
            } else {
                id.to_owned()
            };
            if i == 0 {
                ids.push(mint.clone());
            }
            let price = [
                [0.000134, 0.000102, 0.00009, 0.000077, 0.000065],
                [45541., 1504., 100., 1.4, 0.28],
                [337., 140., 460., 266., 335.],
            ][section][i];
            let c = Coin {
                mint: mint.clone(),
                name: name.into(),
                symbol: symbol.into(),
                price,
                cap: price * 1e9,
                liquidity: 42000.,
                change: [12.4, -32.7, 18.3, -7.2, 3.8][i],
            };
            if section == 0 {
                let rgb = [
                    [128, 227, 180],
                    [173, 131, 255],
                    [252, 174, 90],
                    [101, 172, 251],
                    [240, 133, 172],
                ][i];
                let mut pixels = Vec::new();
                for y in 0i32..48 {
                    for x in 0i32..48 {
                        let k = if (x - 24).pow(2) + (y - 24).pow(2) < 225 {
                            80 + (x + y) % 18
                        } else {
                            18 + y / 2
                        };
                        for channel in rgb.into_iter().rev() {
                            pixels.push((channel * k / 100) as u8)
                        }
                        pixels.push(255);
                    }
                }
                a.feed.icons.insert(mint.clone(), pixels);
                a.feed.holders.insert(mint.clone(), (5 - i) as u64 * 730);
            }
            a.feed.lists[section].rows.push(c.clone());
            a.feed.lists[section].list_at = now();
            a.feed.record(c, now());
        }
    }
    for (sort, title) in ["trending", "movers", "new", "most-holders"]
        .into_iter()
        .enumerate()
    {
        a.feed.sort = sort;
        if sort > 0 {
            let mut rows = a.feed.lists[0].rows.clone();
            if sort == 1 {
                rows.sort_by(|x, y| y.change.abs().total_cmp(&x.change.abs()));
            }
            if sort == 2 {
                rows.reverse();
            }
            a.feed.lists[2 + sort].rows = rows;
            a.feed.lists[2 + sort].list_at = now();
        }
        album.shot(&mut a, title);
    }
    a.feed.sort = 0;
    a.detail = true;
    a.feed.focus = ids[0].clone();
    album.shot(&mut a, "waiting-for-history");
    for c in a.feed.latest.values() {
        let h = a.feed.history.get_mut(&c.mint).unwrap();
        h.clear();
        for i in 0..65 {
            let t = i as f64;
            let shape = 0.1 * (t * 0.19).sin()
                + 0.04 * (t * 0.54).cos()
                + 0.05 * (t * 0.91).sin()
                + 0.006 * (t - 64.);
            h.push_back(c.price * (1. + shape * c.change.signum()));
        }
        h.push_back(c.price);
        a.feed.historical.insert(c.mint.clone());
    }
    album.shot(&mut a, "buy");
    a.feed.order = Some(Order::default());
    album.shot(&mut a, "order-pending");
    a.feed.order = None;
    a.detail = false;
    a.feed.focus.clear();
    for (i, name) in [(1, "crypto"), (2, "stocks")] {
        a.feed.section = i;
        album.shot(&mut a, name);
        a.detail = true;
        a.feed.focus = ids[i].clone();
        album.shot(&mut a, &format!("{name}-chart"));
        a.detail = false;
        a.feed.focus.clear();
    }
    a.feed.section = 0;
    a.tab = 1;
    album.shot(&mut a, "portfolio-empty");
    a.tab = 2;
    album.shot(&mut a, "profile-empty");
    for (i, p) in [
        1.12, 1.31, 0.64, 1.14, 1.27, 0.69, 1.52, 1.34, 0.93, 1.05, 1.13, 0.82, 1.48,
    ]
    .into_iter()
    .enumerate()
    {
        let c = &a.feed.latest[&ids[i % 3]];
        for (buy, price) in [(true, c.price), (false, c.price * p)] {
            a.wallet.trade(
                buy,
                &c.mint,
                &c.symbol,
                if buy { 0.06 } else { 1. },
                price,
                c.liquidity,
                100.,
            );
        }
    }
    for (id, mult) in [("demo1", 0.74), ("demo2", 1.3), ("demo3", 1.)] {
        let c = &a.feed.latest[id];
        a.wallet
            .trade(true, id, &c.symbol, 0.1, c.price * mult, c.liquidity, 100.);
    }
    album.shot(&mut a, "profile-pnl");
    a.profile_row = 5;
    album.shot(&mut a, "trade-history");
    a.presets = true;
    a.profile_row = 1;
    album.shot(&mut a, "quick-buy");
    a.profile_row = 2;
    album.shot(&mut a, "quick-sell");
    a.feed.apply_quote(
        Coin {
            mint: "demo3".into(),
            ..Default::default()
        },
        now(),
    );
    a.tab = 1;
    album.shot(&mut a, "portfolio");
    a.detail = true;
    for (id, name, buy) in [
        ("demo1", "open-profit", true),
        ("demo2", "sell-loss", false),
        ("demo3", "no-liquidity", false),
    ] {
        a.feed.focus = id.into();
        a.buy = buy;
        album.shot(&mut a, name);
    }
    a.feed.focus = "demo1".into();
    a.feed.quote_failed = true;
    album.shot(&mut a, "stale-quote");
    a.feed.quote_failed = false;
    a.say("Late exit - dumped!");
    album.shot(&mut a, "dump");
    a.until = 0;
    a.feed.focus.clear();
    a.detail = false;
    a.tab = 3;
    a.profile_row = 0;
    a.feed.rates = [98., 98.3, 98.1, 98.9, 99., 99.5, 99.2, 99.6, 100.].into();
    album.shot(&mut a, "wallet");
    a.profile_row = 1;
    album.shot(&mut a, "percent");
    a.key(VK_SPACE);
    album.shot(&mut a, "exact-empty");
    for k in [VK_1, VK_2, VK_5, VK_LEFT] {
        a.key(k)
    }
    album.shot(&mut a, "edit-amount");
    a.key(VK_RETURN);
    album.shot(&mut a, "deposit-exact");
    a.wallet.sol += 1.25;
    a.bank = Some(2625);
    a.say("SOL received");
    album.shot(&mut a, "sol-received");
    a.until = 0;
    a.deposit = false;
    album.shot(&mut a, "withdraw-exact");
    a.wallet.sol -= 1.25;
    a.bank = Some(2750);
    a.receipt = Some((125, now() + 5500));
    a.say("BuckMe transfer complete");
    album.shot(&mut a, "buckme-receipt");
    a.receipt = None;
    a.until = 0;
    a.exact = None;
    album.shot(&mut a, "withdraw-percent");
    a.exact = Some(99999);
    album.shot(&mut a, "insufficient-funds");
    a.exact = None;
    a.bank = None;
    album.shot(&mut a, "bank-unavailable");
    a.bank = Some(2750);
    a.feed.rate_failed = true;
    album.shot(&mut a, "rate-offline");
    a.feed.rate_failed = false;
    a.locked = true;
    album.shot(&mut a, "story-locked");
    a.locked = false;
    a.tab = 2;
    a.unsaved = true;
    album.shot(&mut a, "settings-in-memory");
    a.unsaved = false;
    a.tab = 3;
    a.key(VK_SPACE);
    for k in [VK_2, VK_5, VK_0] {
        a.key(k)
    }
    album.shot(&mut a, "edit-withdrawal");
    album.finish();
    unsafe { GdiplusShutdown(token) }
}
