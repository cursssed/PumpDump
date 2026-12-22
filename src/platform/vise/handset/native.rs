use super::*;
#[repr(C)]
pub(super) struct NativeCall {
    pub(super) size: u32,
    pub(super) arg_count: u32,
    pub(super) return_count: u32,
    pub(super) flags: u32,
    pub(super) args: [u64; 32],
    pub(super) returns: [u64; 4],
}

type InvokeNative = unsafe extern "C" fn(*mut c_void, u64, *mut NativeCall) -> u32;

#[repr(C)]
pub(super) struct HostNativePrefix {
    pub(super) size: u32,
    pub(super) abi_major: u16,
    pub(super) abi_minor: u16,
    pub(super) ctx: *mut c_void,
    pub(super) core_entries: [*const c_void; 6],
    pub(super) invoke_native: Option<InvokeNative>,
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

    pub(super) fn call(&self, native: u64, args: &[u64]) -> Option<NativeCall> {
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

    pub(super) fn entity(&self, native: u64, args: &[u64]) -> Option<[u64; 2]> {
        let call = self.call(native, args)?;
        let entity = [call.returns[0], call.returns[1]];
        (call.return_count >= 2 && entity != [0, 0]).then_some(entity)
    }

    pub(super) fn exists(&self, entity: [u64; 2]) -> Option<bool> {
        self.value(ENTITY_EXISTS, &entity)
            .map(|value| value as u32 != 0)
    }

    pub(super) fn handset(&self) -> Option<[u64; 2]> {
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

    pub(super) fn screen(&self, [lo, hi]: [u64; 2]) -> Option<i32> {
        self.value(GET_TARGET, &[lo, hi, 0]).map(|id| id as i32)
    }

    pub(super) fn attach(&self, [lo, hi]: [u64; 2], id: i32) -> bool {
        self.call(SET_TARGET, &[lo, hi, 0, id as u32 as u64])
            .is_some()
    }

    pub(super) fn block_controls(&self) {
        for &control in PHONE_CONTROLS.iter().flatten().chain(EXTRA_BLOCKED) {
            self.call(DISABLE_CONTROL, &[0, control, 0]);
        }
    }
}
