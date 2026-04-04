//! C-compatible API surface consumed by Dart FFI.
//!
//! Every function is `extern "C"`, catches panics, and returns an integer
//! status code: **0** on success, **negative** on error.

use std::ffi::{c_char, c_int, CStr};
use std::panic;

use tracing::error;

use crate::updater::Updater;

// ---------------------------------------------------------------------------
// Error codes
// ---------------------------------------------------------------------------

const CANOPY_OK: c_int = 0;
const CANOPY_ERR_NULL_PTR: c_int = -1;
const CANOPY_ERR_INVALID_UTF8: c_int = -2;
const CANOPY_ERR_INIT: c_int = -3;
const CANOPY_ERR_CHECK: c_int = -4;
const CANOPY_ERR_UPDATE: c_int = -5;
const CANOPY_ERR_STATE: c_int = -6;
const CANOPY_ERR_PANIC: c_int = -99;

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Run a closure, catching panics and converting them to an error code.
fn catch<F: FnOnce() -> c_int + panic::UnwindSafe>(f: F) -> c_int {
    match panic::catch_unwind(f) {
        Ok(code) => code,
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<&str>() {
                (*s).to_string()
            } else if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else {
                "unknown panic".to_string()
            };
            error!(%msg, "caught panic in FFI boundary");
            CANOPY_ERR_PANIC
        }
    }
}

/// Safely convert a C string pointer to a `&str`.
fn cstr_to_str<'a>(ptr: *const c_char) -> Result<&'a str, c_int> {
    if ptr.is_null() {
        return Err(CANOPY_ERR_NULL_PTR);
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map_err(|_| CANOPY_ERR_INVALID_UTF8)
}

/// Write a Rust string into the caller-provided C buffer.
/// Returns the number of bytes written (excluding NUL), or a negative error.
fn write_to_buf(s: &str, buf: *mut c_char, buf_len: c_int) -> c_int {
    if buf.is_null() {
        return CANOPY_ERR_NULL_PTR;
    }
    let max = buf_len as usize;
    if max == 0 {
        return CANOPY_ERR_NULL_PTR;
    }

    let bytes = s.as_bytes();
    let copy_len = bytes.len().min(max - 1); // leave room for NUL
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf as *mut u8, copy_len);
        *((buf as *mut u8).add(copy_len)) = 0; // NUL terminator
    }
    copy_len as c_int
}

// ---------------------------------------------------------------------------
// Public C API
// ---------------------------------------------------------------------------

/// Initialise the Canopy updater with a JSON configuration string.
///
/// Must be called exactly once before any other `canopy_*` function.
/// Returns 0 on success, negative on error.
#[no_mangle]
pub extern "C" fn canopy_init(config_json: *const c_char) -> c_int {
    catch(|| {
        let json = match cstr_to_str(config_json) {
            Ok(s) => s,
            Err(code) => return code,
        };

        match Updater::init_global(json) {
            Ok(()) => CANOPY_OK,
            Err(e) => {
                error!(%e, "canopy_init failed");
                CANOPY_ERR_INIT
            }
        }
    })
}

/// Check the server for available updates.
///
/// On success, writes a JSON string into `result_buf` describing the available
/// patch (or `"null"` if up-to-date). Returns the number of bytes written on
/// success, or a negative error code.
#[no_mangle]
pub extern "C" fn canopy_check_update(result_buf: *mut c_char, buf_len: c_int) -> c_int {
    catch(|| {
        let mut updater = match Updater::global() {
            Ok(u) => u,
            Err(e) => {
                error!(%e, "canopy_check_update: not initialised");
                return CANOPY_ERR_INIT;
            }
        };

        match updater.check_update() {
            Ok(Some(info)) => {
                let json = match serde_json::to_string(&info) {
                    Ok(j) => j,
                    Err(e) => {
                        error!(%e, "failed to serialise PatchInfo");
                        return CANOPY_ERR_CHECK;
                    }
                };
                write_to_buf(&json, result_buf, buf_len)
            }
            Ok(None) => write_to_buf("null", result_buf, buf_len),
            Err(e) => {
                error!(%e, "canopy_check_update failed");
                CANOPY_ERR_CHECK
            }
        }
    })
}

/// Download and apply the pending update.
///
/// `progress_cb` is an optional C function pointer that receives a float
/// (0.0 to 1.0) indicating download progress.
/// Returns 0 on success, negative on error.
#[no_mangle]
pub extern "C" fn canopy_update(progress_cb: Option<extern "C" fn(f32)>) -> c_int {
    catch(|| {
        let mut updater = match Updater::global() {
            Ok(u) => u,
            Err(e) => {
                error!(%e, "canopy_update: not initialised");
                return CANOPY_ERR_INIT;
            }
        };

        match updater.apply_update(progress_cb) {
            Ok(()) => CANOPY_OK,
            Err(e) => {
                error!(%e, "canopy_update failed");
                CANOPY_ERR_UPDATE
            }
        }
    })
}

/// Return the currently active patch number (0 = original release).
///
/// Returns the patch number (>= 0) on success, negative on error.
#[no_mangle]
pub extern "C" fn canopy_current_patch() -> c_int {
    catch(|| {
        let updater = match Updater::global() {
            Ok(u) => u,
            Err(e) => {
                error!(%e, "canopy_current_patch: not initialised");
                return CANOPY_ERR_INIT;
            }
        };

        updater.current_patch() as c_int
    })
}

/// Report that the app has booted successfully with the current patch.
///
/// This resets the crash-loop counter. Must be called after the app has
/// verified it is running correctly (e.g. after the first frame renders).
/// Returns 0 on success, negative on error.
#[no_mangle]
pub extern "C" fn canopy_report_boot_success() -> c_int {
    catch(|| {
        let mut updater = match Updater::global() {
            Ok(u) => u,
            Err(e) => {
                error!(%e, "canopy_report_boot_success: not initialised");
                return CANOPY_ERR_INIT;
            }
        };

        match updater.report_boot_success() {
            Ok(()) => CANOPY_OK,
            Err(e) => {
                error!(%e, "canopy_report_boot_success failed");
                CANOPY_ERR_STATE
            }
        }
    })
}

/// Tear down the Canopy updater.
///
/// After this call, all other `canopy_*` functions will return an error.
/// Currently a no-op beyond logging, since the global singletons use
/// `OnceLock` and persist for the process lifetime (which is appropriate for
/// a mobile app that only initialises once).
/// Returns 0 on success.
#[no_mangle]
pub extern "C" fn canopy_destroy() -> c_int {
    catch(|| {
        tracing::info!("canopy_destroy called");
        // OnceLock doesn't support resetting, and that's fine — the Flutter
        // engine also lives for the process lifetime on mobile.
        CANOPY_OK
    })
}
