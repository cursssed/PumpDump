use super::*;
impl Plugin {
    // Register the name before the first load, even if the phone has never opened.
    unsafe fn story(&mut self, ui: &Ui, open: bool) {
        use crate::platform::vise::story;
        let t = now();
        if !open && t < self.next_read {
            return;
        }
        self.next_read = t + 500;
        let mut bytes = [0u8; 4096];
        let (mut gen, mut len, mut present) = (0, 0, -1);
        let valid = ui.save_get.is_some_and(|get| {
            get(
                ui.ctx,
                BLOB.as_ptr(),
                &mut gen,
                bytes.as_mut_ptr(),
                4096,
                &mut len,
                &mut present,
            ) == 0
        }) && len <= 4096
            && ((present == 0 && len == 0) || (present == 1 && len > 0));
        let current = valid.then_some(gen);
        if current != self.generation {
            self.generation = current;
            self.next_bank = 0;
            self.bank_status = None;
            let _ = self.runtime.tx.send(Command::Story(
                current.map(|g| (g, bytes[..len as usize].to_vec())),
            ));
            let mut slot = self.runtime.slot.lock().unwrap();
            if matches!(*slot, Some(Output::Frame(_))) {
                *slot = None;
            }
        }
        let host = StoryHost {
            ui,
            host: self.host as *const c_void,
        };
        self.runtime.bridge.process(|job| {
            if !valid || !open || !self.running {
                return story::Outcome::Rejected;
            }
            story::apply(&host, job, gen, &bytes[..len as usize])
        });
        if open && (t >= self.next_bank || !self.running) {
            self.next_bank = t + 1000;
            let read = host.bank().map_or(Err(Err(0)), |bank| bank.read());
            // Log transitions only, without the player's balance.
            let status = Some(read.map(|total| total > story::MAX_BANK));
            if !self.running || self.bank_status != status {
                self.bank_status = status;
                match read {
                    Ok(total) => diag!("bank.read ok over_limit={}", total > story::MAX_BANK),
                    Err(Err(code)) => diag!("bank.read unavailable code={code}"),
                    Err(Ok(_)) => diag!("bank.read unavailable invalid_total"),
                }
                if let Some(bank) = host.bank() {
                    diag!("bank.probe {}", bank.probe());
                }
            }
            let _ = self.runtime.tx.send(Command::Bank(read.ok()));
        }
    }
    pub(super) unsafe fn close(&mut self, ui: Option<&Ui>) {
        self.report.closing(now());
        self.running = false;
        self.closing = true;
        let _ = self.runtime.tx.send(Command::Close);
        self.release_pending = true;
        if let Some(ui) = ui {
            self.release_overlay(ui);
        }
    }

    unsafe fn release_overlay(&mut self, ui: &Ui) {
        if let Some(claim) = ui.claim {
            let status = claim(ui.ctx, self.tile, 0, c"Pump & Dump".as_ptr());
            diag!("phone.close requested claim={status}");
            self.release_pending = false;
        }
    }
    pub(super) unsafe fn tick(&mut self, ui: &Ui) {
        let host = self.host as *const c_void;
        self.report.tick(host, now(), self.running, self.closing);
        if self.tile == 0 {
            self.story(ui, false);
            if now() < self.retry {
                return;
            }
            self.retry = now() + 2000;
            if self.logo == 0 {
                self.logo = ui.image(c"pumpdump_icon", 64, 64, &icon::rgba());
            }
            if self.logo == 0 {
                diag!("phone.icon unavailable");
                return;
            }
            let mut id = 0;
            let code = ui.add.unwrap()(
                ui.ctx,
                c"pumpdump".as_ptr(),
                c"Pump & Dump".as_ptr(),
                self.logo,
                &mut id,
            );
            diag!("phone.tile status={code} id={id}");
            if code == 0 || code == 7 {
                self.tile = id
            }
            return;
        }
        if self.closing {
            if self.release_pending {
                self.release_overlay(ui);
            }
            self.story(ui, false);
            if self.handset.close(host) {
                diag!("phone.close complete");
                self.report.host_events(host);
                self.closing = false;
                for id in &mut self.frames {
                    if *id != 0 && ui.release.unwrap()(ui.ctx, *id) == 0 {
                        *id = 0;
                    }
                }
            }
            return;
        }
        let mut launch = 0;
        ui.poll.unwrap()(ui.ctx, self.tile, &mut launch);
        if !self.running && launch == 0 {
            self.story(ui, false);
            return;
        }
        let mut open = 0;
        if ui.open.unwrap()(ui.ctx, &mut open) != 0 || open == 0 {
            if self.running {
                diag!("phone.close reason=phone_dismissed");
                self.close(Some(ui))
            }
            return;
        }
        self.story(ui, true);
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let foreground = pid == std::process::id();
        let mut pressed = [false; 9];
        if foreground {
            pressed = self.controller.controls(Handset::controls(host), now());
            for (i, key) in KEYS.iter().take(7).enumerate() {
                pressed[i] |= GetAsyncKeyState(*key as i32) < 0;
            }
            pressed[4] |= GetAsyncKeyState(VK_SHIFT as i32) < 0;
            pressed[8] |= GetAsyncKeyState(VK_SPACE as i32) < 0;
        }
        if !self.running {
            self.input = Input::default();
            self.report.opened(host);
            self.running = true;
            self.opened = now();
            self.current = 0;
            *self.runtime.slot.lock().unwrap() = None;
            if let Some(claim) = ui.claim {
                claim(ui.ctx, self.tile, 1, c"Pump & Dump".as_ptr());
            }
            let _ = self.runtime.tx.send(Command::Open);
        }
        let editing = self
            .runtime
            .editing
            .load(std::sync::atomic::Ordering::Relaxed);
        let numbers = std::array::from_fn::<_, 11, _>(|i| {
            foreground
                && editing
                && if i == 10 {
                    GetAsyncKeyState(VK_BACK as i32) < 0
                } else {
                    GetAsyncKeyState(VK_0 as i32 + i as i32) < 0
                        || GetAsyncKeyState(VK_NUMPAD0 as i32 + i as i32) < 0
                }
        });
        let digit = if self.input.focused && foreground {
            numbers
                .iter()
                .enumerate()
                .find(|(i, on)| **on && !self.number_keys[*i])
                .map(|(i, _)| if i == 10 { VK_BACK } else { VK_0 + i as u16 })
        } else {
            None
        };
        self.number_keys = numbers;
        let time = now();
        let key = self.input.sample(time, foreground, pressed);
        if self.input.force_close(time) {
            diag!("phone.close held_back");
            self.close(Some(ui));
            return;
        }
        if let Some(key) = key.or(digit.filter(|_| !pressed[5])) {
            let _ = self.runtime.tx.send(Command::Key(key));
        }
        let output = self.runtime.slot.lock().unwrap().take();
        match output {
            Some(Output::Exit) => {
                diag!("phone.close reason=app_exit");
                self.close(Some(ui));
                return;
            }
            Some(Output::Frame(bytes)) => {
                let next = (self.current + 1) % 3;
                let started = std::time::Instant::now();
                let key = ui.image(NAMES[next], 360, 720, &bytes);
                diag!(
                    "phone.upload ok={} ms={:.2}",
                    (key != 0) as u8,
                    started.elapsed().as_secs_f64() * 1000.
                );
                if key != 0 {
                    self.frames[next] = key;
                    self.current = next;
                }
            }
            _ => {}
        }
        let key = self.frames[self.current];
        if (key == 0 && now() - self.opened > 4000)
            || !self
                .handset
                .draw(host, key, NAMES[self.current].to_str().unwrap())
        {
            diag!("phone.close reason=draw no_frame={}", key == 0);
            self.close(Some(ui));
        }
    }
}
