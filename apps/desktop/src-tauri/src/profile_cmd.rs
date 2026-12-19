//! Tauri commands for the Profile page. The work is in `ceevee_profile::view`.

use ceevee_profile::view::{ProfileUse, ProfileView};

/// The profile for the Profile page.
#[tauri::command]
#[specta::specta]
pub async fn get_profile_view(db: tauri::State<'_, ceevee_db::Db>) -> Result<ProfileView, String> {
    ceevee_profile::view::load(&db).await
}

/// Save the Profile page. Replaces what is stored with what the page shows.
#[tauri::command]
#[specta::specta]
pub async fn save_profile_view(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    profile: ProfileView,
) -> Result<ProfileView, String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_profile::view::store(&db, &profile).await?;
    ceevee_profile::view::load(&db).await
}

/// Which resumes and letters use each part of the profile.
#[tauri::command]
#[specta::specta]
pub async fn profile_usage(db: tauri::State<'_, ceevee_db::Db>) -> Result<Vec<ProfileUse>, String> {
    ceevee_profile::view::usage(&db).await
}
