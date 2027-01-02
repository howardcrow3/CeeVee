//! The Mac App Store purchase, for the Mac App Store build (`docs/APP_STORE.md`). StoreKit is in
//! `native/store.m`; this file is the only Rust that calls it, and gives the rest of CeeVee a safe
//! interface. Off the Mac the same functions exist and report that purchases are not available.

/// What StoreKit reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Bought or restored: CeeVee is unlocked.
    Owned,
    /// A restore finished and the Apple ID has no purchase of CeeVee.
    NothingToRestore,
    /// The person closed the App Store sheet.
    Cancelled,
    /// The product could not be found (not set up in App Store Connect yet, or no network).
    NotAvailable,
    /// Anything else, with the App Store's words.
    Failed(String),
}

impl Event {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn from_native(code: i32, message: String) -> Self {
        match code {
            1 => Event::Owned,
            2 => Event::NothingToRestore,
            4 => Event::Cancelled,
            5 => Event::NotAvailable,
            _ => Event::Failed(message),
        }
    }
}

#[cfg(target_os = "macos")]
mod native {
    #![allow(unsafe_code)]

    use std::ffi::{c_char, c_int, CStr, CString};
    use std::sync::OnceLock;

    use super::Event;

    type Callback = extern "C" fn(c_int, *const c_char);

    extern "C" {
        fn ceevee_store_start(product_id: *const c_char, cb: Callback);
        fn ceevee_store_buy();
        fn ceevee_store_restore();
        fn ceevee_store_receipt_has_product(product_id: *const c_char) -> c_int;
    }

    static HANDLER: OnceLock<fn(Event)> = OnceLock::new();

    extern "C" fn trampoline(code: c_int, message: *const c_char) {
        let text = if message.is_null() {
            String::new()
        } else {
            // Safety: StoreKit passes a NUL-terminated string that is valid for this call.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        if let Some(handler) = HANDLER.get() {
            handler(Event::from_native(code, text));
        }
    }

    pub fn start(product_id: &str, handler: fn(Event)) -> bool {
        let Ok(id) = CString::new(product_id) else {
            return false;
        };
        let _ = HANDLER.set(handler);
        // Safety: the callback is a plain function and the id is copied by the native side.
        unsafe { ceevee_store_start(id.as_ptr(), trampoline) };
        // Safety: as above.
        unsafe { ceevee_store_receipt_has_product(id.as_ptr()) == 1 }
    }

    pub fn buy() -> Result<(), String> {
        // Safety: no arguments; the native side works on the main queue.
        unsafe { ceevee_store_buy() };
        Ok(())
    }

    pub fn restore() -> Result<(), String> {
        // Safety: as above.
        unsafe { ceevee_store_restore() };
        Ok(())
    }
}

#[cfg(not(target_os = "macos"))]
mod native {
    use super::Event;

    const NO: &str = "Purchases are only in the Mac App Store version.";

    pub fn start(_product_id: &str, _handler: fn(Event)) -> bool {
        false
    }
    pub fn buy() -> Result<(), String> {
        Err(NO.into())
    }
    pub fn restore() -> Result<(), String> {
        Err(NO.into())
    }
}

/// Start listening for purchases. Call at launch, so one that finished while CeeVee was closed is
/// delivered. `handler` runs on a StoreKit thread. Returns true when the app receipt already names
/// the product (a quiet check, with no sign-in prompt).
pub fn start(product_id: &str, handler: fn(Event)) -> bool {
    native::start(product_id, handler)
}

/// Show the App Store purchase sheet. The answer arrives through the handler.
pub fn buy() -> Result<(), String> {
    native::buy()
}

/// Ask the App Store for an earlier purchase. The answer arrives through the handler.
pub fn restore() -> Result<(), String> {
    native::restore()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_codes_map_to_events() {
        assert_eq!(Event::from_native(1, String::new()), Event::Owned);
        assert_eq!(
            Event::from_native(2, String::new()),
            Event::NothingToRestore
        );
        assert_eq!(Event::from_native(4, String::new()), Event::Cancelled);
        assert_eq!(Event::from_native(5, String::new()), Event::NotAvailable);
        assert_eq!(
            Event::from_native(3, "boom".into()),
            Event::Failed("boom".into())
        );
    }
}
