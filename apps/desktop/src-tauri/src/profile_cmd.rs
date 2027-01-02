//! Tauri commands for the Profile page. The work is in `ceevee_profile::view`.

use ceevee_profile::answers::{AnswerSet, AnswerView};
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

/// The common application questions (work authorization, visa, military, equal opportunity) and
/// the answers saved for them. These stay on this computer and are not part of the profile that
/// resumes, cloud models or outside apps see.
#[tauri::command]
#[specta::specta]
pub async fn get_profile_answers(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<AnswerView>, String> {
    ceevee_profile::answers::load(&db).await
}

/// Save answers to the common application questions. An empty value clears one.
#[tauri::command]
#[specta::specta]
pub async fn save_profile_answers(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    answers: Vec<AnswerSet>,
) -> Result<Vec<AnswerView>, String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_profile::answers::store(&db, &answers).await?;
    ceevee_profile::answers::load(&db).await
}
