use super::*;
use crate::{providers::spot, Coin};
use image::{Rgba, RgbaImage};
#[test]
#[ignore = "queries live market lists, quotes and visible logos"]
fn live_sections() {
    use crate::providers::Market;
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let mut app = App::default();
            app.visible(true);
            let market = Market::new();
            let mut preview = RgbaImage::new(3 * WIDTH as u32, HEIGHT as u32);
            for section in 0..3 {
                let rows = market.section(section).await;
                println!("section {section}: {} assets", rows.len());
                assert!(!rows.is_empty());
                if section > 0 {
                    let focused = market.quote(&rows[0].mint).await.expect("focused quote");
                    assert_eq!(focused.mint, rows[0].mint);
                    assert!(focused.price > 0. && focused.liquidity > 0.);
                    println!("focus {} {}", focused.symbol, focused.price);
                    let mut ledger = crate::domain::Ledger::default();
                    ledger.sol = 1.;
                    assert!(ledger.trade(
                        true,
                        &focused.mint,
                        &focused.symbol,
                        0.1,
                        focused.price,
                        focused.liquidity,
                        100.
                    ));
                    assert!(ledger.trade(
                        false,
                        &focused.mint,
                        &focused.symbol,
                        1.,
                        focused.price,
                        focused.liquidity,
                        100.
                    ));
                    assert!(ledger.realized_sol < 0.);
                }
                app.feed.section = section;
                app.feed.icons.clear();
                for row in rows.iter().take(5).filter(|r| !spot(&r.mint)) {
                    app.feed
                        .icons
                        .insert(row.mint.clone(), market.icon(&row.mint).await);
                }
                let time = now();
                for row in &rows {
                    app.feed.record(row.clone(), time);
                }
                app.feed.lists[section].rows = rows;
                app.feed.lists[section].list_at = time;
                let input = GdiplusStartupInput {
                    GdiplusVersion: 1,
                    ..Default::default()
                };
                let mut token = 0;
                assert_eq!(
                    unsafe { GdiplusStartup(&mut token, &input, null_mut()) },
                    Ok
                );
                let pixels = draw(&mut app);
                unsafe { GdiplusShutdown(token) };
                for (i, p) in pixels.chunks_exact(4).enumerate() {
                    preview.put_pixel(
                        section as u32 * WIDTH as u32 + i as u32 % WIDTH as u32,
                        i as u32 / WIDTH as u32,
                        Rgba([p[2], p[1], p[0], p[3]]),
                    );
                }
            }
            preview.save("build/markets.png").unwrap();
        });
}

#[test]
fn price_formatting() {
    assert_eq!(unit_price(999.999), "$1,000.00");
    assert_eq!(unit_price(106501.2), "$106,501.20");
    assert_eq!(unit_price(0.00231), "$0.00231");
}
#[test]
fn render_preview() {
    let input = GdiplusStartupInput {
        GdiplusVersion: 1,
        ..Default::default()
    };
    let mut token = 0;
    assert_eq!(
        unsafe { GdiplusStartup(&mut token, &input, null_mut()) },
        Ok
    );

    let mut app = App::default();
    app.visible(true);
    app.bank = Some(750);
    app.wallet.sol = 2.5;
    let time = now();
    app.feed.rate = 100.;
    app.feed.rate_at = time;
    app.feed.lists[0].list_at = time;
    let coins = [
        ("Mint Club", "MINT", 0x85e6b9),
        ("Night Ferry", "NITE", 0x8097ef),
        ("Mango", "MNGO", 0xffb661),
        ("Echo Park", "ECHO", 0xebb6ee),
        ("Disco Shrimp", "SHRMP", 0xff9088),
    ];
    for (i, (name, symbol, tint)) in coins.into_iter().enumerate() {
        let coin = Coin {
            mint: format!("SYN{i}t111111111111111111111111pump"),
            name: name.into(),
            symbol: symbol.into(),
            cap: 134_000. - i as f64 * 8_000.,
            price: 0.000134,
            change: if i % 2 == 0 { 12.4 } else { -32.7 },
            liquidity: 50_000.,
        };
        let mut avatar = Vec::with_capacity(48 * 48 * 4);
        let tint = (tint as u32).to_le_bytes();
        for y in 0i32..48 {
            for x in 0i32..48 {
                let light = (x - 24).pow(2) + (y - 24).pow(2) < 14 * 14;
                let level = if light { 78 + (x + y) % 18 } else { 22 + y / 2 };
                avatar.extend(
                    tint[..3]
                        .iter()
                        .map(|channel| (i32::from(*channel) * level / 100) as u8),
                );
                avatar.push(255);
            }
        }
        app.feed.icons.insert(coin.mint.clone(), avatar);
        app.feed.lists[0].rows.push(coin.clone());
        app.feed.record(coin, time);
    }

    let mut preview = RgbaImage::new(4 * WIDTH as u32, HEIGHT as u32);
    let mut capture = |index: u32, app: &mut App| {
        let pixels = draw(app);
        assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
        assert_eq!(&pixels[..4], &[0x0b, 0x0a, 0x09, 0xff]);
        assert!(pixels
            .chunks_exact(4)
            .any(|pixel| pixel == [0xaf, 0xef, 0x87, 0xff]));
        for (i, pixel) in pixels.chunks_exact(4).enumerate() {
            let x = i as u32 % WIDTH as u32;
            let y = i as u32 / WIDTH as u32;
            preview.put_pixel(
                index * WIDTH as u32 + x,
                y,
                Rgba([pixel[2], pixel[1], pixel[0], pixel[3]]),
            );
        }
    };
    // Every crypto mark must stay inside its tile, away from the header.
    let fixture_icons = app.feed.icons.clone();
    let baseline = draw(&mut app);
    for &(pair, _, symbol, name) in crate::providers::CRYPTO {
        app.feed.section = 1;
        app.feed.lists[1].rows = vec![Coin {
            mint: format!("kraken:{pair}"),
            symbol: symbol.into(),
            name: name.into(),
            price: 1.,
            ..Default::default()
        }];
        let image = draw(&mut app);
        assert!(
            image[..360 * 55 * 4] == baseline[..360 * 55 * 4],
            "header changed: {symbol}"
        );
    }
    app.feed.section = 0;
    app.feed.icons = fixture_icons;
    capture(0, &mut app);
    assert!(app.feed.wanted.len() == 5);

    let mut coin = app.feed.lists[0].rows[0].clone();
    app.feed.focus = coin.mint.clone();
    app.detail = true;
    for multiplier in [
        1.1, 0.9, 0.95, 1.3, 1.2, 1.3, 1.1, 1.5, 2.1, 2.5, 2., 4., 5., 3., 1.7, 1.3, 1.4,
    ] {
        coin.price = 0.000134 * multiplier;
        app.feed.record(coin.clone(), time);
    }
    for (buy, price) in [
        (true, 0.000134),
        (false, 0.00009),
        (true, 0.00011),
        (false, 0.00017),
    ] {
        assert!(app
            .wallet
            .trade(buy, &coin.mint, &coin.symbol, 0.25, price, 50000., 100.));
    }
    capture(1, &mut app);
    assert_eq!(app.feed.wanted, [coin.mint].into());

    app.detail = false;
    app.tab = 2;
    app.profile_row = 1;
    capture(2, &mut app);
    app.tab = 3;
    app.profile_row = 2;
    app.feed.rates = [98., 98.3, 98.1, 98.9, 99., 99.5, 99.2, 99.6, 100.].into();
    capture(3, &mut app);
    assert!(app.feed.wanted.is_empty());
    unsafe { GdiplusShutdown(token) };

    std::fs::create_dir_all("build").unwrap();
    preview.save("build/preview.png").unwrap();
    image::save_buffer(
        "build/icon.png",
        &crate::platform::vise::icon::rgba(),
        64,
        64,
        image::ColorType::Rgba8,
    )
    .unwrap();
}
