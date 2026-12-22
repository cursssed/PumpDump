use super::*;
#[test]
fn input_edges_ignore_activation_and_delayed_duplicates() {
    let mut input = Input::default();
    let mut keys = [false; 9];
    keys[4] = true;
    assert_eq!(input.sample(0, true, keys), None);
    assert_eq!(input.sample(500, true, keys), None);
    input.sample(520, true, [false; 9]);
    assert_eq!(input.sample(550, true, keys), Some(VK_RETURN));
    input.sample(570, true, [false; 9]);
    assert_eq!(input.sample(590, true, keys), None);
    keys[5] = true;
    assert_eq!(input.sample(690, true, keys), Some(VK_R));
    input.sample(700, false, [false; 9]);
    assert_eq!(input.sample(850, true, keys), None);
}
#[test]
fn shoulder_buttons_and_mirrored_tab() {
    let mut input = Input::default();
    let mut keys = [false; 9];
    input.sample(0, true, keys);
    keys[6] = true;
    keys[7] = true;
    assert_eq!(input.sample(200, true, keys), Some(VK_TAB));
    keys[6] = false;
    keys[7] = false;
    input.sample(220, true, keys);
    keys[7] = true;
    assert_eq!(input.sample(240, true, keys), None);
    keys[7] = false;
    input.sample(260, true, keys);
    keys[7] = true;
    assert_eq!(input.sample(400, true, keys), Some(VK_PRIOR));
    keys[7] = false;
    keys[6] = true;
    assert_eq!(input.sample(600, true, keys), Some(VK_TAB));
    assert_eq!(input.sample(750, true, keys), None);
}
#[test]
fn layout() {
    assert_eq!(std::mem::offset_of!(Ui, add), 144);
    assert_eq!(std::mem::offset_of!(Ui, poll), 384);
    assert_eq!(std::mem::offset_of!(Ui, save_get), 416);
    assert_eq!(std::mem::offset_of!(Ui, save_set), 424);
    assert_eq!(std::mem::offset_of!(Ui, upload), 592);
    assert_eq!(std::mem::offset_of!(Ui, claim), 640);
    assert_eq!(size_of::<Info>(), 56);
    assert_eq!(size_of::<Host>(), 40);
    assert_eq!(icon::rgba().len(), 64 * 64 * 4);
}
