//! Strings across the C boundary (macOS, Linux): UTF-8 and NUL-terminated. A string returned by one
//! of the engine's functions belongs to the caller, who frees it with `nukta_string_free`.

use std::ffi::{c_char, CStr, CString};
use std::ptr;

/// # Safety
/// `text` must be NULL or a NUL-terminated string.
pub(crate) unsafe fn from_c<'a>(text: *const c_char) -> Option<&'a str> {
    if text.is_null() {
        return None;
    }
    CStr::from_ptr(text).to_str().ok()
}

pub(crate) fn to_c(text: String) -> *mut c_char {
    CString::new(text).map_or(ptr::null_mut(), CString::into_raw)
}
