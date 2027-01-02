//! CeeVee desktop shell: window, tray, single instance and the typed command
//! surface the UI calls. Domain logic lives in the `ceevee-*` crates.

mod add_job;
mod ai_cmd;
mod analytics_cmd;
mod apply_tool;
mod backup_cmd;
mod batch_cmd;
mod chat_act;
mod chat_history_cmd;
mod commands;
mod data_cmd;
mod deep_link;
mod diagnostics;
mod extension_cmd;
mod feedback_cmd;
mod form_chat;
mod guide_cmd;
mod jobsite_cmd;
mod license_cmd;
mod mail_cmd;
mod mcp_cmd;
mod models;
#[allow(dead_code)] // called by feature crates as they land
mod notifications;
mod paths;
mod profile_cmd;
mod scheduler;
mod search_task;
#[cfg(debug_assertions)]
mod self_test;
mod sheet_cmd;
mod store;
mod terms_cmd;
mod tray;
mod updater;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

#[tauri::command]
#[specta::specta]
async fn app_info(db: tauri::State<'_, ceevee_db::Db>) -> Result<ceevee_core::AppInfo, String> {
    Ok(ceevee_core::AppInfo {
        name: "CeeVee".into(),
        version: diagnostics::build_label(),
        schema_version: db.schema_version().await.map_err(|e| e.to_string())? as u32,
    })
}

/// Typed command/event surface shared with the UI. `export_bindings` writes the
/// TypeScript side; a test keeps the committed file in sync.
pub fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            app_info,
            analytics_cmd::analytics_status,
            analytics_cmd::set_analytics_consent,
            backup_cmd::backup_status,
            backup_cmd::set_backup_settings,
            backup_cmd::back_up_now,
            backup_cmd::choose_backup_folder,
            backup_cmd::open_backup_folder,
            data_cmd::choose_backup_file,
            data_cmd::restore_backup,
            data_cmd::delete_all_data,
            data_cmd::open_at_login,
            data_cmd::set_open_at_login,
            license_cmd::license_status,
            license_cmd::activate_license,
            license_cmd::deactivate_license,
            license_cmd::open_license_page,
            ai_cmd::ai_settings,
            ai_cmd::set_ai_settings,
            ai_cmd::ai_check,
            ai_cmd::ai_status,
            ai_cmd::open_turtle_ai_page,
            diagnostics::diagnostics,
            diagnostics::dismiss_crash,
            diagnostics::open_log_folder,
            license_cmd::open_info_page,
            extension_cmd::extension_status,
            extension_cmd::extension_approve,
            extension_cmd::extension_deny,
            extension_cmd::extension_disconnect_all,
            extension_cmd::extension_open_store,
            mcp_cmd::mcp_status,
            mcp_cmd::set_mcp_enabled,
            mcp_cmd::reset_mcp_token,
            terms_cmd::terms_accepted_version,
            terms_cmd::accept_terms,
            feedback_cmd::feedback_available,
            feedback_cmd::send_feedback,
            feedback_cmd::feedback_email,
            updater::check_for_update,
            updater::pending_update,
            updater::install_update,
            commands::import_linkedin_connections,
            commands::list_jobs,
            commands::refresh_found_jobs,
            commands::tidy_jobs,
            commands::suggest_job_types,
            commands::dismiss_job_type_suggestion,
            commands::list_job_type_matches,
            commands::people_at_job,
            commands::dismiss_job,
            commands::save_jobs,
            commands::open_posting,
            commands::list_companies,
            commands::find_company_boards,
            commands::add_company,
            commands::unwatch_company,
            commands::add_job_board,
            commands::list_job_boards,
            commands::remove_job_board,
            commands::get_starter_feed,
            commands::set_starter_feed,
            jobsite_cmd::list_job_sites,
            jobsite_cmd::set_job_site_on,
            jobsite_cmd::connect_job_site,
            jobsite_cmd::cancel_job_site_sign_in,
            jobsite_cmd::disconnect_job_site,
            jobsite_cmd::get_auto_apply,
            jobsite_cmd::set_auto_apply,
            batch_cmd::batch_view,
            batch_cmd::batch_add,
            batch_cmd::batch_remove,
            batch_cmd::batch_answer,
            batch_cmd::batch_approve,
            batch_cmd::batch_retry,
            batch_cmd::batch_mark_sent,
            batch_cmd::batch_set_limits,
            batch_cmd::batch_set_paused,
            guide_cmd::interview_guide,
            guide_cmd::interview_guides,
            guide_cmd::interview_guide_make,
            guide_cmd::interview_guide_answer,
            guide_cmd::interview_guide_feedback,
            guide_cmd::interview_guide_people,
            guide_cmd::interview_guide_site,
            guide_cmd::interview_guide_news,
            guide_cmd::company_news,
            guide_cmd::set_company_news,
            guide_cmd::interview_google_calendar,
            guide_cmd::interview_day_pdf,
            commands::run_search,
            commands::preview_resume_import,
            commands::read_resume_file,
            commands::save_base_resume,
            commands::apply_profile_changes,
            profile_cmd::get_profile_view,
            profile_cmd::save_profile_view,
            profile_cmd::profile_usage,
            profile_cmd::get_profile_answers,
            profile_cmd::save_profile_answers,
            commands::list_categories,
            commands::create_category,
            commands::update_category,
            commands::delete_category,
            commands::set_category_active,
            commands::list_proposals,
            commands::skip_proposal,
            commands::approve_proposal,
            models::model_status,
            models::start_model_download,
            models::model_progress,
            models::cancel_model_download,
            models::ask_model,
            add_job::read_job_link,
            add_job::add_job,
            add_job::start_application,
            sheet_cmd::sheet_open,
            sheet_cmd::sheet_view,
            sheet_cmd::sheet_set_columns,
            sheet_cmd::sheet_check,
            sheet_cmd::sheet_cancel,
            sheet_cmd::sheet_close,
            sheet_cmd::sheet_add,
            sheet_cmd::sheet_companies,
            sheet_cmd::sheet_watch,
            chat_act::chat_act,
            chat_history_cmd::chat_history_load,
            chat_history_cmd::chat_history_add,
            chat_history_cmd::chat_history_new,
            chat_history_cmd::chat_history_clear,
            form_chat::form_chat,
            commands::list_documents,
            commands::get_document,
            commands::create_document,
            commands::save_document,
            commands::undo_document,
            commands::redo_document,
            commands::chat_edit_document,
            commands::export_document_pdf,
            commands::export_document_docx,
            commands::show_in_folder,
            commands::draft_for_job,
            commands::resume_gap,
            commands::save_job_draft,
            commands::prepare_application,
            commands::list_applications,
            commands::add_application,
            commands::import_applications,
            commands::export_applications_csv,
            commands::set_application_plan,
            commands::set_application_title,
            commands::application_detail,
            commands::practice_questions,
            commands::practice_feedback,
            commands::practice_save,
            commands::practice_notes,
            commands::practice_delete,
            commands::interview_calendar_file,
            commands::set_application_status,
            commands::pending_approval_count,
            mail_cmd::imap_preset,
            mail_cmd::list_mail_accounts,
            mail_cmd::connect_imap,
            mail_cmd::google_available,
            mail_cmd::connect_google,
            mail_cmd::cancel_google_sign_in,
            mail_cmd::disconnect_mail_account,
            mail_cmd::sync_mail,
            mail_cmd::list_inbox,
            mail_cmd::unread_mail_count,
            mail_cmd::open_message,
            mail_cmd::link_message,
            mail_cmd::draft_mail_reply,
            mail_cmd::list_application_choices,
            mail_cmd::list_found_jobs,
            mail_cmd::confirm_found_job,
            mail_cmd::confirm_all_found_jobs,
            mail_cmd::dismiss_found_job,
            mail_cmd::move_found_job_to_network,
            commands::list_people,
            commands::import_contacts,
            commands::set_person_tier,
            commands::people_due,
            commands::snooze_person,
            commands::log_contact,
            commands::list_meetings,
            commands::plan_meeting,
            commands::finish_meeting,
            commands::cancel_meeting,
            commands::meeting_prep,
            commands::meeting_calendar_file,
            commands::intro_paths,
            commands::intro_draft,
            commands::record_intro_ask,
            commands::network_progress,
            commands::set_network_goal
        ])
        .typ::<ceevee_core::Event>()
}

pub const BINDINGS_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/lib/bindings.ts");

/// Write `ui/src/lib/bindings.ts`. Run from `apps/desktop/src-tauri`:
/// `cargo run -- --export-bindings`.
pub fn export_bindings() -> Result<(), Box<dyn std::error::Error>> {
    specta_builder().export(specta_typescript::Typescript::default(), BINDINGS_PATH)?;
    Ok(())
}

/// Show and focus the one main window. If it was somehow destroyed, rebuild it
/// from the config so there is still exactly one window.
pub(crate) fn show_main_window(app: &AppHandle) {
    let window = app.get_webview_window(MAIN_WINDOW).or_else(|| {
        let cfg = app
            .config()
            .app
            .windows
            .iter()
            .find(|c| c.label == MAIN_WINDOW)?;
        tauri::WebviewWindowBuilder::from_config(app, cfg)
            .and_then(|b| b.build())
            .map_err(|e| tracing::warn!("could not recreate main window: {e}"))
            .ok()
    });
    if let Some(w) = window {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

const MAIN_WINDOW: &str = "main";

/// Launch at login is on by default; the first run switches it on and records
/// that it did, so a later "off" in Settings sticks.
#[cfg(not(feature = "mas"))]
fn launch_at_login_default(app: &tauri::App) {
    use tauri_plugin_autostart::ManagerExt;
    let db = app.state::<ceevee_db::Db>().inner().clone();
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        if db
            .get_setting("launch_at_login.initialized")
            .await
            .ok()
            .flatten()
            .is_some()
        {
            return;
        }
        if let Err(e) = handle.autolaunch().enable() {
            tracing::warn!("could not enable launch at login: {e}");
        }
        let _ = db.set_setting("launch_at_login.initialized", "1").await;
    });
}

pub fn run() {
    let builder = specta_builder();
    #[cfg(debug_assertions)]
    if let Err(e) = export_bindings() {
        eprintln!("could not export TypeScript bindings: {e}");
    }

    // Single instance must come first so a second launch (for example a ceevee:// link) is handed to this one.
    let tb = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_deep_link::init());
    // The App Store build has no login-item plugin (sandbox) and no self-updater (the store updates).
    #[cfg(not(feature = "mas"))]
    let tb = tb
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_updater::Builder::new().build());
    let app = tb
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            diagnostics::setup(app);
            let dir = paths::folder(app.handle(), paths::Folder::Data)?;
            // Also carries out a restore or delete the person asked for just before a restart.
            let (db, done) = tauri::async_runtime::block_on(ceevee_db::Db::open_app(&dir))?;
            data_cmd::announce(app.handle(), done);
            let bus = ceevee_core::EventBus::new(256);
            scheduler::spawn(db.clone(), bus.clone());
            search_task::spawn(app.handle().clone(), db.clone(), bus.clone());
            mail_cmd::spawn(app.handle().clone(), db.clone(), bus.clone());
            let mut registry = ceevee_agent::tools::Registry::new();
            ceevee_agent::builtin::register_all(&mut registry, &db)?;
            apply_tool::register(&mut registry, app.handle(), &db)?;
            add_job::register(&mut registry, app.handle())?;
            sheet_cmd::register(&mut registry, app.handle())?;
            app.manage(std::sync::Arc::new(sheet_cmd::SheetState::default()));
            app.manage(registry);
            app.manage(std::sync::Arc::new(models::DownloadState::default()));
            app.manage(std::sync::Arc::new(models::Engine::default()));
            app.manage(bus);
            app.manage(mail_cmd::GoogleSignIn::default());
            app.manage(jobsite_cmd::JobSiteSignIn::default());
            license_cmd::setup(app, db.clone());
            store::setup(app);
            ai_cmd::setup(app);
            analytics_cmd::setup(app, db.clone());
            extension_cmd::setup(app, db.clone());
            mcp_cmd::setup(app, db.clone());
            batch_cmd::spawn(app.handle().clone(), db.clone());
            guide_cmd::spawn(app.handle().clone(), db.clone());
            backup_cmd::spawn(app.handle().clone(), db.clone());
            deep_link::setup(app);
            app.manage(db);
            #[cfg(debug_assertions)]
            self_test::spawn(app.handle().clone());

            tray::build(app)?;
            #[cfg(not(feature = "mas"))]
            {
                updater::start(app);
                launch_at_login_default(app);
            }
            if std::env::args().any(|a| a == "--minimized") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            Ok(())
        })
        // Closing the window hides to the tray; Quit is in the tray menu.
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler({
            // Count each command for the anonymous usage statistics, then run it.
            let run = builder.invoke_handler();
            move |invoke| {
                analytics_cmd::count(invoke.message.command());
                run(invoke)
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building CeeVee");

    app.run(|app, event| match event {
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(), // keep running in the tray
        // Clicking the Dock icon while the window is hidden (macOS).
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => show_main_window(app),
        _ => {
            let _ = app;
        }
    });
}

/// Run as the go-between for apps that talk over standard input and output, such as Claude
/// Desktop (`CeeVee --mcp-stdio <connection file>`). It never opens a window or the database.
pub fn mcp_stdio(connection_file: Option<String>) {
    let Some(file) = connection_file else {
        eprintln!("usage: CeeVee --mcp-stdio <connection file>");
        std::process::exit(2);
    };
    ceevee_mcp::stdio::run(
        std::path::Path::new(&file),
        std::io::stdin().lock(),
        std::io::stdout().lock(),
    );
}

/// True if the committed bindings file matches what the code would generate.
/// This is a command-line mode rather than a unit test: on Windows a test
/// executable that links Tauri lacks the application manifest and fails to
/// start (STATUS_ENTRYPOINT_NOT_FOUND).
pub fn bindings_are_current() -> Result<bool, Box<dyn std::error::Error>> {
    let tmp = std::env::temp_dir().join("ceevee-bindings-check.ts");
    specta_builder().export(specta_typescript::Typescript::default(), &tmp)?;
    let norm = |s: String| s.replace("\r\n", "\n");
    let generated = norm(std::fs::read_to_string(&tmp)?);
    let current = generated == norm(std::fs::read_to_string(BINDINGS_PATH)?);
    if !current {
        // Show what the file should contain so a stale CI run can be fixed without a local build.
        eprintln!("----- generated bindings.ts -----\n{generated}\n----- end -----");
    }
    Ok(current)
}

#[cfg(test)]
mod window_tests {
    /// The app is built around exactly one window; Dock, taskbar, tray and a
    /// second launch all show that window, so the config must not add another.
    #[test]
    fn config_declares_exactly_one_main_window() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let windows = conf["app"]["windows"].as_array().unwrap();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0]["label"], super::MAIN_WINDOW);
    }
}
