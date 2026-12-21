use std::{
    io::Write,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{sync_channel, SyncSender},
        Mutex,
    },
    time::Instant,
};
static OUT: Mutex<Option<(SyncSender<String>, std::thread::JoinHandle<()>)>> = Mutex::new(None);
pub fn stop() {
    let item = OUT.lock().unwrap().take();
    if let Some((tx, worker)) = item {
        drop(tx);
        let _ = worker.join();
    }
}
static LOST: AtomicUsize = AtomicUsize::new(0);
pub fn event(text: String) {
    let Ok(guard) = OUT.try_lock() else { return };
    if let Some((q, _)) = guard.as_ref() {
        let mut t = unsafe { std::mem::zeroed() };
        unsafe { windows_sys::Win32::System::SystemInformation::GetSystemTime(&mut t) };
        let s = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z pid={} {}",
            t.wYear,
            t.wMonth,
            t.wDay,
            t.wHour,
            t.wMinute,
            t.wSecond,
            t.wMilliseconds,
            std::process::id(),
            text
        );
        if q.try_send(s).is_err() {
            LOST.fetch_add(1, Ordering::Relaxed);
        }
    }
}
pub fn start() {
    let Some(dir) = crate::data_dir() else { return };
    let (tx, rx) = sync_channel::<String>(128);

    let worker = std::thread::spawn(move || {
        let file = dir.join("PumpDump.dev.log");
        let old = dir.join("PumpDump.dev.previous.log");
        while let Ok(first) = rx.recv() {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::metadata(&file).is_ok_and(|m| m.len() >= 2097152)
                && std::fs::rename(&file, &old).is_err()
            {
                continue;
            }
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&file)
            {
                let lost = LOST.swap(0, Ordering::Relaxed);
                if lost != 0 {
                    let _ = writeln!(f, "dropped={lost}");
                }
                for msg in std::iter::once(first).chain(rx.try_iter().take(127)) {
                    let _ = writeln!(f, "{msg}");
                }
            }
        }
    });
    *OUT.lock().unwrap() = Some((tx, worker));
    diag!("dev.start rust version={}", env!("CARGO_PKG_VERSION"));
}
#[derive(Default)]
pub struct Frames {
    samples: Vec<f64>,
    previous: Option<Instant>,
    start: Option<Instant>,
    wait: f64,
    gap: f64,
}
impl Frames {
    pub fn add(&mut self, begin: Instant, wait: f64) {
        let elapsed = begin.elapsed().as_secs_f64() * 1000.;
        if let Some(t) = self.previous.replace(begin) {
            self.gap = self.gap.max(begin.duration_since(t).as_secs_f64() * 1000.);
        }
        self.wait = self.wait.max(wait);
        self.samples.push(elapsed);
        if elapsed > 33. {
            diag!("paint.slow ms={elapsed:.2} lock_ms={wait:.2}");
        }
        if self.start.get_or_insert(begin).elapsed().as_secs() >= 5 || self.samples.len() >= 128 {
            self.flush()
        }
    }
    pub fn flush(&mut self) {
        let n = self.samples.len();
        if n == 0 {
            return;
        }
        self.samples.sort_by(f64::total_cmp);
        use windows_sys::Win32::System::Threading::*;
        let gdi = unsafe { GetGuiResources(GetCurrentProcess(), 0) };
        diag!("paint.summary frames={n} avg_ms={:.2} p95_ms={:.2} max_ms={:.2} lock_max_ms={:.2} gap_max_ms={:.2} gdi={gdi}",self.samples.iter().sum::<f64>()/n as f64,self.samples[(95*n-1)/100],self.samples[n-1],self.wait,self.gap);
        *self = Self::default();
    }
}
