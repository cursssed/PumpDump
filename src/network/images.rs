use super::{now, sleep, Duration, Market, Shared};

pub(super) async fn images(app: &Shared, m: &Market, generation: u64) {
    loop {
        sleep(Duration::from_millis(230)).await;
        let id = {
            let a = app.lock().unwrap();
            let f = &a.feed;
            if f.session != generation || !f.active {
                return;
            }
            f.wanted
                .iter()
                .find(|id| !f.icons.contains_key(*id))
                .cloned()
        };
        let Some(id) = id else { continue };
        let t = now();
        let pixels = m.icon(&id).await;
        let mut a = app.lock().unwrap();
        let f = &mut a.feed;
        if f.session != generation || !f.active {
            return;
        }
        diag!(
            "icon ok={} ms={} cached={} wanted={}",
            (!pixels.is_empty()) as u8,
            now() - t,
            f.icons.len(),
            f.wanted.len()
        );
        if f.wanted.contains(&id) {
            f.icons.insert(id, pixels);
            f.dirty = true;
        }
    }
}
