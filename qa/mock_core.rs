// Test-only public VISE table relay, built into an isolated fixture directory.
use std::sync::Mutex;
static TABLE: Mutex<[usize; 81]> = Mutex::new([0; 81]);
#[no_mangle]
pub unsafe extern "C" fn install_fixture(src: *const usize) {
    std::ptr::copy_nonoverlapping(src, TABLE.lock().unwrap().as_mut_ptr(), 81);
}
#[no_mangle]
pub unsafe extern "C" fn vise_core_get_gameui_api(dst: *mut usize, size: u32) -> i32 {
    if size != 648 {
        return 0;
    }
    std::ptr::copy_nonoverlapping(TABLE.lock().unwrap().as_ptr(), dst, 81);
    1
}
