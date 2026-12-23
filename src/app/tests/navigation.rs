use super::*;
use crate::Order;
#[test]
fn payout_keeps_fractional_dollars_and_resets_on_load() {
    let dir = Fixture::new();
    let mut a = App::default();
    let b = bind_new(&mut a, &dir);
    a.visible(true);
    for sort in [1, 2, 3, 0] {
        a.key(VK_SPACE);
        assert_eq!(a.feed.sort, sort)
    }
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    a.bank = Some(27);
    a.wallet.sol = 1.234;
    a.key(VK_LEFT);
    a.key(VK_RETURN);
    a.size = 3;
    assert_eq!(a.exchange_quote(), Some((123, 1.23)));
    a.key(VK_UP);
    tick(&b, || a.key(VK_RETURN));
    assert_eq!(a.bank, Some(150));
    assert!(a
        .receipt
        .is_some_and(|(amount, until)| amount == 123 && until > now()));
    assert!((a.wallet.sol - 0.004).abs() < 1e-10);
    assert!(a.exchange_quote().is_none());
    a.feed.order = Some(Order::default());
    a.apply_story(Some((2, Vec::new())));
    assert!(a.receipt.is_none() && a.bank.is_none() && a.feed.order.is_none());
    assert_eq!(a.wallet.sol, 0.);
}
#[test]
fn market_tabs_isolate_lists_and_orders() {
    let dir = Fixture::new();
    let mut a = App::default();
    let bridge = bind_new(&mut a, &dir);
    let mut bytes = Vec::new();
    a.visible(true);
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    a.wallet.sol = 2.;
    a.key(VK_PRIOR);
    assert_eq!(a.feed.section, 2);
    a.key(VK_TAB);
    for (i, id) in [
        "kraken:XBTUSD",
        "XsbEhLAtcf6HdfpFZ5xEMdqW8nfAvcsP5bdudRLJzJp",
    ]
    .iter()
    .enumerate()
    {
        a.key(VK_TAB);
        assert_eq!(a.feed.section, i + 1);
        let mut coin = Coin {
            mint: id.to_string(),
            symbol: "test".into(),
            price: 100.,
            liquidity: 1e6,
            ..Default::default()
        };
        a.feed.lists[i + 1].rows.push(coin.clone());
        a.feed.record(coin.clone(), now());
        a.key(VK_RETURN);
        a.key(VK_TAB);
        assert_eq!(a.feed.focus, *id);
        assert_eq!(a.feed.section, i + 1);
        a.key(VK_RETURN);
        let order = a.feed.order.take().unwrap();
        a.key(VK_R);
        a.key(VK_TAB);
        coin.price = 101.;
        a.feed.record(coin.clone(), now());
        a.feed.result = Some((order, coin));
        bytes = tick(&bridge, || a.finish());
        assert!(a.wallet.positions.contains_key(*id));
        assert!(a.items().is_empty());
        a.key(VK_PRIOR);
        assert_eq!(a.items()[0].price, 101.);
    }
    a.key(VK_RIGHT);
    a.key(VK_TAB);
    assert_eq!(a.feed.section, 2);
    assert_eq!(a.items().len(), 2);
    let mut restored = App::default();
    restored.bind(dir.0.clone(), bridge);
    restored.apply_story(Some((2, bytes)));
    assert_eq!(restored.wallet.history.len(), 2);
    assert_eq!(restored.wallet.positions.len(), 2);
}
#[test]
fn navigation_exchange_dump_and_hide() {
    let dir = Fixture::new();
    let mut app = App::default();
    let bridge = bind_new(&mut app, &dir);
    app.visible(true);
    app.feed.lists[0].list_failed = true;
    app.feed.rate_failed = true;
    app.key(VK_LEFT);
    app.key(VK_UP);
    app.key(VK_RETURN);
    assert_eq!(app.wallet.sol, 0.0);
    assert_eq!(app.notice, "SOL/USD unavailable");

    app.key(VK_RIGHT);
    app.feed.lists[0].list_failed = false;
    app.feed.rate_failed = false;
    app.feed.rate = 100.0;
    app.feed.rate_at = now();
    let mut coin = Coin {
        mint: "mint".to_owned(),
        symbol: "COIN".to_owned(),
        name: "Coin fixture".to_owned(),
        price: 0.000134,
        cap: 134000.0,
        change: 12.4,
        liquidity: 50000.0,
    };
    app.feed.lists[0].rows.push(coin.clone());
    app.feed.record(coin.clone(), now());
    app.key(VK_LEFT);
    assert_eq!(app.tab, 3);
    app.key(VK_LEFT);
    assert_eq!(app.tab, 2);
    app.key(VK_RETURN);
    assert!(app.presets);
    app.key(VK_DOWN);
    app.key(VK_RETURN);
    assert_eq!(app.amount(), 0.25);
    app.key(VK_UP);
    app.key(VK_RETURN);
    app.key(VK_RIGHT);
    app.key(VK_UP);
    assert_eq!(app.exchange_quote(), Some((250, 2.5)));
    let before_buy = tick(&bridge, || app.key(VK_RETURN));
    assert_eq!(app.bank, Some(750));
    assert_eq!(app.wallet.sol, 2.5);

    app.key(VK_RIGHT);
    app.key(VK_RETURN);
    assert!(app.detail && app.feed.order.is_none());
    app.key(VK_RETURN);
    let buy = app.feed.order.take().unwrap();
    app.feed.result = Some((buy, coin.clone()));
    tick(&bridge, || app.finish());
    assert_eq!(app.wallet.positions.len(), 1);
    assert_eq!(app.wallet.sol, 2.25);

    app.key(VK_R);
    app.key(VK_RIGHT);
    app.key(VK_RETURN);
    assert!(app.detail && !app.buy);
    app.key(VK_RETURN);
    let sell = app.feed.order.take().unwrap();
    assert_eq!(sell.fraction, 1.0);
    coin.price *= 0.01;
    app.feed.result = Some((sell, coin.clone()));
    let after_sell = tick(&bridge, || app.finish());
    assert!(app.wallet.positions.is_empty());
    assert!(app.wallet.sol < 2.26);
    assert_eq!(app.notice, "Late exit - dumped!");

    let mut restored = App::default();
    restored.bind(dir.0.clone(), bridge);
    restored.apply_story(Some((2, after_sell.clone())));
    assert_eq!(restored.wallet.history.len(), 2);
    restored.apply_story(Some((3, before_buy)));
    assert_eq!(restored.wallet.sol, 2.5);
    assert!(restored.wallet.history.is_empty());
    restored.apply_story(Some((4, after_sell)));
    assert!(!restored.locked);
    assert_eq!(restored.wallet.sol, app.wallet.sol);
    assert_eq!(restored.bid, app.bid);
    assert_eq!(restored.wallet.history.len(), 2);
    restored.visible(true);
    restored.key(VK_RIGHT);
    restored.key(VK_RIGHT);
    restored.key(VK_UP);
    assert_eq!(restored.profile_row, 2);
    restored.key(VK_DOWN);
    assert_eq!(restored.profile_row, 0);
    restored.key(VK_R);
    assert!(!restored.feed.active);

    app.key(VK_LEFT);
    app.key(VK_RETURN);
    assert!(app.feed.order.is_some());
    app.feed.icons.insert(coin.mint.clone(), vec![0; 9216]);
    app.feed.wanted.insert(coin.mint.clone());
    app.visible(false);
    assert!(app.feed.order.is_none() && !app.feed.active);
    assert!(app.feed.icons.is_empty() && app.feed.wanted.is_empty());
    assert_eq!(app.notice, "Hidden · order cancelled");
    app.visible(true);
    app.key(VK_RETURN);
    assert!(app.feed.order.is_none());
}

#[test]
fn wallet_review_and_cancel_never_debit_until_confirmed() {
    let dir = Fixture::new();
    let mut a = App::default();
    let bridge = bind_new(&mut a, &dir);
    a.visible(true);
    a.bank = Some(500);
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    a.key(VK_LEFT);
    a.key(VK_DOWN);
    a.key(VK_RETURN);
    assert_eq!(a.exchange_quote(), Some((250, 2.5)));
    a.key(VK_DOWN);
    assert_eq!(a.profile_row, 2);
    a.key(VK_SPACE);
    a.key(VK_UP);
    a.key(VK_R);
    assert!(a.editor.is_none() && a.exact.is_none() && a.feed.active);
    a.key(VK_SPACE);
    for digit in b"125" {
        a.key(u16::from(*digit));
    }
    a.key(VK_RETURN);
    assert_eq!(a.profile_row, 2);
    assert_eq!(a.bank, Some(500));
    assert_eq!(a.wallet.sol, 0.);
    tick(&bridge, || a.key(VK_RETURN));
    assert_eq!(a.bank, Some(375));
    assert_eq!(a.wallet.sol, 1.25);
    a.key(VK_R);
    assert!(!a.feed.active);
}

#[test]
fn shared_order_mode_and_large_sizes_survive_reload() {
    let dir = Fixture::new();
    let mut a = App::default();
    let bridge = bind_new(&mut a, &dir);
    a.visible(true);
    a.detail = true;
    a.bid = 8;
    a.key(VK_DOWN);
    assert_eq!(a.amount(), 25.);
    a.key(VK_LEFT);
    assert!(a.mode_focus);
    a.key(VK_RETURN);
    assert!(a.percent() && a.feed.order.is_none());
    assert_eq!(a.size_label(true), "25%");
    assert_eq!(a.size_label(false), "100%");
    a.key(VK_RIGHT);
    a.key(VK_DOWN);
    a.key(VK_RIGHT);
    a.key(VK_UP);
    assert_eq!(a.size_label(false), "50%");
    let mut restored = App::default();
    restored.bind(dir.0.clone(), bridge);
    assert!(restored.percent());
    assert_eq!(restored.size_label(true), "50%");
    restored.detail = true;
    restored.key(VK_SPACE);
    assert_eq!(restored.size_label(true), "25 SOL");
    assert_eq!(restored.size_label(false), "0.1 SOL");
}

#[test]
fn exact_sell_requotes_net_sol_and_rejects_unfillable_dump() {
    let dir = Fixture::new();
    let mut a = App::default();
    let bridge = bind_new(&mut a, &dir);
    a.visible(true);
    a.wallet.sol = 40000.;
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    let mut coin = Coin {
        mint: "coin".into(),
        symbol: "TEST".into(),
        price: 2.,
        liquidity: 1e9,
        ..Default::default()
    };
    a.feed.lists[0].rows.push(coin.clone());
    a.feed.record(coin.clone(), now());
    a.key(VK_RETURN);
    a.key(VK_SPACE);
    a.key(VK_RETURN);
    let order = a.feed.order.take().unwrap();
    assert_eq!(order.fraction, 0.25);
    a.feed.result = Some((order, coin.clone()));
    tick(&bridge, || a.finish());
    assert_eq!(a.wallet.sol, 30000.);
    a.key(VK_SPACE);
    a.key(VK_RIGHT);
    a.sell_sol = App::SIZES.iter().position(|v| *v == 5000.).unwrap();
    a.key(VK_RETURN);
    let sale = a.feed.order.take().unwrap();
    coin.price = 3.;
    a.feed.result = Some((sale, coin.clone()));
    a.key(VK_SPACE);
    tick(&bridge, || a.finish());
    assert!((a.wallet.sol - 35000.).abs() < 1e-8);
    a.key(VK_SPACE);
    a.key(VK_RETURN);
    let sale = a.feed.order.take().unwrap();
    let units = a.wallet.positions["coin"].units;
    coin.price = 0.01;
    a.feed.result = Some((sale, coin));
    a.finish();
    assert_eq!(a.wallet.positions["coin"].units, units);
    assert_eq!(a.wallet.history.len(), 2);
}

#[test]
fn legacy_sol_position_can_only_be_sold() {
    let dir = Fixture::new();
    let mut a = App::default();
    let bridge = bind_new(&mut a, &dir);
    a.visible(true);
    a.feed.rate = 100.;
    a.feed.rate_at = now();
    a.wallet.sol = 5.;
    let c = Coin {
        mint: "kraken:SOLUSD".into(),
        symbol: "SOL".into(),
        price: 100.,
        liquidity: 1e6,
        ..Default::default()
    };
    assert!(a.wallet.trade(
        true,
        &c.mint,
        &c.symbol,
        0.5,
        c.price,
        c.liquidity,
        a.feed.rate
    ));
    a.feed.record(c.clone(), now());
    a.key(VK_RIGHT);
    a.key(VK_RETURN);
    assert!(a.detail && !a.buy);
    a.key(VK_LEFT);
    a.key(VK_RETURN);
    assert!(a.feed.order.is_none());
    a.key(VK_RIGHT);
    a.key(VK_RETURN);
    a.feed.result = Some((a.feed.order.take().unwrap(), c));
    tick(&bridge, || a.finish());
    assert!(a.wallet.positions.is_empty());
}
