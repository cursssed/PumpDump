use super::*;
#[test]
fn ledger_transactions_and_json() {
    let mut ledger = Ledger::default();
    ledger.sol = 5.0;

    assert!(!ledger.trade(true, "mint", "COIN", 1.0, 2.0, 0.0, 100.0));
    assert!(!ledger.trade(true, "mint", "COIN", 1.0, f64::INFINITY, 10000.0, 100.0));
    assert!(ledger.trade(true, "mint", "COIN", 0.5, 2.0, 10000.0, 100.0));
    assert_eq!(ledger.sol, 2.5);
    let position = ledger.positions["mint"].clone();
    let net_input = 250.0 * 0.997;
    let expected_units = net_input / (1.0 + net_input / 5000.0) / 2.0;
    assert!((position.units - expected_units).abs() < 1e-10);
    assert_eq!(position.cost_sol, 2.5);

    assert!(ledger.trade(false, "mint", "COIN", 0.5, 2.0, 10000.0, 100.0));
    assert_eq!(ledger.positions["mint"].units, position.units / 2.0);
    assert_eq!(ledger.positions["mint"].cost_sol, position.cost_sol / 2.0);
    assert!((2.5..3.75).contains(&ledger.sol));

    let snapshot = serde_json::to_string(&ledger).unwrap();
    let data = serde_json::from_str(&snapshot).unwrap();
    let mut restored = Ledger::from_json(&data).unwrap();
    assert_eq!(serde_json::to_string(&restored).unwrap(), snapshot);
    assert!(serde_json::from_str::<Value>("invalid JSON").is_err());
    for malformed in [
        r#"{"sol":0,"positions":{"bad":{"symbol":"BAD","units":-2,"costSol":0}}}"#,
        r#"{"sol":0,"positions":{"bad":{"symbol":"BAD","units":0,"costSol":0}}}"#,
        r#"{"sol":true,"positions":{}}"#,
        r#"{"sol":0,"positions":[]}"#,
    ] {
        assert!(Ledger::from_json(&serde_json::from_str(malformed).unwrap()).is_none());
    }

    assert!(restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
    assert!(restored.positions.is_empty());
    assert!(!restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
    assert!((2.5..5.0).contains(&restored.sol));
}

#[test]
fn history_rollover_preserves_lifetime_realized_total() {
    let mut ledger = Ledger::default();
    ledger.sol = 10.;
    for n in 0..=HISTORY_LIMIT / 2 {
        let mint = n.to_string();
        assert!(ledger.trade(true, &mint, "COIN", 0.01, 1., 1e6, 100.));
        assert!(ledger.trade(false, &mint, "COIN", 1., 1.5, 1e6, 100.));
    }
    assert_eq!(ledger.history.len(), HISTORY_LIMIT);
    assert_eq!(ledger.history[0].mint, "1");
    assert!((ledger.realized_sol - (ledger.sol - 10.)).abs() < 1e-10);
}
