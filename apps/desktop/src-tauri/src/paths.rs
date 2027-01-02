//! Where CeeVee keeps things on disk. Every folder comes from [`folder`], so the Mac App Store build
//! (feature `appstore`, see `docs/APP_STORE.md`) differs from the other builds in this file only.

#[cfg(any(feature = "appstore", test))]
use std::path::Path;
use std::path::PathBuf;

use tauri::{AppHandle, Manager};

/// The App Group the Turtlebox apps from the Mac App Store share. Must match
/// `appstore/entitlements.plist`.
#[cfg(any(all(feature = "appstore", target_os = "macos"), test))]
const APP_GROUP: &str = "group.X68DUV4W5M.studio.turtlebox";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder {
    /// The database, backups, documents and everything else that is only CeeVee's.
    Data,
    /// The local AI models, shared with the other Turtlebox apps.
    Models,
}

/// The folder for `which`. In the App Store build macOS points the home folder at the sandbox
/// container, so `Data` is inside it, and `Models` is in the App Group.
pub fn folder(app: &AppHandle, which: Folder) -> Result<PathBuf, String> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    match which {
        Folder::Data => Ok(data),
        Folder::Models => {
            #[cfg(feature = "appstore")]
            return Ok(store_models(&data, group_container().as_deref()));
            #[cfg(not(feature = "appstore"))]
            {
                let platform = app.path().data_dir().map_err(|e| e.to_string())?;
                Ok(ceevee_ai::shared::shared_models_dir(&platform))
            }
        }
    }
}

#[cfg(any(feature = "appstore", test))]
fn store_models(data: &Path, group: Option<&Path>) -> PathBuf {
    if let Some(group) = group {
        // The same layout as outside the sandbox, so docs/SHARED_MODELS.md holds in both.
        let platform = group.join("Library").join("Application Support");
        let shared = ceevee_ai::shared::shared_models_dir(&platform);
        match check_writable(&shared) {
            Ok(()) => return shared,
            Err(e) => tracing::warn!("no App Group folder, keeping models in CeeVee's own: {e}"),
        }
    }
    data.join("models")
}

/// macOS names a group folder even when the app may not use it, so the only test is to write there.
#[cfg(any(feature = "appstore", test))]
fn check_writable(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(".ceevee-write-test");
    std::fs::write(&probe, "")?;
    std::fs::remove_file(&probe)
}

#[cfg(all(feature = "appstore", target_os = "macos"))]
fn group_container() -> Option<PathBuf> {
    use objc2_foundation::{NSFileManager, NSString};
    let url = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(&NSString::from_str(APP_GROUP))?;
    Some(PathBuf::from(url.path()?.to_string()))
}

/// There is no App Group off the Mac; this keeps the feature compiling in checks elsewhere.
#[cfg(all(feature = "appstore", not(target_os = "macos")))]
fn group_container() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ceevee-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn store_models_live_in_the_app_group() {
        let d = scratch("group");
        let group = d.join("group");
        std::fs::create_dir_all(&group).unwrap();
        let models = store_models(&d.join("own"), Some(&group));
        assert!(models.starts_with(&group), "{}", models.display());
        assert!(models.ends_with("studio.turtlebox/models"));
        assert_eq!(std::fs::read_dir(&models).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A build without the group in its provisioning profile still has somewhere to put models, and
    /// it is the folder `models::models_dir` moves them out of once the group works.
    #[test]
    fn store_models_fall_back_to_ceevees_own_folder() {
        let d = scratch("fallback");
        let own = d.join("own");
        assert_eq!(store_models(&own, None), own.join("models"));
        // A file where the group should be stands in for a group the sandbox refuses.
        let refused = d.join("refused");
        std::fs::write(&refused, "x").unwrap();
        assert_eq!(store_models(&own, Some(&refused)), own.join("models"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_entitlements_name_the_same_app_group() {
        let plist = include_str!("../appstore/entitlements.plist");
        assert!(plist.contains("com.apple.security.application-groups"));
        assert!(plist.contains(&format!("<string>{APP_GROUP}</string>")));
    }

    /// A module that worked out a folder by itself could miss the sandbox.
    #[test]
    fn only_this_module_works_out_data_folders() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            if path.ends_with("paths.rs") || path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(&path).unwrap();
            for call in [".app_data_dir()", ".data_dir()", ".app_local_data_dir()"] {
                let found = code.contains(call);
                assert!(!found, "{}: use paths::folder, not {call}", path.display());
            }
        }
    }
}
