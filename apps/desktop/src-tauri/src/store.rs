//! The Mac App Store purchase (feature `mas`, see `docs/APP_STORE.md`). StoreKit itself is in the
//! `ceevee-store` crate; this file passes its answers to the license service. Every other build has
//! the same functions that do nothing, so callers need no `cfg`.

#[cfg(not(feature = "mas"))]
mod imp {
    pub fn setup(_app: &tauri::App) {}
    pub fn buy() -> Result<(), String> {
        Err("Purchases are only in the Mac App Store version.".into())
    }
    pub fn restore() -> Result<(), String> {
        Err("Purchases are only in the Mac App Store version.".into())
    }
}

#[cfg(feature = "mas")]
mod imp {
    use std::sync::{Arc, OnceLock};

    use ceevee_store::Event;
    use chrono::Utc;
    use tauri::{AppHandle, Emitter, Manager};

    use crate::license_cmd::Service;

    /// The in-app purchase made in App Store Connect: non-consumable, $19.99.
    const PRODUCT_ID: &str = "studio.turtlebox.ceevee.full";

    static APP: OnceLock<AppHandle> = OnceLock::new();

    /// What to tell the person for an event, and whether it unlocks.
    fn words(event: &Event) -> (bool, String) {
        match event {
            Event::Owned => (true, "Thank you! CeeVee is unlocked.".into()),
            Event::NothingToRestore => (
                false,
                "No earlier purchase was found for this Apple ID. Sign in to the App Store with the Apple ID you bought with, then try again.".into(),
            ),
            Event::Cancelled => (false, String::new()),
            Event::NotAvailable => (
                false,
                "The purchase is not available right now. Check your internet connection and try again.".into(),
            ),
            Event::Failed(detail) => (false, format!("The App Store could not finish that: {detail}")),
        }
    }

    fn on_event(event: Event) {
        let Some(app) = APP.get().cloned() else {
            return;
        };
        tauri::async_runtime::spawn(async move {
            let (owned, text) = words(&event);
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
        if ceevee_store::start(PRODUCT_ID, on_event) {
            on_event(Event::Owned);
        }
    }

    pub fn buy() -> Result<(), String> {
        ceevee_store::buy()
    }

    pub fn restore() -> Result<(), String> {
        ceevee_store::restore()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_a_purchase_unlocks() {
            assert!(words(&Event::Owned).0);
            for e in [
                Event::NothingToRestore,
                Event::Cancelled,
                Event::NotAvailable,
                Event::Failed("x".into()),
            ] {
                assert!(!words(&e).0);
            }
            assert!(words(&Event::Cancelled).1.is_empty());
        }
    }
}

pub use imp::{buy, restore, setup};
