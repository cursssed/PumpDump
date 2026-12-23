use super::native::{HostNativePrefix, NativeCall};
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

#[test]
fn stalled_restore_unlocks_controls_without_freeing_live_textures() {
    let game = RefCell::new(Game {
        screen: 5,
        ..Game::default()
    });
    let host = host(&game);
    let natives = unsafe { Natives::from_host(ptr::from_ref(&host).cast()) }.unwrap();
    let mut handset = Handset::default();
    let now = Instant::now();
    for frame in 0..4 {
        game.borrow_mut().frame = frame;
        assert!(handset.draw_at(&natives, 7, "screen", now));
    }
    game.borrow_mut().screen = 6;
    assert!(!handset.close_at(&natives, now));
    game.borrow_mut().calls.clear();
    for ms in [300, 2000, 2100, 3000] {
        assert!(!handset.close_at(&natives, now + Duration::from_millis(ms)));
    }
    assert!(game
        .borrow()
        .calls
        .iter()
        .all(|(hash, _)| !matches!(*hash, DISABLE_CONTROL | DEALLOCATE_TARGET)));
    game.borrow_mut().screen = 5;
    let recovery = now + Duration::from_secs(4);
    assert!(!handset.close_at(&natives, recovery));
    assert!(handset.close_at(&natives, recovery + SETTLE));
    assert!(handset.draw_at(&natives, 7, "screen", recovery + SETTLE));
}
