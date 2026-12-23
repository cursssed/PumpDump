use super::*;
#[test]
fn settings_only_migration_and_invalid_story_load() {
    let dir = Fixture::new();
    fs::write(
        dir.file("paper.json"),
        r#"{"positions":{"token":{"costSol":0.125,"symbol":"OLD","units":12.5}},"quickBuy":3,"quickSell":2.0,"sol":2,"usd":675.25}"#,
    ).unwrap();
    let mut app = App::default();
    let bridge = bind_new(&mut app, &dir);
    assert_eq!((app.bid, app.ask), (3, 3));
    assert_eq!(app.wallet.sol, 0.0);
    assert!(app.wallet.positions.is_empty());

    fs::create_dir(dir.file("settings.json.tmp")).unwrap();
    app.bid = 4;
    assert!(!app.persist_presets());
    assert!(app.unsaved);
    assert_eq!(app.amount(), 0.5);
    fs::remove_dir(dir.file("settings.json.tmp")).unwrap();
    assert!(app.persist_presets());
    assert!(!app.unsaved);
    let data: Value =
        serde_json::from_slice(&fs::read(dir.file("settings.json")).unwrap()).unwrap();
    assert_eq!(
        data,
        serde_json::json!({"quickBuy": 4, "quickSell": 3, "buyPercent": 1, "sellSol": 2})
    );

    let mut restored = App::default();
    restored.bind(dir.0.clone(), bridge);
    assert_eq!((restored.bid, restored.ask), (4, 3));
    restored.apply_story(Some((2, b"invalid snapshot".to_vec())));
    assert!(restored.locked);
    assert_eq!(restored.amount(), 0.5);
    restored.apply_story(Some((3, Vec::new())));
    assert!(!restored.locked);
    assert!(restored.wallet.positions.is_empty());
    assert_eq!(restored.amount(), 0.5);
}

#[test]
fn history_legacy_partial_sale_and_reload() {
    let old = serde_json::json!({"sol": 5, "positions": {}});
    let mut ledger = Ledger::from_json(&old).unwrap();
    assert_eq!(ledger.realized_sol, 0.0);
    assert!(ledger.history.is_empty());
    assert!(ledger.trade(true, "a", "AAA", 0.4, 1., 1e6, 100.));
    assert!(ledger.trade(true, "a", "AAA", 0.5, 2., 1e6, 100.));
    assert_eq!(ledger.history[0].sol, 2.);
    assert_eq!(ledger.history[1].pnl_sol, 0.);
    let units = ledger.positions["a"].units;
    assert!(ledger.trade(false, "a", "AAA", 0.25, 4., 1e6, 100.));
    let sale = &ledger.history[2];
    assert!(!sale.buy && sale.pnl_sol > 0.);
    assert_eq!(sale.units, units / 4.);
    assert!((sale.pnl_sol - (sale.sol - 3.5 / 4.)).abs() < 1e-12);
    assert_eq!(ledger.realized_sol, sale.pnl_sol);
    let dir = Fixture::new();
    let bytes = crate::storage::snapshot::encode(&dir.0, &ledger).unwrap();
    let mut restored = crate::storage::snapshot::decode(&dir.0, &bytes).unwrap();
    let mut data = serde_json::to_value(&ledger).unwrap();
    assert_eq!(restored.history, ledger.history);
    assert_eq!(restored.realized_sol, ledger.realized_sol);
    assert!(restored.trade(false, "a", "AAA", 1., 0.01, 1e6, 100.));
    assert!(restored.history[3].pnl_sol < 0.);
    assert!((restored.realized_sol - (restored.sol - 5.)).abs() < 1e-12);
    assert!(!restored.trade(false, "a", "AAA", 1., 1., 1e6, 100.));
    assert_eq!(restored.history.len(), 4);
    data["history"][0]["pnlSol"] = Value::from(1.);
    assert!(Ledger::from_json(&data).is_none());
}

// Fixed example of the v0.6.2 ledger after a partial sale. Compare fields in
// both directions so renaming a serde key cannot silently break older saves.
#[test]
fn legacy_ledger_survives_story_switch_and_reencode() {
    let dir = Fixture::new();
    let mut app = App::default();
    let _bridge = bind_new(&mut app, &dir);
    let old = serde_json::json!({
        "history":[
            {"symbol":"MEME","mint":"mint","buy":true,"units":100.0,"sol":2.0,"pnlSol":0.0,"time":100},
            {"symbol":"MEME","mint":"mint","buy":false,"units":50.0,"sol":1.5,"pnlSol":0.5,"time":101}
        ],
        "realizedSol":0.5,
        "positions":{"mint":{"costSol":1.0,"symbol":"MEME","units":50.0}},
        "sol":23.5
    });
    let ledger = Ledger::from_json(&old).unwrap();
    let blob = crate::storage::snapshot::encode(&dir.0, &ledger).unwrap();
    assert!(blob.starts_with(b"PDS2"));
    for generation in [2, 4] {
        app.apply_story(Some((generation, blob.clone())));
        assert!(!app.locked);
        assert_eq!(serde_json::to_value(&app.wallet).unwrap(), old);
        app.apply_story(Some((generation + 1, vec![])));
        assert!(app.wallet.history.is_empty() && app.wallet.positions.is_empty());
        assert_eq!(app.wallet.sol, 0.);
    }
}
