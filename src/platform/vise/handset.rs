//! Handset rendering through the VISE 1.1 native ABI and the GTA VI native map.
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

mod hashes;
use hashes::*;
const OPEN_GRACE: Duration = Duration::from_millis(1500);
const SETTLE: Duration = Duration::from_millis(500);
const BLOCK_AFTER: Duration = Duration::from_millis(300);
const WARM_DRAWS: u8 = 3;
mod native;
pub(super) use native::Natives;
#[cfg(test)]
mod tests;
struct Target {
    id: i32,
    entity: [u64; 2],
    original: Option<i32>,
    attached: bool,
    reported_pending: bool,
    confirmed: bool,
    draws: u8,
    last_frame: Option<u64>,
    restore_requested: bool,
    settled_at: Option<Instant>,
}

#[derive(Default)]
pub struct Handset {
    target: Option<Target>,
    opened_at: Option<Instant>,
    closed_at: Option<Instant>,
    pending_draw_restore: Option<u64>,
    retry_at: Option<Instant>,
}

fn joaat(name: &str) -> u32 {
    let mut hash = 0u32;
    for byte in name.bytes().map(|byte| byte.to_ascii_lowercase()) {
        hash = hash.wrapping_add(u32::from(byte));
        hash = hash.wrapping_add(hash << 10);
        hash ^= hash >> 6;
    }
    hash = hash.wrapping_add(hash << 3);
    hash ^= hash >> 11;
    hash.wrapping_add(hash << 15)
}

impl Handset {
    pub unsafe fn controls(host: *const c_void) -> [bool; 9] {
        let Some(natives) = (unsafe { Natives::from_host(host) }) else {
            return [false; 9];
        };
        PHONE_CONTROLS.map(|family| {
            family.into_iter().any(|id| {
                natives
                    .value(CONTROL_PRESSED, &[0, id])
                    .is_some_and(|v| v as u8 != 0)
            })
        })
    }

    /// Called only on VISE's script tick. False asks the caller to close the app.
    /// A zero picture key lets controls and the handset grace period start before the first upload.
    pub unsafe fn draw(&mut self, host: *const c_void, key: u64, name: &str) -> bool {
        let Some(natives) = (unsafe { Natives::from_host(host) }) else {
            return false;
        };
        let now = Instant::now();
        let healthy = self.draw_at(&natives, key, name, now);
        if !healthy {
            diag!("phone.handset draw_failed");
        }
        healthy
    }

    fn draw_at(&mut self, natives: &Natives<'_>, key: u64, name: &str, now: Instant) -> bool {
        if self.closed_at.is_some() {
            return false;
        }
        natives.block_controls();
        if !self.restore_draw_target(natives) {
            return false;
        }

        let opened_at = *self.opened_at.get_or_insert(now);
        let Some(entity) = natives.handset() else {
            return self.target.is_none() && now.duration_since(opened_at) < OPEN_GRACE;
        };
        if key == 0 && self.target.is_none() {
            return true;
        }

        if self.target.is_none() {
            // Dimensions and DXGI_FORMAT_R8G8B8A8_UNORM match the phone-kit target.
            let Some(id) = natives.value(ALLOCATE_TARGET, &[690, 1206, 28, 0]) else {
                return false;
            };
            let id = id as i32;
            if id <= 0 {
                return false;
            }
            self.target = Some(Target {
                id,
                entity,
                original: None,
                attached: false,
                reported_pending: false,
                confirmed: false,
                draws: 0,
                last_frame: None,
                restore_requested: false,
                settled_at: None,
            });
        }
        let target = self.target.as_mut().unwrap();
        if target.entity != entity {
            return false;
        }

        let frame = natives.value(FRAME_COUNT, &[]);
        if frame.is_some() && target.last_frame == frame {
            return true;
        }
        if target.draws == WARM_DRAWS {
            if target.attached {
                // HUD can keep returning the stock ID while the custom screen is visible.
                // Only a transition away from a confirmed target proves ownership was lost.
                let current = natives.screen(entity);
                if current == Some(target.id) {
                    if !target.confirmed {
                        diag!("phone.screen confirmed id={}", target.id);
                        target.confirmed = true;
                    }
                } else if target.confirmed {
                    diag!(
                        "phone.screen lost expected={} current={current:?}",
                        target.id
                    );
                    return false;
                } else {
                    if !target.reported_pending {
                        diag!(
                            "phone.screen pending expected={} current={current:?}",
                            target.id
                        );
                        target.reported_pending = true;
                    }
                }
            } else {
                let Some(original) = natives
                    .screen(entity)
                    .filter(|&id| id > 0 && id != target.id)
                else {
                    return false;
                };
                target.original = Some(original);
                diag!(
                    "phone.screen attach original={original} requested={}",
                    target.id
                );
                target.attached = natives.attach(entity, target.id);
                if !target.attached {
                    return false;
                }
            }
        }

        let Some(default) = natives.value(DEFAULT_DRAW_TARGET, &[]) else {
            return false;
        };
        self.pending_draw_restore = Some(default as u32 as u64);
        let selected = natives.call(SET_DRAW_TARGET, &[target.id as u64]).is_some();
        let f = |value: f32| u64::from(value.to_bits());
        let drew = selected
            && key != 0
            && natives
                .call(
                    DRAW_SPRITE,
                    &[
                        key,
                        joaat(name) as u64,
                        f(0.5),
                        f(0.5),
                        f(1.0),
                        f(1.0),
                        f(0.0),
                        255,
                        255,
                        255,
                        255,
                        f(0.0),
                        f(0.0),
                        f(1.0),
                        f(1.0),
                    ],
                )
                .is_some();
        if drew {
            target.draws = target.draws.saturating_add(1).min(WARM_DRAWS);
            target.last_frame = frame;
        }
        let restored = self.restore_draw_target(natives);
        drew && restored
    }

    fn restore_draw_target(&mut self, natives: &Natives<'_>) -> bool {
        if let Some(default) = self.pending_draw_restore {
            if natives.call(SET_DRAW_TARGET, &[default]).is_none() {
                return false;
            }
            self.pending_draw_restore = None;
        }
        true
    }

    /// Keep calling on the script tick until true. Only then release frame pictures.
    pub unsafe fn close(&mut self, host: *const c_void) -> bool {
        if self.opened_at.is_none() {
            return true;
        }
        let now = Instant::now();
        self.closed_at.get_or_insert(now);
        let Some(natives) = (unsafe { Natives::from_host(host) }) else {
            return false;
        };
        self.close_at(&natives, now)
    }

    fn close_at(&mut self, natives: &Natives<'_>, now: Instant) -> bool {
        let elapsed = now.duration_since(*self.closed_at.get_or_insert(now));
        // A missing screen acknowledgement must never lock the stock phone.
        // Keep textures alive until the game has actually detached the target.
        if elapsed < BLOCK_AFTER {
            natives.block_controls();
        } else if elapsed >= Duration::from_secs(2) {
            if self.retry_at.is_some_and(|retry| now < retry) {
                return false;
            }
            if self.retry_at.is_none() {
                diag!(
                    "phone.close deferred target={:?}",
                    self.target.as_ref().map(|t| t.id)
                );
            }
            self.retry_at = Some(now + SETTLE);
        }
        if !self.restore_draw_target(natives) {
            return false;
        }
        if let Some(target) = self.target.as_mut() {
            if !target.give_back(natives, now) {
                return false;
            }
            self.target = None;
        }
        if elapsed < BLOCK_AFTER {
            return false;
        }
        *self = Self::default();
        true
    }
}

impl Target {
    fn give_back(&mut self, natives: &Natives<'_>, now: Instant) -> bool {
        if let Some(original) = self.original {
            match natives.exists(self.entity) {
                None => return false,
                Some(true) => {
                    let Some(current) = natives.screen(self.entity) else {
                        return false;
                    };
                    let needs_restore = current == self.id
                        || current <= 0
                        || (current == original && !self.restore_requested);
                    if needs_restore {
                        self.settled_at = None;
                        self.restore_requested = natives.attach(self.entity, original);
                        return false;
                    }
                    // If the game assigned a different valid screen, preserve it.
                }
                Some(false) => {}
            }
        }

        let settled_at = *self.settled_at.get_or_insert(now);
        now.duration_since(settled_at) >= SETTLE
            && natives.call(DEALLOCATE_TARGET, &[self.id as u64]).is_some()
    }
}
