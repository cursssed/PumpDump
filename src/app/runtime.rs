use crate::{app::App, network, ui};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{
    mpsc::{self, Sender},
    Arc, Mutex,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows_sys::Win32::Graphics::GdiPlus::{GdiplusShutdown, GdiplusStartup, GdiplusStartupInput};
pub enum Command {
    Story(Option<(u64, Vec<u8>)>),
    Bank(Option<i64>),
    Open,
    Close,
    Key(u16),
    Stop,
}
pub enum Output {
    Frame(Vec<u8>),
    Exit,
}
pub type Slot = Arc<Mutex<Option<Output>>>;
pub struct Runtime {
    pub editing: Arc<AtomicBool>,
    pub bridge: crate::platform::vise::story::Bridge,
    pub tx: Sender<Command>,
    pub slot: Slot,
    thread: Option<JoinHandle<()>>,
}
impl Runtime {
    pub fn start() -> Option<Self> {
        let (tx, rx) = mpsc::channel();
        let slot: Slot = Arc::default();
        let out = slot.clone();
        let bridge = crate::platform::vise::story::Bridge::default();
        let worker_bridge = bridge.clone();
        let editing = Arc::new(AtomicBool::new(false));
        let edit_flag = editing.clone();
        let thread = thread::Builder::new()
            .name("PumpDump".into())
            .spawn(move || {
                let mut token = 0;
                let input = GdiplusStartupInput {
                    GdiplusVersion: 1,
                    ..Default::default()
                };
                if unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) } != 0 {
                    return;
                }
                let mut a = App::default();
                if let Some(dir) = crate::data_dir().filter(|d| std::fs::create_dir_all(d).is_ok())
                {
                    a.bind(dir, worker_bridge)
                } else {
                    a.locked = true
                }
                diag!("storage.init locked={}", a.locked as u8);
                let app = Arc::new(Mutex::new(a));
                let net = app.clone();
                let (signal, visibility) = tokio::sync::watch::channel(0);
                let worker = thread::spawn(move || network::worker(net, visibility));
                let mut active = false;
                let mut previous = Vec::new();
                let mut last_paint = 0;
                let mut frames = crate::diagnostics::Frames::default();
                loop {
                    let cmd = if active {
                        match rx.recv_timeout(Duration::from_millis(100)) {
                            Ok(c) => Some(c),
                            Err(mpsc::RecvTimeoutError::Timeout) => None,
                            Err(_) => break,
                        }
                    } else {
                        match rx.recv() {
                            Ok(c) => Some(c),
                            Err(_) => break,
                        }
                    };
                    let start = std::time::Instant::now();
                    let mut a = app.lock().unwrap();
                    let wait = start.elapsed().as_secs_f64() * 1000.;
                    let input = cmd.is_some();
                    match cmd {
                        Some(Command::Stop) => break,
                        Some(Command::Story(data)) => {
                            signal.send_replace(0);
                            a.apply_story(data);
                            previous.clear();
                            if active {
                                signal.send_replace(a.feed.session);
                            }
                        }
                        Some(Command::Bank(balance)) => {
                            a.bank = balance;
                        }
                        Some(Command::Open) => {
                            a.visible(true);
                            signal.send_replace(a.feed.session);
                            active = true;
                        }
                        Some(Command::Close) => {
                            a.visible(false);
                        }
                        Some(Command::Key(k)) if active => {
                            let numeric = k == 8 || (48..=57).contains(&k);
                            if numeric && a.editor.is_none() {
                                continue;
                            }
                            let t = crate::now();
                            a.key(k);
                            let k = if numeric { 0 } else { k };
                            diag!(
                                "control vk={k} tab={} market={} detail={} row={} ms={}",
                                a.tab,
                                a.feed.section,
                                a.detail as u8,
                                if a.tab >= 2 { a.profile_row } else { a.index },
                                crate::now() - t
                            );
                        }
                        _ => {}
                    }
                    edit_flag.store(a.editor.is_some(), Ordering::Relaxed);
                    if !a.feed.active {
                        if active {
                            signal.send_replace(0);
                            previous.clear();
                            frames.flush();
                            *out.lock().unwrap() = Some(Output::Exit);
                        }
                        active = false;
                        continue;
                    }
                    // VISE draws the last uploaded texture every tick. Repaint only
                    // changed content, loading animation and the one-second age labels.
                    let time = crate::now();
                    let loading = a.tab == 0
                        && !a.detail
                        && a.feed.listing().rows.is_empty()
                        && !a.feed.listing().list_failed;
                    if !input
                        && !a.feed.dirty
                        && a.feed.result.is_none()
                        && !loading
                        && time.saturating_sub(last_paint) < 1000
                        && !(last_paint < a.until && time >= a.until)
                    {
                        continue;
                    }
                    last_paint = time;
                    a.feed.dirty = false;
                    a.finish();
                    let mut frame = ui::draw(&mut a);
                    drop(a);
                    for px in frame.chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                    if previous != frame {
                        previous.clone_from(&frame);
                        *out.lock().unwrap() = Some(Output::Frame(frame));
                    }
                    frames.add(start, wait);
                }
                drop(signal);
                let _ = worker.join();
                unsafe { GdiplusShutdown(token) };
            })
            .ok()?;
        Some(Self {
            tx,
            bridge,
            editing,
            slot,
            thread: Some(thread),
        })
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Stop);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
