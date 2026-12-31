//! The single capability host import (SG-G0-3), declared exactly as the Python guest
//! declares it. Native builds (unit tests only) get a stub that refuses every call.

/// Response buffer for one brokered call (as the Python guest: 1 MiB).
pub const OUT_CAP: usize = 1 << 20;

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn broker_call(
        kind: i32,
        api_ptr: i32,
        api_len: i32,
        a_ptr: i32,
        a_len: i32,
        b_ptr: i32,
        b_len: i32,
        out_ptr: i32,
        out_cap: i32,
    ) -> i32;
}

/// Calls the broker with tag `kind`; `None` when the host refused the call (`-1`).
pub fn call(kind: i32, api: &str, a: &str, b: &str) -> Option<Vec<u8>> {
    call_with_cap(kind, api, a, b, OUT_CAP)
}

/// As `call`, with a response buffer of `cap` bytes.
#[cfg(target_arch = "wasm32")]
pub fn call_with_cap(kind: i32, api: &str, a: &str, b: &str, cap: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; cap];
    // SAFETY: every pointer is an offset into this guest's own linear memory and each length
    // is that buffer's length; the host only reads the request strings and writes at most
    // `out.len()` bytes into `out`.
    let n = unsafe {
        broker_call(
            kind,
            api.as_ptr() as i32,
            api.len() as i32,
            a.as_ptr() as i32,
            a.len() as i32,
            b.as_ptr() as i32,
            b.len() as i32,
            out.as_mut_ptr() as i32,
            out.len() as i32,
        )
    };
    if n < 0 {
        return None;
    }
    out.truncate(n as usize);
    Some(out)
}

/// A fake broker for native tests: `(tag, api, a, b) -> response`.
#[cfg(not(target_arch = "wasm32"))]
pub type FakeBroker = Box<dyn Fn(i32, &str, &str, &str) -> Option<Vec<u8>>>;

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    /// Native tests install a fake broker here.
    pub static FAKE: std::cell::RefCell<Option<FakeBroker>> =
        std::cell::RefCell::new(None);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn call_with_cap(kind: i32, api: &str, a: &str, b: &str, _cap: usize) -> Option<Vec<u8>> {
    FAKE.with(|f| f.borrow().as_ref().and_then(|f| f(kind, api, a, b)))
}
