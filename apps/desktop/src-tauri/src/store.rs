//! The Mac App Store purchase (feature `mas`, see `docs/APP_STORE.md`). The purchase itself is StoreKit in
//! `native/store.m`; this file passes its answers to the license service. Every other build has the same
//! functions that do nothing, so callers need no `cfg`.

#[cfg(not(all(feature = "mas", target_os = "macos")))]
mod imp {
    pub fn setup(_app: &tauri::App) {}
    pub fn buy() -> Result<(), String> {
        Err("Purchases are only in the Mac App Store version.".into())
    }
    pub fn restore() -> Result<(), String> {
        Err("Purchases are only in the Mac App Store version.".into())
    }
}

#[cfg(all(feature = "mas", target_os = "macos"))]
mod imp {
    use std::ffi::{c_char, c_int, CStr, CString};
    use std::sync::{Arc, OnceLock};

    use chrono::Utc;
    use tauri::{AppHandle, Emitter, Manager};

    use crate::license_cmd::Service;

    /// The in-app purchase made in App Store Connect: non-consumable, $19.99.
    const PRODUCT_ID: &str = "studio.turtlebox.ceevee.full";

    extern "C" {
        fn ceevee_store_start(product_id: *const c_char, cb: extern "C" fn(c_int, *const c_char));
        fn ceevee_store_buy();
        fn ceevee_store_restore();
        fn ceevee_store_receipt_has_product(product_id: *const c_char) -> c_int;
    }

    static APP: OnceLock<AppHandle> = OnceLock::new();

    const OWNED: c_int = 1;
    const NOTHING_TO_RESTORE: c_int = 2;
    const CANCELLED: c_int = 4;
    const NOT_AVAILABLE: c_int = 5;

    /// What to tell the person for an event, and whether it unlocks.
    fn words(event: c_int, detail: &str) -> (bool, String) {
        match event {
            OWNED => (true, "Thank you! CeeVee is unlocked.".into()),
            NOTHING_TO_RESTORE => (
                false,
                "No earlier purchase was found for this Apple ID. Sign in to the App Store with the Apple ID you bought with, then try again.".into(),
            ),
            CANCELLED => (false, String::new()),
            NOT_AVAILABLE => (
                false,
                "The purchase is not available right now. Check your internet connection and try again.".into(),
            ),
            _ => (false, format!("The App Store could not finish that: {detail}")),
        }
    }

    extern "C" fn on_event(event: c_int, message: *const c_char) {
        let Some(app) = APP.get().cloned() else {
            return;
        };
        let detail = if message.is_null() {
            String::new()
        } else {
            // Safety: StoreKit passes a NUL-terminated string that lives for this call.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        tauri::async_runtime::spawn(async move {
            let (owned, text) = words(event, &detail);
            if owned {
                if let Some(svc) = app.try_state::<Arc<Service>>() {
                    if let Err(e) = svc.set_store_owned(Utc::now()).await {
                        tracing::warn!("could not save the App Store purchase: {e}");
                    }
                }
            }
            // The License panel listens for this, shows the message and reloads the status.
            let _ = app.emit(
                "license-link",
                serde_json::json!({ "ok": owned, "message": text }),
            );
        });
    }

    /// Start listening for purchases at launch, and unlock quietly when the receipt already names the purchase.
    pub fn setup(app: &tauri::App) {
        let _ = APP.set(app.handle().clone());
        let id = CString::new(PRODUCT_ID).expect("no NUL in the product id");
        // Safety: the callback is a plain function, and the id is copied by the native side.
        unsafe { ceevee_store_start(id.as_ptr(), on_event) };
        // Safety: as above.
        if unsafe { ceevee_store_receipt_has_product(id.as_ptr()) } == 1 {
            on_event(OWNED, std::ptr::null());
        }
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

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_a_purchase_unlocks() {
            assert!(words(OWNED, "").0);
            for e in [NOTHING_TO_RESTORE, CANCELLED, NOT_AVAILABLE, 3] {
                assert!(!words(e, "x").0);
            }
            assert!(words(CANCELLED, "").1.is_empty());
        }
    }
}

pub use imp::{buy, restore, setup};
