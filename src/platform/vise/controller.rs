//! XInput for Wine/Proton setups where GTA's PAD reports no phone controls.
use windows_sys::{
    core::w,
    Win32::{
        Foundation::FreeLibrary,
        System::LibraryLoader::{GetModuleHandleExW, GetProcAddress},
        UI::Input::XboxController::*,
    },
};

type Read = unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32;

fn resolve() -> Option<Read> {
    for name in [
        w!("xinput1_4.dll"),
        w!("xinput9_1_0.dll"),
        w!("xinput1_3.dll"),
    ] {
        let mut module = std::ptr::null_mut();
        unsafe {
            // Only already-loaded libraries. Keep a reference for the lifetime
            // of the cached function (the plugin lives until process exit).
            if GetModuleHandleExW(0, name, &mut module) == 0 {
                continue;
            }
            if let Some(proc) = GetProcAddress(module, c"XInputGetState".as_ptr().cast()) {
                return Some(std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    Read,
                >(proc));
            }
            FreeLibrary(module);
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Controller {
    read: Option<Read>,
    slot: Option<u32>,
    retry: u64,
}

impl Controller {
    // @kgbcupcake, https://github.com/cursssed/PumpDump/issues/1
    // Original adaptation 1816110, VISE integration d103fc4.
    // Proton can expose an XInput pad while the game's PAD reports no phone
    // buttons. Merge before edge detection so mirrored input fires only once.
    // Only A confirms via XInput. Start must not accidentally submit an order.
    pub(super) fn controls(&mut self, pad: [bool; 9], now: u64) -> [bool; 9] {
        merge(pad, self.read(now))
    }

    fn read(&mut self, now: u64) -> u16 {
        if now < self.retry {
            return 0;
        }
        let Some(read) = self.read.or_else(resolve) else {
            self.retry = now + 2000;
            return 0;
        };
        self.read = Some(read);
        let mut state = XINPUT_STATE::default();
        if let Some(slot) = self.slot {
            if unsafe { read(slot, &mut state) } == 0 {
                return state.Gamepad.wButtons;
            }
            self.slot = None;
        }
        for slot in 0..4 {
            if unsafe { read(slot, &mut state) } == 0 {
                self.slot = Some(slot);
                return state.Gamepad.wButtons;
            }
        }
        self.retry = now + 1000;
        0
    }
}

fn merge(pad: [bool; 9], buttons: u16) -> [bool; 9] {
    let masks = [
        XINPUT_GAMEPAD_DPAD_LEFT,
        XINPUT_GAMEPAD_DPAD_RIGHT,
        XINPUT_GAMEPAD_DPAD_UP,
        XINPUT_GAMEPAD_DPAD_DOWN,
        XINPUT_GAMEPAD_A,
        XINPUT_GAMEPAD_B,
        XINPUT_GAMEPAD_RIGHT_SHOULDER,
        XINPUT_GAMEPAD_LEFT_SHOULDER,
        XINPUT_GAMEPAD_Y,
    ];
    std::array::from_fn(|i| pad[i] || buttons & masks[i] != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::vise::{Input, KEYS};

    #[test]
    fn button_mapping_and_mirrored_edges() {
        let empty = [false; 9];
        assert_eq!(merge(empty, XINPUT_GAMEPAD_START), empty);
        for (i, mask) in [4, 8, 1, 2, 4096, 8192, 512, 256, 32768]
            .into_iter()
            .enumerate()
        {
            let mut input = Input::default();
            let mut pad = empty;
            pad[i] = true;
            input.sample(0, true, empty);
            assert_eq!(input.sample(200, true, merge(empty, mask)), Some(KEYS[i]));
            assert_eq!(input.sample(220, true, merge(pad, mask)), None);
            assert_eq!(input.sample(310, true, merge(pad, 0)), None);
            input.sample(320, true, empty);
            assert_eq!(input.sample(400, true, merge(pad, 0)), Some(KEYS[i]));
            input.sample(410, true, empty);
            assert_eq!(input.sample(430, true, merge(empty, mask)), None);
        }
    }

    #[test]
    fn proton_phone_navigation_without_pad_events() {
        unsafe extern "system" fn read(slot: u32, state: *mut XINPUT_STATE) -> u32 {
            if slot != 0 {
                return 1167;
            }
            (*state).Gamepad.wButtons = XINPUT_GAMEPAD_DPAD_DOWN;
            0
        }
        let mut controller = Controller {
            read: Some(read),
            ..Default::default()
        };
        let mut input = Input::default();
        let empty = [false; 9];
        input.sample(0, true, empty);
        let down = controller.controls(empty, 200);
        assert_eq!(input.sample(200, true, down), Some(KEYS[3]));
        assert_eq!(
            input.sample(400, true, controller.controls(down, 400)),
            None
        );
        // During a disconnected device's retry window, native Back still works.
        controller.retry = 1000;
        let mut back = empty;
        back[5] = true;
        assert_eq!(
            input.sample(600, true, controller.controls(back, 600)),
            Some(KEYS[5])
        );
    }

    #[test]
    fn scans_once_then_reuses_connected_slot() {
        unsafe extern "system" fn read(slot: u32, state: *mut XINPUT_STATE) -> u32 {
            if slot != 2 {
                return 1167;
            }
            (*state).Gamepad.wButtons = XINPUT_GAMEPAD_B;
            0
        }
        let mut controller = Controller {
            read: Some(read),
            ..Default::default()
        };
        assert_eq!(controller.read(0), XINPUT_GAMEPAD_B);
        assert_eq!(controller.slot, Some(2));
        assert_eq!(controller.read(1), XINPUT_GAMEPAD_B);
    }
}
