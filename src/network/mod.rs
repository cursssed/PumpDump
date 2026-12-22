mod charts;
mod images;
mod quotes;
mod schedule;
use crate::{app::App, now, providers::Market};
use charts::charts;
use images::images;
use quotes::quotes;
use std::sync::{Arc, Mutex};
use tokio::{
    sync::watch,
    time::{sleep, Duration},
};
pub type Shared = Arc<Mutex<App>>;
pub fn worker(app: Shared, mut visible: watch::Receiver<u64>) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    rt.block_on(async move {
        let mut client = None;
        while visible.changed().await.is_ok() {
            let generation = *visible.borrow_and_update();
            if generation == 0 {
                continue;
            }
            let market = client.get_or_insert_with(Market::new);
            // Dropping the active futures cancels the HTTP bodies and pending retries.
            tokio::select! {
                biased;
                change = visible.changed() => {
                    if change.is_err() { break; }
                    visible.mark_changed();
                },
                _ = quotes(&app, market, generation) => {},
                _ = images(&app, market, generation) => {},
                _ = charts(&app, market, generation) => {},
            }
        }
    });
}
