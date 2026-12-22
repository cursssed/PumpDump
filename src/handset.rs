//! Handset rendering through the VISE 1.1 native ABI and the GTA VI native map.
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

// Native hashes and signatures are in VISE profiles/natives.1.0.2.1.json and
// scripts/lib/ui_kit_draw.luau. VISE dispatches them on the registered script tick.
const PLAYER_PED: u64 = 0x6471F11FF69D8A77;
const PHONE_MODEL: u64 = 0xC9C4698B309482AE;
const RIGHT_HAND: u64 = 0x562E4C2A72A20A2F;
const LEFT_HAND: u64 = 0xECDA45FE2912BC38;
const ENTITY_MODEL: u64 = 0x6DEF2C9A2589560C;
const ENTITY_EXISTS: u64 = 0xD1F0E9882BD42914;
const GET_TARGET: u64 = 0x05DB53CE80F94EE6;
const SET_TARGET: u64 = 0x8322B5196D98C143;
const ALLOCATE_TARGET: u64 = 0x1C97BB4B57671734;
const DEALLOCATE_TARGET: u64 = 0xB349B42239365CDF;
const DEFAULT_DRAW_TARGET: u64 = 0x92C93F43E72CA7D7;
const SET_DRAW_TARGET: u64 = 0xD72A98A81AAF321E;
const DRAW_SPRITE: u64 = 0x9F47B86CD5A28148;
const FRAME_COUNT: u64 = 0x030EFF3E882056A7;
const DISABLE_CONTROL: u64 = 0xF863094301664992;

const OPEN_GRACE: Duration = Duration::from_millis(1500);
const SETTLE: Duration = Duration::from_millis(500);
const BLOCK_AFTER: Duration = Duration::from_millis(300);
const WARM_DRAWS: u8 = 3;
// VISE scripts/lib/ui_kit_game.luau READ families: game menu, script pad, frontend.
// Keep in sync with phone::KEYS. Sample before disabling the phone controls.
const CONTROL_PRESSED: u64 = 0x6A8DA5B50C5DE432;
const PHONE_CONTROLS: [[u64; 3]; 9] = [
    [0xAD7FCC5B, 0x1AF81D9E, 0xA65EBAB4], // left
    [0x65F9EC5B, 0x82A9B758, 0xDEB34313], // right
    [0x911CB09E, 0x0DC15ADD, 0x6319DB71], // up
    [0x4403F97F, 0xB1DA5574, 0x05CA7C52], // down
    [0x43DBF61F, 0x37933367, 0xC7B5340A], // select
    [0x308588E6, 0x22A3B800, 0x156F7119], // back
    [0x110AD1D2, 0x91E9231C, 0x17BEC168], // next tab (RB)
    [0xCBD5B26E, 0xE624C062, 0xE885EF16], // previous tab (LB)
    [0xD596CFB0, 0x771D6E13, 0x7C0162C0], // Y / Triangle
];
const EXTRA_BLOCKED: &[u64] = &[0x4CF871D0];

#[repr(C)]
struct NativeCall {
    size: u32,
    arg_count: u32,
    return_count: u32,
    flags: u32,
    args: [u64; 32],
    returns: [u64; 4],
}

type InvokeNative = unsafe extern "C" fn(*mut c_void, u64, *mut NativeCall) -> u32;

#[repr(C)]
struct HostNativePrefix {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    ctx: *mut c_void,
    core_entries: [*const c_void; 6],
    invoke_native: Option<InvokeNative>,
}

#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(std::mem::offset_of!(HostNativePrefix, ctx) == 8);
    assert!(std::mem::offset_of!(HostNativePrefix, invoke_native) == 64);
    assert!(size_of::<NativeCall>() == 304);
    assert!(std::mem::offset_of!(NativeCall, args) == 16);
    assert!(std::mem::offset_of!(NativeCall, returns) == 272);
};

pub(crate) struct Natives<'a>(&'a HostNativePrefix);

impl<'a> Natives<'a> {
    pub(crate) unsafe fn from_host(host: *const c_void) -> Option<Self> {
        let host = host.cast::<HostNativePrefix>();
        if host.is_null()
            || unsafe { host.cast::<u32>().read() } < size_of::<HostNativePrefix>() as u32
        {
            return None;
        }
        let host = unsafe { &*host };
        if host.abi_major != 1 || host.abi_minor < 1 || host.invoke_native.is_none() {
            return None;
        }
        Some(Self(host))
    }

    fn call(&self, native: u64, args: &[u64]) -> Option<NativeCall> {
        self.invoke(native, args).ok()
    }

    fn invoke(&self, native: u64, args: &[u64]) -> Result<NativeCall, u32> {
        let mut call = NativeCall {
            size: size_of::<NativeCall>() as u32,
            arg_count: args.len() as u32,
            return_count: 0,
            flags: 0,
            args: [0; 32],
            returns: [0; 4],
        };
        call.args
            .get_mut(..args.len())
            .ok_or(1u32)?
            .copy_from_slice(args);
        let status = unsafe { (self.0.invoke_native.ok_or(7u32)?)(self.0.ctx, native, &mut call) };
        if status == 0 {
            Ok(call)
        } else {
            Err(status)
        }
    }

    pub(crate) fn bank_value(&self, native: u64, args: &[u64]) -> Result<i64, u32> {
        let call = self.invoke(native, args)?;
        (call.return_count >= 1)
            .then_some(call.returns[0] as i64)
            .ok_or(8)
    }

    pub(crate) fn value(&self, native: u64, args: &[u64]) -> Option<u64> {
        let call = self.call(native, args)?;
        (call.return_count >= 1).then_some(call.returns[0])
    }

    fn entity(&self, native: u64, args: &[u64]) -> Option<[u64; 2]> {
        let call = self.call(native, args)?;
        let entity = [call.returns[0], call.returns[1]];
        (call.return_count >= 2 && entity != [0, 0]).then_some(entity)
    }

    fn exists(&self, entity: [u64; 2]) -> Option<bool> {
        self.value(ENTITY_EXISTS, &entity)
            .map(|value| value as u32 != 0)
    }

    fn handset(&self) -> Option<[u64; 2]> {
        let ped = self.entity(PLAYER_PED, &[])?;
        let phone_model = self.value(PHONE_MODEL, &ped)? as u32;
        if phone_model == 0 {
            return None;
        }
        [RIGHT_HAND, LEFT_HAND]
            .into_iter()
            .filter_map(|hand| self.entity(hand, &ped))
            .find(|&entity| {
                self.exists(entity) == Some(true)
                    && self.value(ENTITY_MODEL, &entity).map(|model| model as u32)
                        == Some(phone_model)
            })
    }

    fn screen(&self, [lo, hi]: [u64; 2]) -> Option<i32> {
        self.value(GET_TARGET, &[lo, hi, 0]).map(|id| id as i32)
    }

    fn attach(&self, [lo, hi]: [u64; 2], id: i32) -> bool {
        self.call(SET_TARGET, &[lo, hi, 0, id as u32 as u64])
            .is_some()
    }

    fn block_controls(&self) {
        for &control in PHONE_CONTROLS.iter().flatten().chain(EXTRA_BLOCKED) {
            self.call(DISABLE_CONTROL, &[0, control, 0]);
        }
    }
}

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
        let Some(natives) = (unsafe { Natives::from_host(host) }) else {
            return false;
        };
        self.close_at(&natives, Instant::now())
    }

    fn close_at(&mut self, natives: &Natives<'_>, now: Instant) -> bool {
        let closed_at = *self.closed_at.get_or_insert(now);
        natives.block_controls();
        if !self.restore_draw_target(natives) {
            return false;
        }
        if let Some(target) = self.target.as_mut() {
            if !target.give_back(natives, now) {
                return false;
            }
            self.target = None;
        }
        if now.duration_since(closed_at) < BLOCK_AFTER {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, ptr};

    #[derive(Default)]
    struct Game {
        frame: u64,
        screen: u64,
        draw_target: u64,
        pending_screen: Option<u64>,
        calls: Vec<(u64, Vec<u64>)>,
        fail_draw: bool,
    }

    unsafe extern "C" fn invoke(ctx: *mut c_void, hash: u64, call: *mut NativeCall) -> u32 {
        let game = unsafe { &*ctx.cast::<RefCell<Game>>() };
        let mut game = game.borrow_mut();
        let call = unsafe { &mut *call };
        let args = &call.args[..call.arg_count as usize];
        game.calls.push((hash, args.to_vec()));
        let result = match hash {
            CONTROL_PRESSED
                if matches!(
                    args[1],
                    0x82A9B758 | 0x43DBF61F | 0x156F7119 | 0x91E9231C | 0xE885EF16
                ) =>
            {
                &[1][..]
            }
            PLAYER_PED => &[1, 2][..],
            RIGHT_HAND => &[3, 4],
            PHONE_MODEL | ENTITY_MODEL => &[8],
            ENTITY_EXISTS => &[1],
            ALLOCATE_TARGET => &[6],
            GET_TARGET => &[game.screen],
            DEFAULT_DRAW_TARGET => &[0],
            FRAME_COUNT => &[game.frame],
            SET_DRAW_TARGET => {
                game.draw_target = args[0];
                &[]
            }
            SET_TARGET => {
                game.pending_screen = Some(args[3]);
                &[1]
            }
            DRAW_SPRITE if game.fail_draw || game.draw_target != 6 => return 8,
            _ => &[],
        };
        call.return_count = result.len() as u32;
        call.returns[..result.len()].copy_from_slice(result);
        0
    }

    fn host(game: &RefCell<Game>) -> HostNativePrefix {
        HostNativePrefix {
            size: size_of::<HostNativePrefix>() as u32,
            abi_major: 1,
            abi_minor: 1,
            ctx: ptr::from_ref(game).cast_mut().cast(),
            core_entries: [ptr::null(); 6],
            invoke_native: Some(invoke),
        }
    }

    #[test]
    fn control_families_merge_by_action() {
        let game = RefCell::new(Game::default());
        let host = host(&game);
        let held = unsafe { Handset::controls(ptr::from_ref(&host).cast()) };
        assert_eq!(
            held,
            [false, true, false, false, true, true, true, true, false]
        );
    }

    #[test]
    fn handset_warms_frames_then_restores_original_before_release() {
        let game = RefCell::new(Game {
            screen: 5,
            ..Game::default()
        });
        let host = host(&game);
        let natives = unsafe { Natives::from_host(ptr::from_ref(&host).cast()) }.unwrap();
        let mut handset = Handset::default();
        let now = Instant::now();
        for frame in 0..3 {
            game.borrow_mut().frame = frame;
            assert!(handset.draw_at(&natives, 7, "screen", now));
            assert!(handset.draw_at(&natives, 7, "screen", now));
            assert_eq!(game.borrow().pending_screen, None);
            assert_eq!(game.borrow().draw_target, 0);
        }
        let count = |hash| {
            game.borrow()
                .calls
                .iter()
                .filter(|(native, _)| *native == hash)
                .count()
        };
        assert_eq!(count(DRAW_SPRITE), 3);
        game.borrow_mut().frame += 1;
        assert!(handset.draw_at(&natives, 7, "screen", now));
        assert_eq!(game.borrow().pending_screen, Some(6));
        game.borrow_mut().screen = 6;
        game.borrow_mut().frame += 1;
        assert!(handset.draw_at(&natives, 7, "screen", now));

        assert!(!handset.close_at(&natives, now));
        assert_eq!(game.borrow().pending_screen, Some(5));
        assert!(!handset.close_at(&natives, now));
        game.borrow_mut().screen = 5;
        assert!(!handset.close_at(&natives, now));
        assert_eq!(count(DEALLOCATE_TARGET), 0);
        assert!(handset.close_at(&natives, now + SETTLE));
        assert_eq!(count(DEALLOCATE_TARGET), 1);
        assert!(count(DISABLE_CONTROL) >= PHONE_CONTROLS.len() * 3 + EXTRA_BLOCKED.len());
        assert!(unsafe { handset.close(ptr::from_ref(&host).cast()) });
    }

    #[test]
    fn stale_screen_readback_survives_timeout_then_detects_takeover() {
        let game = RefCell::new(Game {
            screen: 5,
            ..Game::default()
        });
        let host = host(&game);
        let natives = unsafe { Natives::from_host(ptr::from_ref(&host).cast()) }.unwrap();
        let mut handset = Handset::default();
        let now = Instant::now();
        for frame in 0..8 {
            game.borrow_mut().frame = frame;
            assert!(handset.draw_at(&natives, 7, "screen", now + Duration::from_secs(frame)));
        }
        assert_eq!(
            game.borrow()
                .calls
                .iter()
                .filter(|(h, _)| *h == SET_TARGET)
                .count(),
            1
        );
        let later = now + Duration::from_secs(8);
        game.borrow_mut().frame = 8;
        game.borrow_mut().screen = 6;
        assert!(handset.draw_at(&natives, 7, "screen", later));
        game.borrow_mut().frame = 9;
        game.borrow_mut().screen = 9;
        assert!(!handset.draw_at(&natives, 7, "screen", later));
        assert!(!handset.close_at(&natives, later));
        assert!(handset.close_at(&natives, later + SETTLE));
        assert_eq!(game.borrow().pending_screen, Some(6));
    }

    #[test]
    fn failed_sprite_still_restores_script_render_target() {
        let game = RefCell::new(Game {
            screen: 5,
            fail_draw: true,
            ..Game::default()
        });
        let host = host(&game);
        let mut handset = Handset::default();
        assert!(!unsafe { handset.draw(ptr::from_ref(&host).cast(), 7, "screen") });
        assert_eq!(game.borrow().draw_target, 0);
        assert_eq!(game.borrow().pending_screen, None);
    }
}
