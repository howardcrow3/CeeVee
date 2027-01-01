//! Commands the UI calls that sit on top of the feature crates.

use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Serialize, Type)]
pub struct LinkedInImport {
    pub added: u32,
    pub updated: u32,
}

/// Import the text of LinkedIn's Connections.csv.
#[tauri::command]
#[specta::specta]
pub async fn import_linkedin_connections(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    csv_text: String,
) -> Result<LinkedInImport, String> {
    crate::license_cmd::require_write(&lic).await?;
    let connections =
        ceevee_network::linkedin::parse_connections(&csv_text).map_err(|e| e.to_string())?;
    let s = ceevee_network::linkedin::import(&db, &connections)
        .await
        .map_err(|e| e.to_string())?;
    Ok(LinkedInImport {
        added: s.added as u32,
        updated: s.updated as u32,
    })
}

/// One line of the jobs list.
#[derive(Debug, Clone, Serialize, Type)]
pub struct JobLine {
    pub id: u32,
    pub title: String,
    pub company: Option<String>,
    pub location: Option<String>,
    pub state: String,
    pub score: Option<f64>,
    pub url: String,
    /// How many of your LinkedIn connections currently work at this company.
    pub known: u32,
    /// `strong`, `possible` or `skip`; empty when the job has not been scored.
    pub fit: String,
    /// One plain sentence that says why.
    pub why: String,
    /// Where it was found, such as "Greenhouse job board".
    pub source: String,
    /// When CeeVee first found it, as an ISO date and time.
    pub found: String,
    /// Its company is on the watched list.
    pub watching: bool,
    /// You have applied to it, so the Jobs list hides it; it is in Applications.
    pub applied: bool,
    /// Pay the posting states, such as "$120k-$160k". Empty when it states none.
    pub pay: String,
    /// What the posting says comes on top of salary, such as "bonus, equity". Empty for salary only.
    pub pay_extras: String,
    /// Top of the pay range as dollars a year, to sort by. Absent when unknown or not in dollars.
    pub pay_top: Option<u32>,
}

/// A job that fits a job type well enough to be listed under it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct JobTypeMatch {
    pub job: u32,
    pub job_type: u32,
}

/// Which jobs fit which job types (a stored score of 50 or more).
#[tauri::command]
#[specta::specta]
pub async fn list_job_type_matches(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<JobTypeMatch>, String> {
    let rows = ceevee_search::categories::matches(&db, 50.0)
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|(job, job_type)| JobTypeMatch {
            job: job as u32,
            job_type: job_type as u32,
        })
        .collect())
}

/// Jobs found by searches that you have not dismissed, newest first.
#[tauri::command]
#[specta::specta]
pub async fn list_jobs(db: tauri::State<'_, ceevee_db::Db>) -> Result<Vec<JobLine>, String> {
    let rows = ceevee_search::postings::recent(&db, 5000)
        .await
        .map_err(|e| e.to_string())?;
    let explained = ceevee_search::categories::explanations(&db)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for r in rows {
        let (fit, why) = explained.get(&r.id).cloned().unwrap_or_default();
        let known = match r.company_id {
            Some(c) => ceevee_network::linkedin::connections_at(&db, c)
                .await
                .map(|p| p.len() as u32)
                .unwrap_or(0),
            None => 0,
        };
        out.push(JobLine {
            id: r.id as u32,
            title: r.title,
            company: r.company,
            location: r.location,
            state: r.state,
            score: r.score,
            url: r.url,
            known,
            fit,
            why,
            watching: r.watching,
            applied: r.applied,
            pay: r.pay.as_ref().map(|p| p.text.clone()).unwrap_or_default(),
            pay_extras: r
                .pay
                .as_ref()
                .map(|p| p.extras.join(", "))
                .unwrap_or_default(),
            pay_top: r.pay.as_ref().and_then(|p| p.top),
            found: r.first_seen,
            source: match r.source.as_str() {
                "greenhouse" => "Greenhouse job board".into(),
                "lever" => "Lever job board".into(),
                "ashby" => "Ashby job board".into(),
                "workday" => "Workday job board".into(),
                "gem" => "Gem job board".into(),
                "oracle" => "Oracle Recruiting job board".into(),
                // The open remote-job sites ask to be credited by name.
                other => match ceevee_search::remote_feeds::Feed::parse(other) {
                    Some(feed) => feed.credit().into(),
                    None => other.to_string(),
                },
            },
        });
    }
    Ok(out)
}

/// Fix weak titles on email-found jobs from the job link, and score jobs not yet scored.
#[tauri::command]
#[specta::specta]
pub async fn refresh_found_jobs(db: tauri::State<'_, ceevee_db::Db>) -> Result<u32, String> {
    let fixed = ceevee_search::link::repair_email_titles(&db, 10)
        .await
        .map_err(|e| e.to_string())?;
    let scored = ceevee_search::categories::score_unscored(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(u32::try_from(fixed + scored).unwrap_or(u32::MAX))
}

/// Remove jobs found on company boards that fit none of your job types. Runs once on its own,
/// for jobs found before CeeVee started keeping only matching jobs. Returns how many were
/// removed, or 0 when it already ran.
#[tauri::command]
#[specta::specta]
pub async fn tidy_jobs(db: tauri::State<'_, ceevee_db::Db>) -> Result<u32, String> {
    let n = ceevee_search::relevance::cleanup_once(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(u32::try_from(n.unwrap_or(0)).unwrap_or(u32::MAX))
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct JobTypeSuggestion {
    pub name: String,
    pub title: String,
    pub why: String,
}

/// Job types CeeVee suggests from your mail, applications and profile.
#[tauri::command]
#[specta::specta]
pub async fn suggest_job_types(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<JobTypeSuggestion>, String> {
    let found = ceevee_search::relevance::suggest_job_types(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(found
        .into_iter()
        .map(|s| JobTypeSuggestion {
            name: s.name,
            title: s.title,
            why: s.why,
        })
        .collect())
}

/// Stop suggesting a job type. It stays dismissed.
#[tauri::command]
#[specta::specta]
pub async fn dismiss_job_type_suggestion(
    db: tauri::State<'_, ceevee_db::Db>,
    title: String,
) -> Result<(), String> {
    ceevee_search::relevance::dismiss_job_type(&db, &title)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct KnownLine {
    pub name: String,
    pub title: Option<String>,
    pub profile_url: Option<String>,
}

/// People you know at the company that posted a job.
#[tauri::command]
#[specta::specta]
pub async fn people_at_job(
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<Vec<KnownLine>, String> {
    let p = ceevee_search::postings::get(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let Some(c) = p.company_id else {
        return Ok(Vec::new());
    };
    let people = ceevee_network::linkedin::connections_at(&db, c)
        .await
        .map_err(|e| e.to_string())?;
    Ok(people
        .into_iter()
        .map(|k| KnownLine {
            name: k.full_name,
            title: k.title,
            profile_url: k.profile_url,
        })
        .collect())
}

/// Hide a job you are not interested in.
#[tauri::command]
#[specta::specta]
pub async fn dismiss_job(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::postings::set_state(
        &db,
        i64::from(id),
        ceevee_search::postings::State::Dismissed,
    )
    .await
    .map_err(|e| e.to_string())
}

/// Save (shortlist) or unsave these jobs. Saved jobs are kept at the top of the Saved filter.
#[tauri::command]
#[specta::specta]
pub async fn save_jobs(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    ids: Vec<u32>,
    saved: bool,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let state = if saved {
        ceevee_search::postings::State::Saved
    } else {
        ceevee_search::postings::State::New
    };
    for id in ids {
        ceevee_search::postings::set_state(&db, i64::from(id), state)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Open a job posting in your default browser. Only web addresses are opened.
#[tauri::command]
#[specta::specta]
pub fn open_posting(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("That is not a web address.".into());
    }
    tauri_plugin_opener::open_url(&url, None::<&str>).map_err(|e| e.to_string())
}

/// How many proposals are waiting for you to approve.
#[tauri::command]
#[specta::specta]
pub async fn pending_approval_count(db: tauri::State<'_, ceevee_db::Db>) -> Result<u32, String> {
    let n = ceevee_agent::approvals::pending_count(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(n as u32)
}

/// A company the person watches.
#[derive(Debug, Clone, Serialize, Type)]
pub struct CompanyLine {
    pub id: u32,
    pub name: String,
    /// `Greenhouse`, `Lever`, `Ashby` or `Workday` when its job board was found.
    pub board: Option<String>,
    /// Something to tell the person, such as "could not find a job board".
    pub note: Option<String>,
    /// For a company with no readable board: its careers page, to open in the browser so the CeeVee
    /// extension can capture the jobs shown there.
    pub capture_url: Option<String>,
    /// The job system that careers page uses when it is one CeeVee cannot read, such as `iCIMS`.
    pub capture_system: Option<String>,
}

fn board_label(ats: &str) -> String {
    match ats {
        "greenhouse" => "Greenhouse",
        "lever" => "Lever",
        "ashby" => "Ashby",
        "workday" => "Workday",
        "smartrecruiters" => "SmartRecruiters",
        "workable" => "Workable",
        "recruitee" => "Recruitee",
        "bamboohr" => "BambooHR",
        "breezy" => "Breezy",
        "pinpoint" => "Pinpoint",
        "rippling" => "Rippling",
        "teamtailor" => "Teamtailor",
        "personio" => "Personio",
        "gem" => "Gem",
        "oracle" => "Oracle Recruiting",
        other => other,
    }
    .to_string()
}

fn company_line(c: ceevee_search::companies::Company, note: Option<String>) -> CompanyLine {
    let note = note.or_else(|| {
        c.board_token
            .is_none()
            .then(|| "No job board found yet".to_string())
    });
    CompanyLine {
        id: c.id as u32,
        name: c.name,
        board: c
            .ats
            .as_deref()
            .filter(|_| c.board_token.is_some())
            .map(board_label),
        note,
        capture_url: None,
        capture_system: None,
    }
}

/// Add the careers page to a company with no readable board, so its row can offer browser capture.
async fn with_capture(db: &ceevee_db::Db, mut line: CompanyLine) -> CompanyLine {
    if line.board.is_some() {
        return line;
    }
    if let Ok(Some(url)) = ceevee_search::companies::careers_url(db, i64::from(line.id)).await {
        line.capture_system =
            ceevee_search::captured::no_feed_system(&url).map(|s| s.name().to_string());
        line.capture_url = Some(url);
    }
    line
}

/// The companies being watched, which includes ones kept from email.
#[tauri::command]
#[specta::specta]
pub async fn list_companies(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<CompanyLine>, String> {
    use ceevee_search::companies::Status;
    let rows = ceevee_search::companies::list(&db)
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for c in rows.into_iter().filter(|c| c.status == Status::Watchlist) {
        out.push(with_capture(&db, company_line(c, None)).await);
    }
    Ok(out)
}

/// Look up the job board of every watched company that has none, now, and give the updated list.
/// The same lookup runs before every search; this lets the Companies page show the result at once.
#[tauri::command]
#[specta::specta]
pub async fn find_company_boards(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<CompanyLine>, String> {
    let fetcher = ceevee_search::sources::HttpFetcher::new().map_err(|e| e.to_string())?;
    let now = ceevee_search::sources::now_iso();
    ceevee_search::resolve::resolve_pending(&db, &fetcher, &now, true)
        .await
        .map_err(|e| e.to_string())?;
    list_companies(db).await
}

/// Watch a company by name or careers link, and find its job board.
#[tauri::command]
#[specta::specta]
pub async fn add_company(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    name: String,
    link: Option<String>,
) -> Result<CompanyLine, String> {
    crate::license_cmd::require_write(&lic).await?;
    let fetcher = ceevee_search::sources::HttpFetcher::new().map_err(|e| e.to_string())?;
    let a = ceevee_search::resolve::add_watched(&db, &fetcher, &name, link.as_deref())
        .await
        .map_err(|e| e.to_string())?;
    Ok(with_capture(&db, company_line(a.company, a.note)).await)
}

/// What "Add a job board" did with a site, in plain words.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BoardResult {
    /// A sentence for the person.
    pub message: String,
    /// `direct`, `feed`, `email_alert`, `extension` or `unsupported`.
    pub method: String,
    /// What to call the site.
    pub name: String,
    /// What the person does next (email alerts), one sentence each.
    pub steps: Vec<String>,
    /// A page to open to do those steps.
    pub open_url: Option<String>,
    /// Whether the browser extension can also capture this site while they browse.
    pub extension_too: bool,
    /// The watched company, when the site was a supported board system.
    pub company: Option<CompanyLine>,
}

/// A site followed by email alert or browser capture.
#[derive(Debug, Clone, Serialize, Type)]
pub struct FollowedBoard {
    pub domain: String,
    pub name: String,
    pub method: String,
}

/// Follow any job site or saved search the best way available: read it directly, read its email
/// alerts, or say plainly that it cannot be followed yet. The request is counted by site domain.
#[tauri::command]
#[specta::specta]
pub async fn add_job_board(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    input: String,
) -> Result<BoardResult, String> {
    crate::license_cmd::require_write(&lic).await?;
    let fetcher = ceevee_search::sources::HttpFetcher::new().map_err(|e| e.to_string())?;
    let out = ceevee_search::boards::add(&db, &fetcher, &input, &ceevee_search::sources::now_iso())
        .await
        .map_err(|e| e.to_string())?;
    let company = match out.company_id {
        Some(id) => ceevee_search::companies::get(&db, id)
            .await
            .ok()
            .map(|c| company_line(c, None)),
        None => None,
    };
    Ok(BoardResult {
        message: out.message,
        method: out.plan.method.as_str().into(),
        name: out.plan.name,
        steps: out.plan.steps,
        open_url: out.plan.open_url,
        extension_too: out.plan.extension_too,
        company,
    })
}

/// Sites followed by email alert or browser capture.
#[tauri::command]
#[specta::specta]
pub async fn list_job_boards(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<FollowedBoard>, String> {
    Ok(ceevee_search::boards::followed(&db)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|f| FollowedBoard {
            domain: f.domain,
            name: f.name,
            method: f.method.as_str().into(),
        })
        .collect())
}

/// Stop following a site. Jobs already found stay.
#[tauri::command]
#[specta::specta]
pub async fn remove_job_board(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    domain: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::boards::stop_following(&db, &domain)
        .await
        .map_err(|e| e.to_string())
}

/// Stop watching a company. Jobs already found stay.
#[tauri::command]
#[specta::specta]
pub async fn unwatch_company(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::companies::unwatch(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// Whether the built-in list of well-known company boards is searched too. Off by default.
#[tauri::command]
#[specta::specta]
pub async fn get_starter_feed(db: tauri::State<'_, ceevee_db::Db>) -> Result<bool, String> {
    ceevee_search::starter::is_enabled(&db)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
#[specta::specta]
pub async fn set_starter_feed(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    on: bool,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::starter::set_enabled(&db, on)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, Type)]
pub struct CategoryLine {
    pub id: u32,
    pub name: String,
    pub titles: Vec<String>,
    pub keywords: Vec<String>,
    pub locations: Vec<String>,
    pub remote_ok: bool,
    pub avoid: Vec<String>,
    /// Lowest yearly pay in dollars; 0 for no floor.
    pub min_pay: u32,
    /// Only remote jobs.
    pub remote_only: bool,
    pub active: bool,
}

fn category_line(c: ceevee_search::categories::Category) -> CategoryLine {
    CategoryLine {
        id: c.id as u32,
        name: c.name,
        titles: c.criteria.titles,
        keywords: c.criteria.keywords,
        locations: c.criteria.locations,
        remote_ok: c.criteria.remote_ok,
        avoid: c.criteria.avoid,
        min_pay: c.criteria.min_pay,
        remote_only: c.criteria.remote_only,
        active: c.active,
    }
}

/// The kinds of job you are looking for, highest priority first.
#[tauri::command]
#[specta::specta]
pub async fn list_categories(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<CategoryLine>, String> {
    let all = ceevee_search::categories::list(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(all.into_iter().map(category_line).collect())
}

/// Add a kind of job to look for. The id in `line` is ignored.
#[tauri::command]
#[specta::specta]
pub async fn create_category(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    line: CategoryLine,
) -> Result<CategoryLine, String> {
    crate::license_cmd::require_write(&lic).await?;
    let criteria = ceevee_search::categories::Criteria {
        titles: line.titles,
        keywords: line.keywords,
        locations: line.locations,
        remote_ok: line.remote_ok,
        avoid: line.avoid,
        min_pay: line.min_pay,
        remote_only: line.remote_only,
    };
    let c = ceevee_search::categories::create(&db, &line.name, &criteria)
        .await
        .map_err(|e| e.to_string())?;
    Ok(category_line(c))
}

/// Change a job type's name and rules.
#[tauri::command]
#[specta::specta]
pub async fn update_category(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    line: CategoryLine,
) -> Result<CategoryLine, String> {
    crate::license_cmd::require_write(&lic).await?;
    let criteria = ceevee_search::categories::Criteria {
        titles: line.titles,
        keywords: line.keywords,
        locations: line.locations,
        remote_ok: line.remote_ok,
        avoid: line.avoid,
        min_pay: line.min_pay,
        remote_only: line.remote_only,
    };
    let c = ceevee_search::categories::update(&db, i64::from(line.id), &line.name, &criteria)
        .await
        .map_err(|e| e.to_string())?;
    Ok(category_line(c))
}

/// Remove a job type. The jobs already found stay.
#[tauri::command]
#[specta::specta]
pub async fn delete_category(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::categories::delete(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// Turn a category on or off. Off categories are not used to score jobs.
#[tauri::command]
#[specta::specta]
pub async fn set_category_active(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    active: bool,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_search::categories::set_active(&db, i64::from(id), active)
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ProfileChange {
    /// The change itself, to hand back to `apply_profile_changes` if accepted.
    pub change: String,
    /// What it does, in one sentence.
    pub text: String,
}

/// Read resume text with the local model and list what it would change in your profile. Nothing is
/// saved until you accept.
#[tauri::command]
#[specta::specta]
pub async fn preview_resume_import(
    app: tauri::AppHandle,
    engine: tauri::State<'_, std::sync::Arc<crate::models::Engine>>,
    db: tauri::State<'_, ceevee_db::Db>,
    text: String,
) -> Result<Vec<ProfileChange>, String> {
    if text.trim().is_empty() {
        return Err("Paste the text of your resume first.".into());
    }
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    let out: ceevee_ai::task::TaskOutput<ceevee_profile::ResumeDraft> = ceevee_ai::task::run(
        &worker,
        &ceevee_ai::task::IMPORT_RESUME,
        &[("resume", text.as_str())],
        ceevee_ai::Priority::Interactive,
    )
    .await
    .map_err(|e| {
        // The full reason goes to the log; the screen gets a plain sentence.
        tracing::error!("resume import failed ({} characters of text): {e}", text.chars().count());
        let s = e.to_string();
        if s.contains("download the model") || s.contains("isn't installed") {
            s
        } else {
            "CeeVee could not finish reading that resume. Nothing was changed. Try again, or paste the text instead.".to_string()
        }
    })?;
    let plan = ceevee_profile::plan_import(&db, &out.value)
        .await
        .map_err(|e| e.to_string())?;
    plan.iter()
        .map(|c| {
            Ok(ProfileChange {
                change: serde_json::to_string(c).map_err(|e| e.to_string())?,
                text: ceevee_profile::describe(c),
            })
        })
        .collect()
}

/// Read the text out of a resume file (PDF, Word, text or Markdown) so it can be imported. Nothing
/// is stored and nothing leaves this computer.
#[tauri::command]
#[specta::specta]
pub async fn read_resume_file(name: String, bytes: Vec<u8>) -> Result<String, String> {
    tokio::task::spawn_blocking(move || ceevee_profile::extract::text_from_file(&name, &bytes))
        .await
        .map_err(|_| "CeeVee could not read that file.".to_string())?
}

/// Write the profile into the base resume in Documents: a new one the first time, a new version
/// after that. Returns the document's id.
#[tauri::command]
#[specta::specta]
pub async fn save_base_resume(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<u32, String> {
    crate::license_cmd::require_write(&lic).await?;
    let resume = ceevee_profile::resume_json::profile_resume(&db)
        .await
        .map_err(|e| e.to_string())?;
    let content = serde_json::to_string_pretty(&resume).map_err(|e| e.to_string())?;
    let existing =
        ceevee_docs::store::list(&db, Some(ceevee_docs::store::DocKind::BaseResume), None)
            .await
            .map_err(|e| e.to_string())?
            .into_iter()
            .next();
    let id = match existing {
        Some(d) => {
            ceevee_docs::store::add_version(&db, d.id, &content, "profile_import", None)
                .await
                .map_err(|e| e.to_string())?;
            d.id
        }
        None => ceevee_docs::store::create(
            &db,
            ceevee_docs::store::DocKind::BaseResume,
            "Base resume",
            None,
            None,
            &content,
            "profile_import",
        )
        .await
        .map_err(|e| e.to_string())?,
    };
    Ok(id as u32)
}

/// Save the changes you accepted. Returns how many were applied.
#[tauri::command]
#[specta::specta]
pub async fn apply_profile_changes(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    changes: Vec<String>,
) -> Result<u32, String> {
    crate::license_cmd::require_write(&lic).await?;
    let mut n = 0;
    for raw in changes {
        let c: ceevee_profile::Change =
            serde_json::from_str(&raw).map_err(|e| format!("Could not read a change: {e}"))?;
        ceevee_profile::repo::apply(&db, &c)
            .await
            .map_err(|e| e.to_string())?;
        n += 1;
    }
    Ok(n)
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SearchResult {
    pub boards_ok: u32,
    pub new: u32,
    pub duplicates: u32,
    /// Jobs left out because they fit none of your job types.
    pub filtered: u32,
    pub failures: Vec<String>,
}

/// Read every watched board once and store what is new.
#[tauri::command]
#[specta::specta]
pub async fn run_search(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<SearchResult, String> {
    crate::license_cmd::require_write(&lic).await?;
    if !ceevee_search::starter::has_criteria(&db)
        .await
        .map_err(|e| e.to_string())?
    {
        return Err(
            "Add a job type first. CeeVee only keeps jobs that fit one. Tell it in chat what kind of job you want, or pick one of its suggestions."
                .into(),
        );
    }
    let fetcher = crate::jobsite_cmd::fetcher_with_tokens()
        .await
        .map_err(|e| e.to_string())?;
    let now = ceevee_search::sources::now_iso();
    let s = ceevee_search::starter::run_all(&db, &fetcher, &now)
        .await
        .map_err(|e| e.to_string())?;
    Ok(SearchResult {
        boards_ok: s.boards_ok,
        new: s.new,
        duplicates: s.duplicates,
        filtered: s.filtered,
        failures: s.failures,
    })
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ProposalLine {
    pub id: u32,
    /// What CeeVee wants to do, from the tool's name, such as `apply.submit`.
    pub action: String,
    /// CeeVee's reason, in its own words.
    pub reason: String,
    pub created_at: String,
}

/// Everything waiting for your approval, oldest first.
#[tauri::command]
#[specta::specta]
pub async fn list_proposals(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<ProposalLine>, String> {
    let pending = ceevee_agent::approvals::pending(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(pending
        .into_iter()
        .map(|p| {
            let text = |k: &str| p.payload.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            let action = if p.kind == "mail_status" || p.kind == ceevee_mcp::PROPOSAL_KIND {
                format!("Mark application as {}", text("to").unwrap_or_default())
            } else if p.kind == ceevee_mcp::KIND_ADD_JOB {
                format!("Add the job at {}", text("url").unwrap_or_default())
            } else if p.kind == ceevee_mcp::KIND_RUN_SEARCH {
                "Search for new jobs".to_owned()
            } else if p.kind == ceevee_mcp::KIND_APPLICATION_PLAN {
                "Update an application's dates or stars".to_owned()
            } else if p.kind == ceevee_mcp::KIND_PROFILE_CHANGE {
                let n = p.payload["changes"].as_array().map_or(0, Vec::len);
                format!(
                    "Change your profile ({n} {})",
                    if n == 1 { "change" } else { "changes" }
                )
            } else if p.kind == ceevee_mcp::KIND_WATCH_COMPANY {
                format!("Watch {}", text("name").unwrap_or_default())
            } else if p.kind == ceevee_mcp::KIND_ADD_APPLICATION {
                format!(
                    "Track an application: {} at {}",
                    text("title").unwrap_or_default(),
                    text("company").unwrap_or_default()
                )
            } else if p.kind == ceevee_mcp::KIND_APPLICATION_TITLE {
                format!(
                    "Change an application's job title to {}",
                    text("title").unwrap_or_default()
                )
            } else if p.kind == ceevee_mcp::KIND_DISMISS_JOB_TYPE {
                format!(
                    "Stop suggesting the job type {}",
                    text("title").unwrap_or_default()
                )
            } else if p.kind == ceevee_mcp::KIND_DISMISS_JOBS {
                let n = p.payload["job_ids"].as_array().map_or(0, Vec::len);
                format!("Hide {n} {}", if n == 1 { "job" } else { "jobs" })
            } else if p.kind == ceevee_mcp::KIND_MOVE_TO_NETWORK {
                "Move a search firm entry from Applications to Network".to_string()
            } else if p.kind == ceevee_mcp::KIND_KEEP_FOUND_JOBS {
                "Keep all the jobs CeeVee found in your mail".to_string()
            } else if p.kind == ceevee_mcp::KIND_IMPORT_JOBS {
                let n = p.payload["jobs"].as_u64().unwrap_or(0);
                format!(
                    "Import {n} {} from a list",
                    if n == 1 { "job" } else { "jobs" }
                )
            } else {
                text("tool").unwrap_or(p.kind.clone())
            };
            ProposalLine {
                id: p.id as u32,
                action,
                reason: text("reason").unwrap_or_default(),
                created_at: p.created_at,
            }
        })
        .collect())
}

/// Skip a proposal. Approving needs the tools that carry the action out, which come later.
#[tauri::command]
#[specta::specta]
pub async fn skip_proposal(db: tauri::State<'_, ceevee_db::Db>, id: u32) -> Result<(), String> {
    ceevee_agent::approvals::reject(&db, i64::from(id))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Approve a waiting proposal and carry it out once.
#[tauri::command]
#[specta::specta]
pub async fn approve_proposal(
    app: tauri::AppHandle,
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    registry: tauri::State<'_, ceevee_agent::tools::Registry>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let p = ceevee_agent::approvals::get(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    if p.kind == "mail_status" {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        return ceevee_mail::status::apply_proposal(&db, &p.payload, &now)
            .await
            .map_err(|e| e.to_string());
    }
    if p.kind == ceevee_mcp::KIND_WATCH_COMPANY {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        let name = p.payload["name"].as_str().unwrap_or_default().to_owned();
        let link = p.payload["link"].as_str().map(str::to_owned);
        return add_company(lic, db, name, link).await.map(|_| ());
    }
    if p.kind == ceevee_mcp::KIND_ADD_APPLICATION
        || p.kind == ceevee_mcp::KIND_APPLICATION_TITLE
        || p.kind == ceevee_mcp::KIND_DISMISS_JOBS
        || p.kind == ceevee_mcp::KIND_KEEP_FOUND_JOBS
        || p.kind == ceevee_mcp::KIND_MOVE_TO_NETWORK
        || p.kind == ceevee_mcp::KIND_DISMISS_JOB_TYPE
    {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        let now = ceevee_search::sources::now_iso();
        let done = match p.kind.as_str() {
            ceevee_mcp::KIND_ADD_APPLICATION => {
                ceevee_mcp::apply_add_application_proposal(&db, &p.payload, &now).await
            }
            ceevee_mcp::KIND_APPLICATION_TITLE => {
                ceevee_mcp::apply_title_proposal(&db, &p.payload).await
            }
            ceevee_mcp::KIND_MOVE_TO_NETWORK => {
                ceevee_mcp::apply_move_to_network_proposal(&db, &p.payload).await
            }
            ceevee_mcp::KIND_KEEP_FOUND_JOBS => ceevee_mcp::apply_keep_found_jobs_proposal(&db)
                .await
                .map(|_| ()),
            ceevee_mcp::KIND_DISMISS_JOB_TYPE => {
                ceevee_mcp::apply_dismiss_job_type_proposal(&db, &p.payload).await
            }
            _ => ceevee_mcp::apply_dismiss_jobs_proposal(&db, &p.payload).await,
        };
        return done.map_err(|e| e.to_string());
    }
    if p.kind == ceevee_mcp::KIND_IMPORT_JOBS {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        let csv = p.payload["csv"].as_str().unwrap_or_default().to_owned();
        return crate::sheet_cmd::import_text(&app, &csv).await.map(|_| ());
    }
    if p.kind == ceevee_mcp::KIND_ADD_JOB || p.kind == ceevee_mcp::KIND_RUN_SEARCH {
        // A request from an outside AI app, carried out here once the person approves it.
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        if p.kind == ceevee_mcp::KIND_ADD_JOB {
            let url = p.payload["url"].as_str().unwrap_or_default().to_owned();
            return crate::add_job::add_from_link(&app, &db, &url).await;
        }
        return run_search(lic, db).await.map(|_| ());
    }
    if p.kind == ceevee_mcp::KIND_APPLICATION_PLAN {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        return ceevee_mcp::apply_plan_proposal(&db, &p.payload)
            .await
            .map_err(|e| e.to_string());
    }
    if p.kind == ceevee_mcp::KIND_PROFILE_CHANGE {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        return ceevee_mcp::apply_profile_proposal(&db, &p.payload)
            .await
            .map_err(|e| e.to_string());
    }
    if p.kind == ceevee_mcp::PROPOSAL_KIND {
        let p = ceevee_agent::approvals::approve_only(&db, i64::from(id))
            .await
            .map_err(|e| e.to_string())?;
        let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        return ceevee_mcp::apply_proposal(&db, &p.payload, &now)
            .await
            .map_err(|e| e.to_string());
    }
    ceevee_agent::approvals::approve_and_run(&db, &registry, i64::from(id))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct DocLine {
    pub id: u32,
    /// `base_resume`, `resume_variant`, `tailored_resume`, `cover_letter` or `email`.
    pub kind: String,
    pub title: String,
    /// True when the document was written for one job (it hangs off that job's application).
    pub for_job: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct DocView {
    pub id: u32,
    pub kind: String,
    pub title: String,
    /// Resume JSON or letter Markdown.
    pub content: String,
    pub versions: u32,
}

fn doc_kind(s: &str) -> Result<ceevee_docs::store::DocKind, String> {
    use ceevee_docs::store::DocKind;
    Ok(match s {
        "base_resume" => DocKind::BaseResume,
        "resume_variant" => DocKind::ResumeVariant,
        "tailored_resume" => DocKind::TailoredResume,
        "cover_letter" => DocKind::CoverLetter,
        "email" => DocKind::Email,
        other => return Err(format!("unknown document type \"{other}\"")),
    })
}

#[tauri::command]
#[specta::specta]
pub async fn list_documents(db: tauri::State<'_, ceevee_db::Db>) -> Result<Vec<DocLine>, String> {
    let docs = ceevee_docs::store::list(&db, None, None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(docs
        .into_iter()
        .map(|d| DocLine {
            id: d.id as u32,
            kind: d.kind.as_str().to_owned(),
            title: d.title,
            for_job: d.application_id.is_some(),
        })
        .collect())
}

async fn view(db: &ceevee_db::Db, id: i64) -> Result<DocView, String> {
    let d = ceevee_docs::store::get(db, id)
        .await
        .map_err(|e| e.to_string())?;
    let cur = ceevee_docs::store::current(db, id)
        .await
        .map_err(|e| e.to_string())?;
    let versions = ceevee_docs::store::versions(db, id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(DocView {
        id: d.id as u32,
        kind: d.kind.as_str().to_owned(),
        title: d.title,
        content: cur.content,
        versions: versions.len() as u32,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn get_document(db: tauri::State<'_, ceevee_db::Db>, id: u32) -> Result<DocView, String> {
    view(&db, i64::from(id)).await
}

/// Make a new document. Resumes must be valid JSON.
#[tauri::command]
#[specta::specta]
pub async fn create_document(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    kind: String,
    title: String,
    content: String,
) -> Result<u32, String> {
    crate::license_cmd::require_write(&lic).await?;
    let kind = doc_kind(&kind)?;
    if title.trim().is_empty() {
        return Err("Give the document a title.".into());
    }
    check_content(kind, &content)?;
    let id = ceevee_docs::store::create(&db, kind, title.trim(), None, None, &content, "created")
        .await
        .map_err(|e| e.to_string())?;
    Ok(id as u32)
}

fn check_content(kind: ceevee_docs::store::DocKind, content: &str) -> Result<(), String> {
    use ceevee_docs::store::DocKind;
    if matches!(
        kind,
        DocKind::BaseResume | DocKind::ResumeVariant | DocKind::TailoredResume
    ) {
        serde_json::from_str::<serde_json::Value>(content)
            .map_err(|e| format!("A resume has to be valid JSON: {e}"))?;
    }
    Ok(())
}

/// Save your edit as a new version. Nothing changes if the text is the same.
#[tauri::command]
#[specta::specta]
pub async fn save_document(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    content: String,
) -> Result<DocView, String> {
    crate::license_cmd::require_write(&lic).await?;
    let d = ceevee_docs::store::get(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    check_content(d.kind, &content)?;
    ceevee_docs::store::add_version(&db, i64::from(id), &content, "edited by you", None)
        .await
        .map_err(|e| e.to_string())?;
    view(&db, i64::from(id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn undo_document(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<DocView, String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_docs::store::undo(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    view(&db, i64::from(id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn redo_document(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<DocView, String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_docs::store::redo(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    view(&db, i64::from(id)).await
}

/// The outcome of asking the assistant to change a document.
#[derive(Debug, Clone, serde::Serialize, specta::Type)]
pub struct ChatEdit {
    /// True when the change was saved as a new version.
    pub applied: bool,
    /// Names or numbers in the change that were in neither the document nor your request. When
    /// there are any, nothing is saved and you decide what to do.
    pub flagged: Vec<String>,
    /// The proposed text, so it can be shown when it was held back.
    pub proposed: String,
    pub doc: DocView,
}

/// Ask the assistant to change a document. The change becomes a new version, so undo works.
#[tauri::command]
#[specta::specta]
pub async fn chat_edit_document(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    app: tauri::AppHandle,
    db: tauri::State<'_, ceevee_db::Db>,
    engine: tauri::State<'_, std::sync::Arc<crate::models::Engine>>,
    id: u32,
    instruction: String,
    accept_flagged: bool,
) -> Result<ChatEdit, String> {
    crate::license_cmd::require_write(&lic).await?;
    use ceevee_docs::chat;
    let d = ceevee_docs::store::get(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let cur = ceevee_docs::store::current(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let prompt = chat::edit_prompt(d.kind, &cur.content, &instruction);
    let raw = crate::models::generate(&app, &engine, prompt).await?;
    let proposed = chat::clean_reply(&raw);
    if proposed.is_empty() {
        return Err("The assistant did not return a document.".into());
    }
    check_content(d.kind, &proposed)?;
    let flagged: Vec<String> = chat::check_edit(&cur.content, &instruction, &proposed)
        .into_iter()
        .map(|f| f.text)
        .collect();
    let applied = flagged.is_empty() || accept_flagged;
    if applied {
        let cause = format!("chat: {}", instruction.chars().take(80).collect::<String>());
        ceevee_docs::store::add_version(&db, i64::from(id), &proposed, &cause, Some("local model"))
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(ChatEdit {
        applied,
        flagged,
        proposed,
        doc: view(&db, i64::from(id)).await?,
    })
}

type Render =
    fn(ceevee_docs::DocKind, &str, ceevee_docs::render::Paper) -> ceevee_core::Result<Vec<u8>>;

/// The paper to print on.
pub(crate) fn paper(a4: bool) -> ceevee_docs::render::Paper {
    if a4 {
        ceevee_docs::render::Paper::A4
    } else {
        ceevee_docs::render::Paper::UsLetter
    }
}

/// Write a file to the Documents folder, under "CeeVee", named after `title`.
pub(crate) fn save_to_documents(
    app: &tauri::AppHandle,
    title: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<String, String> {
    use tauri::Manager;
    let dir = app
        .path()
        .document_dir()
        .map_err(|e| e.to_string())?
        .join("CeeVee");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = ceevee_docs::export::file_stem(title);
    let path = dir.join(format!("{name}.{extension}"));
    std::fs::write(&path, bytes).map_err(|e| {
        format!(
            "Couldn't save {}. If it is open in another app, close it there and try again. ({e})",
            path.display()
        )
    })?;
    Ok(path.display().to_string())
}

/// Write the current version of a document to the Documents folder, under "CeeVee".
async fn export_document(
    app: &tauri::AppHandle,
    db: &ceevee_db::Db,
    id: u32,
    a4: bool,
    extension: &str,
    render: Render,
) -> Result<String, String> {
    let d = ceevee_docs::store::get(db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let cur = ceevee_docs::store::current(db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let paper = paper(a4);
    let title = d.title;
    let bytes = tauri::async_runtime::spawn_blocking(move || render(d.kind, &cur.content, paper))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    save_to_documents(app, &title, extension, &bytes)
}

/// Save the current version of a document as a PDF in your Documents folder, under "CeeVee".
/// Returns the full path of the file.
#[tauri::command]
#[specta::specta]
pub async fn export_document_pdf(
    app: tauri::AppHandle,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    a4: bool,
) -> Result<String, String> {
    export_document(&app, &db, id, a4, "pdf", ceevee_docs::export::pdf_for).await
}

/// Save the current version of a document as a Word file, in the same place as the PDFs.
#[tauri::command]
#[specta::specta]
pub async fn export_document_docx(
    app: tauri::AppHandle,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    a4: bool,
) -> Result<String, String> {
    export_document(&app, &db, id, a4, "docx", ceevee_docs::export::docx_for).await
}

/// A cover letter or tailored resume written for one job, not saved yet.
#[derive(Debug, Clone, Serialize, Type)]
pub struct JobDraft {
    /// `cover_letter` or `tailored_resume`.
    pub kind: String,
    /// Letter Markdown or resume JSON.
    pub content: String,
    /// Things the draft says that your profile and the posting do not. Review these before saving.
    pub flagged: Vec<String>,
    /// For a tailored resume: the base resume's text, one line per item. Empty for a letter.
    pub before: String,
    /// For a tailored resume: the draft's text in the same form, to compare with `before`.
    pub after: String,
}

async fn posting_text(db: &ceevee_db::Db, id: i64) -> Result<(String, String), String> {
    let p = ceevee_search::postings::get(db, id)
        .await
        .map_err(|e| e.to_string())?;
    let company = match p.company_id {
        Some(c) => ceevee_search::companies::get(db, c)
            .await
            .ok()
            .map(|c| c.name),
        None => None,
    };
    let mut text = format!("{}\n", p.title);
    if let Some(c) = &company {
        text.push_str(&format!("Company: {c}\n"));
    }
    if let Some(l) = &p.location {
        text.push_str(&format!("Location: {l}\n"));
    }
    if let Some(b) = &p.body {
        text.push_str(b);
    }
    let name = match company {
        Some(c) => format!("{} at {c}", p.title),
        None => p.title,
    };
    Ok((text, name))
}

/// Write a cover letter or tailored resume for a job with the local model. Nothing is saved until
/// you call `save_job_draft`.
#[tauri::command]
#[specta::specta]
pub async fn draft_for_job(
    app: tauri::AppHandle,
    engine: tauri::State<'_, std::sync::Arc<crate::models::Engine>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    kind: String,
    instructions: String,
) -> Result<JobDraft, String> {
    let (posting, _) = posting_text(&db, i64::from(id)).await?;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    let mut before = String::new();
    let draft = match kind.as_str() {
        "cover_letter" => {
            let profile = ceevee_mail::reply::profile_text(&db)
                .await
                .map_err(|e| e.to_string())?;
            ceevee_docs::draft::draft_cover_letter(&worker, &profile, &posting, &instructions).await
        }
        "tailored_resume" => {
            let base =
                ceevee_docs::store::list(&db, Some(ceevee_docs::store::DocKind::BaseResume), None)
                    .await
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .next()
                    .ok_or("Add a base resume in Documents first.")?;
            let cur = ceevee_docs::store::current(&db, base.id)
                .await
                .map_err(|e| e.to_string())?;
            let json: serde_json::Value = serde_json::from_str(&cur.content)
                .map_err(|e| format!("Your base resume is not valid JSON: {e}"))?;
            before = ceevee_docs::fact_guard::text_of(&json);
            ceevee_docs::draft::draft_tailored_resume(&worker, &json, &posting, &instructions).await
        }
        other => return Err(format!("Cannot draft a \"{other}\".")),
    }
    .map_err(|e| e.to_string())?;
    let after = serde_json::from_str::<serde_json::Value>(&draft.content)
        .map(|v| ceevee_docs::fact_guard::text_of(&v))
        .unwrap_or_default();
    let after = if before.is_empty() {
        String::new()
    } else {
        after
    };
    Ok(JobDraft {
        kind,
        content: draft.content,
        flagged: draft.flags.iter().map(|f| f.text.clone()).collect(),
        before,
        after,
    })
}

/// One skill or tool a posting asks for.
#[derive(Debug, Clone, Serialize, Type)]
pub struct GapTerm {
    pub term: String,
    /// `shown` (on the resume), `profile` (in your profile, not on the resume) or `missing`.
    pub status: String,
}

/// What the resume check found for one job.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ResumeGap {
    /// The resume that was checked; empty when there is none yet.
    pub resume: String,
    pub terms: Vec<GapTerm>,
}

/// Which skills a posting asks for, and whether the resume that would be sent already shows each.
#[tauri::command]
#[specta::specta]
pub async fn resume_gap(db: tauri::State<'_, ceevee_db::Db>, id: u32) -> Result<ResumeGap, String> {
    let (posting, _) = posting_text(&db, i64::from(id)).await?;
    let Some((title, content)) = ceevee_agent::apply_prep::resume_for(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(ResumeGap {
            resume: String::new(),
            terms: Vec::new(),
        });
    };
    let resume_text = match serde_json::from_str::<serde_json::Value>(&content) {
        Ok(v) => ceevee_docs::fact_guard::text_of(&v),
        Err(_) => content,
    };
    let profile = ceevee_mail::reply::profile_text(&db)
        .await
        .map_err(|e| e.to_string())?;
    let skills = ceevee_profile::repo::list_skills(&db)
        .await
        .map_err(|e| e.to_string())?;
    let terms = ceevee_docs::gap::analyze(&posting, &resume_text, &profile, &skills)
        .into_iter()
        .map(|t| GapTerm {
            term: t.term,
            status: t.status.as_str().to_string(),
        })
        .collect();
    Ok(ResumeGap {
        resume: title,
        terms,
    })
}

/// A saved practice answer with its feedback.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PracticeNote {
    pub id: u32,
    pub question: String,
    pub answer: String,
    pub feedback: String,
}

/// Five likely interview questions for a job, from the posting and your profile, using the local
/// model.
#[tauri::command]
#[specta::specta]
pub async fn practice_questions(
    app: tauri::AppHandle,
    engine: tauri::State<'_, std::sync::Arc<crate::models::Engine>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<Vec<String>, String> {
    let (posting, _) = posting_text(&db, i64::from(id)).await?;
    let profile = ceevee_mail::reply::profile_text(&db)
        .await
        .map_err(|e| e.to_string())?;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    ceevee_docs::practice::questions(&worker, &profile, &posting)
        .await
        .map_err(|e| e.to_string())
}

/// Coaching feedback on one practice answer. Nothing is saved.
#[tauri::command]
#[specta::specta]
pub async fn practice_feedback(
    app: tauri::AppHandle,
    engine: tauri::State<'_, std::sync::Arc<crate::models::Engine>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    question: String,
    answer: String,
) -> Result<String, String> {
    let (posting, _) = posting_text(&db, i64::from(id)).await?;
    let profile = ceevee_mail::reply::profile_text(&db)
        .await
        .map_err(|e| e.to_string())?;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    ceevee_docs::practice::feedback(&worker, &question, &answer, &profile, &posting)
        .await
        .map_err(|e| e.to_string())
}

/// Keep an answered question and its feedback with the application for this job.
#[tauri::command]
#[specta::specta]
pub async fn practice_save(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    question: String,
    answer: String,
    feedback: String,
) -> Result<u32, String> {
    crate::license_cmd::require_write(&lic).await?;
    let application = track_posting(&db, i64::from(id)).await?;
    let note = ceevee_docs::practice::save_note(&db, application, &question, &answer, &feedback)
        .await
        .map_err(|e| e.to_string())?;
    Ok(note as u32)
}

/// The practice notes kept for a job's application, oldest first.
#[tauri::command]
#[specta::specta]
pub async fn practice_notes(
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<Vec<PracticeNote>, String> {
    let all = ceevee_search::tracking::list(&db, &ceevee_search::tracking::Filter::default())
        .await
        .map_err(|e| e.to_string())?;
    let Some(a) = all.iter().find(|a| a.posting_id == Some(i64::from(id))) else {
        return Ok(Vec::new());
    };
    let notes = ceevee_docs::practice::notes(&db, a.id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(notes
        .into_iter()
        .map(|n| PracticeNote {
            id: n.id as u32,
            question: n.question,
            answer: n.answer,
            feedback: n.feedback,
        })
        .collect())
}

/// Remove one practice note.
#[tauri::command]
#[specta::specta]
pub async fn practice_delete(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_docs::practice::delete_note(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// Save a draft you reviewed. The first one for a job is a new document; writing it again adds a
/// version to that document. Returns the document id.
#[tauri::command]
#[specta::specta]
pub async fn save_job_draft(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    kind: String,
    content: String,
) -> Result<u32, String> {
    crate::license_cmd::require_write(&lic).await?;
    let k = doc_kind(&kind)?;
    check_content(k, &content)?;
    let (_, name) = posting_text(&db, i64::from(id)).await?;
    // A draft belongs to the application for this job, so applying attaches it.
    let application = track_posting(&db, i64::from(id)).await?;
    let label = if kind == "cover_letter" {
        "Cover letter"
    } else {
        "Resume"
    };
    let doc = ceevee_docs::store::save_for_application(
        &db,
        k,
        &format!("{label}: {name}"),
        application,
        &content,
        "drafted",
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(doc as u32)
}

/// Show a file you saved in your computer's file manager. Only files, never programs, are shown.
#[tauri::command]
#[specta::specta]
pub fn show_in_folder(path: String) -> Result<(), String> {
    let p = std::path::PathBuf::from(&path);
    if !p.is_file() {
        return Err("That file is not there any more.".into());
    }
    tauri_plugin_opener::reveal_item_in_dir(&p).map_err(|e| e.to_string())
}

/// What happened when CeeVee filled in an application.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PrepareResult {
    pub message: String,
    pub filled: u32,
    /// Required questions CeeVee could not answer; you finish these in the browser.
    pub missing: Vec<String>,
    pub resume: Option<String>,
    /// Title of the cover letter attached, when one was saved for this job.
    pub cover_letter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationLine {
    pub id: u32,
    pub title: String,
    pub company: Option<String>,
    pub url: Option<String>,
    pub status: String,
    pub applied_at: Option<String>,
    /// When the interview is, as `YYYY-MM-DDTHH:MM` from the invitation; empty when none is known.
    pub interview_at: String,
    /// A date (`YYYY-MM-DD`) to act by, or empty.
    pub deadline: String,
    /// A date (`YYYY-MM-DD`) to follow up on, or empty.
    pub follow_up_on: String,
    /// How excited you are, 1 to 5 stars; 0 when not set.
    pub excitement: u32,
    /// Where it came from: `email` when CeeVee found it in your mail, otherwise `manual`.
    pub origin: String,
    /// `pending` while a job found in email waits for you to keep or remove it, else `confirmed`.
    pub review: String,
    /// When anything last happened to it (a status change or an email), as an ISO-8601 time.
    pub last_activity: String,
}

async fn application_line(
    db: &ceevee_db::Db,
    a: ceevee_search::tracking::Application,
) -> ApplicationLine {
    let posting = match a.posting_id {
        Some(p) => ceevee_search::postings::get(db, p).await.ok(),
        None => None,
    };
    let company = match a.company_id.or(posting.as_ref().and_then(|p| p.company_id)) {
        Some(c) => ceevee_search::companies::get(db, c)
            .await
            .ok()
            .map(|c| c.name),
        None => None,
    };
    let (origin, review, last_activity) =
        ceevee_search::tracking::provenance(db, a.id, &a.created_at).await;
    ApplicationLine {
        id: a.id as u32,
        title: posting
            .as_ref()
            .map_or_else(|| "Application".to_string(), |p| p.title.clone()),
        company,
        url: posting.map(|p| p.url),
        status: a.status.as_str().to_string(),
        applied_at: a.applied_at,
        interview_at: a.next_interview_at.unwrap_or_default(),
        deadline: a.deadline.unwrap_or_default(),
        follow_up_on: a.follow_up_on.unwrap_or_default(),
        excitement: a.excitement.map_or(0, |n| n as u32),
        origin,
        review,
        last_activity,
    }
}

/// One step in an application's status history.
#[derive(Debug, Clone, Serialize, Type)]
pub struct StatusStep {
    pub from: Option<String>,
    pub to: String,
    /// `manual`, `email`, `autofill` or `agent`.
    pub cause: String,
    pub at: String,
}

/// An email linked to an application.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationEmail {
    pub subject: String,
    pub from: String,
    pub received_at: Option<String>,
    pub summary: Option<String>,
    pub excerpt: String,
    /// The whole message.
    pub body: String,
    /// `in` for mail you received, `out` for mail you sent.
    pub direction: String,
    /// Opens the conversation in Gmail; none for other mail providers.
    pub open_url: Option<String>,
}

/// A web address that belongs to an application.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationLink {
    pub label: String,
    pub url: String,
}

/// A document written for an application.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationDoc {
    pub id: u32,
    /// `resume`, `tailored_resume`, `cover_letter` or similar.
    pub kind: String,
    pub title: String,
}

/// Everything behind an application card: its status history and the emails linked to it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationDetail {
    pub created_at: String,
    pub history: Vec<StatusStep>,
    /// Oldest first.
    pub emails: Vec<ApplicationEmail>,
    /// The posting and every application form CeeVee opened or filled.
    pub links: Vec<ApplicationLink>,
    /// Resumes, letters and other documents written for it, newest first.
    pub documents: Vec<ApplicationDoc>,
}

#[tauri::command]
#[specta::specta]
pub async fn application_detail(
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<ApplicationDetail, String> {
    let id = i64::from(id);
    let app = ceevee_search::tracking::get(&db, id)
        .await
        .map_err(|e| e.to_string())?;
    let history = ceevee_search::tracking::history(&db, id)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|h| StatusStep {
            from: h.from.map(|s| s.as_str().to_string()),
            to: h.to.as_str().to_string(),
            cause: h.cause,
            at: h.at,
        })
        .collect();
    let emails = ceevee_search::tracking::emails(&db, id)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|m| ApplicationEmail {
            subject: m.subject,
            from: m.from,
            received_at: m.received_at,
            summary: m.summary,
            excerpt: m.excerpt,
            body: m.body,
            direction: m.direction,
            open_url: m.open_url,
        })
        .collect();
    let mut links: Vec<ApplicationLink> = Vec::new();
    let mut add = |label: &str, url: &str| {
        if !url.is_empty() && !links.iter().any(|l| l.url == url) {
            links.push(ApplicationLink {
                label: label.to_string(),
                url: url.to_string(),
            });
        }
    };
    if let Some(p) = app.posting_id {
        if let Ok(p) = ceevee_search::postings::get(&db, p).await {
            add("Job posting", &p.url);
        }
    }
    for r in ceevee_search::record::list_for_application(&db, id)
        .await
        .map_err(|e| e.to_string())?
    {
        let label = if r.event == "submitted" {
            "Application submitted here"
        } else {
            "Application form"
        };
        add(label, &r.url);
    }
    let documents = ceevee_docs::store::list(&db, None, Some(id))
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|d| ApplicationDoc {
            id: d.id as u32,
            kind: d.kind.as_str().to_string(),
            title: d.title,
        })
        .collect();
    Ok(ApplicationDetail {
        created_at: app.created_at,
        history,
        emails,
        links,
        documents,
    })
}

/// Correct the job title of an application, for example one CeeVee read wrongly from an email.
#[tauri::command]
#[specta::specta]
pub async fn set_application_title(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    title: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let title = title.trim();
    if title.is_empty() {
        return Err("A job title cannot be empty.".into());
    }
    ceevee_search::tracking::set_title(&db, i64::from(id), title)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Every application you are tracking, in board order.
#[tauri::command]
#[specta::specta]
pub async fn list_applications(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<ApplicationLine>, String> {
    let all = ceevee_search::tracking::list(&db, &ceevee_search::tracking::Filter::default())
        .await
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for a in all {
        out.push(application_line(&db, a).await);
    }
    Ok(out)
}

/// Add an application by hand: a job you applied to outside CeeVee.
#[tauri::command]
#[specta::specta]
pub async fn add_application(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    company: String,
    title: String,
    status: String,
    url: Option<String>,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let status = ceevee_search::tracking::Status::parse(&status).map_err(|e| e.to_string())?;
    ceevee_search::tracking::add_manual_with(
        &db,
        &company,
        &title,
        status,
        &ceevee_search::sources::now_iso(),
        url.as_deref(),
        None,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// What an application import did.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ApplicationsImport {
    pub added: u32,
    /// Already tracked, so left alone.
    pub existing: u32,
    /// Rows with no company or no job title.
    pub skipped: u32,
}

/// A calendar file (.ics) for an application's interview, with a reminder an hour before.
#[tauri::command]
#[specta::specta]
pub async fn interview_calendar_file(
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<String, String> {
    let app = ceevee_search::tracking::get(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())?;
    let at = app
        .next_interview_at
        .clone()
        .ok_or("No interview time is known for this application.")?;
    let line = application_line(&db, app).await;
    ceevee_search::interview::calendar_file(
        i64::from(id),
        &line.title,
        line.company.as_deref(),
        &at,
        line.url.as_deref(),
    )
    .ok_or_else(|| "The interview time could not be read.".to_string())
}

/// Bring in a list of applications from a CSV: Simplify's tracker export, a spreadsheet or any
/// job tracker. Nothing already tracked is changed.
#[tauri::command]
#[specta::specta]
pub async fn import_applications(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    text: String,
) -> Result<ApplicationsImport, String> {
    crate::license_cmd::require_write(&lic).await?;
    let rows = ceevee_search::tracker_import::parse_csv(&text).map_err(|e| e.to_string())?;
    let s = ceevee_search::tracker_import::import(&db, &rows, &ceevee_search::sources::now_iso())
        .await
        .map_err(|e| e.to_string())?;
    Ok(ApplicationsImport {
        added: s.added as u32,
        existing: s.existing as u32,
        skipped: s.skipped as u32,
    })
}

/// Set an application's deadline, follow-up date and excitement. Dates are `YYYY-MM-DD`; an
/// empty date or an excitement of 0 clears that field.
#[tauri::command]
#[specta::specta]
pub async fn set_application_plan(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    deadline: String,
    follow_up_on: String,
    excitement: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let plan = ceevee_search::tracking::Plan {
        deadline: Some(deadline),
        follow_up_on: Some(follow_up_on),
        excitement: (excitement > 0).then_some(i64::from(excitement)),
    };
    ceevee_search::tracking::set_plan(&db, i64::from(id), &plan)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Every application as CSV text for a spreadsheet or another tracker. It imports back into
/// CeeVee without losing a row.
#[tauri::command]
#[specta::specta]
pub async fn export_applications_csv(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<String, String> {
    ceevee_search::tracker_export::export_csv(&db)
        .await
        .map_err(|e| e.to_string())
}

/// Move an application to a new status, for example after you submit it.
#[tauri::command]
#[specta::specta]
pub async fn set_application_status(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    status: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let to = ceevee_search::tracking::Status::parse(&status).map_err(|e| e.to_string())?;
    ceevee_search::tracking::set_status(
        &db,
        i64::from(id),
        to,
        ceevee_search::tracking::Cause::Manual,
        &ceevee_search::sources::now_iso(),
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// Start tracking a posting as a draft application, unless it is tracked already.
pub(crate) async fn track_posting(db: &ceevee_db::Db, posting_id: i64) -> Result<i64, String> {
    let all = ceevee_search::tracking::list(db, &ceevee_search::tracking::Filter::default())
        .await
        .map_err(|e| e.to_string())?;
    if let Some(a) = all.iter().find(|a| a.posting_id == Some(posting_id)) {
        return Ok(a.id);
    }
    let posting = ceevee_search::postings::get(db, posting_id)
        .await
        .map_err(|e| e.to_string())?;
    ceevee_search::tracking::create(
        db,
        &ceevee_search::tracking::NewApplication {
            posting_id: Some(posting_id),
            company_id: posting.company_id,
            category_id: None,
        },
        &ceevee_search::sources::now_iso(),
    )
    .await
    .map(|a| a.id)
    .map_err(|e| e.to_string())
}

/// Open a posting in your browser and fill in its application form. You review and submit.
#[tauri::command]
#[specta::specta]
pub async fn prepare_application(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    registry: tauri::State<'_, ceevee_agent::tools::Registry>,
    id: u32,
) -> Result<PrepareResult, String> {
    crate::license_cmd::require_write(&lic).await?;
    track_posting(&db, i64::from(id)).await?;
    let v = registry
        .call(crate::apply_tool::ACTION, serde_json::json!({ "id": id }))
        .await
        .map_err(|e| e.to_string())?;
    let list = |k: &str| {
        v.get(k)
            .and_then(|x| x.as_array())
            .cloned()
            .unwrap_or_default()
    };
    Ok(PrepareResult {
        message: v["message"].as_str().unwrap_or_default().to_string(),
        filled: list("filled").len() as u32,
        missing: list("missing_required")
            .iter()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect(),
        resume: v["resume"].as_str().map(str::to_string),
        cover_letter: v["cover_letter"].as_str().map(str::to_string),
    })
}

/// One person in the Network list.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PersonLine {
    pub id: u32,
    pub name: String,
    /// Where they work, or empty.
    pub company: String,
    pub title: String,
    pub email: String,
    /// `close`, `warm` or `weak`.
    pub tier: String,
    /// The date you last were in touch, or empty.
    pub last_contacted: String,
    /// A headhunter or recruiter at a placement firm.
    pub recruiter: bool,
}

/// What an import of contacts did.
#[derive(Debug, Clone, Serialize, Type)]
pub struct PeopleImport {
    pub added: u32,
    pub matched: u32,
    pub skipped: u32,
}

/// The people you know, closest first. `query` searches names, companies and notes; `tier` is
/// `close`, `warm`, `weak` or empty for everyone.
#[tauri::command]
#[specta::specta]
pub async fn list_people(
    db: tauri::State<'_, ceevee_db::Db>,
    query: String,
    tier: String,
) -> Result<Vec<PersonLine>, String> {
    let tier = match tier.as_str() {
        "" => None,
        t => Some(
            serde_json::from_value::<ceevee_network::people::Tier>(serde_json::Value::String(
                t.to_string(),
            ))
            .map_err(|_| "Unknown tier.".to_string())?,
        ),
    };
    let q = query.trim();
    let rows = ceevee_network::people::list(&db, (!q.is_empty()).then_some(q), tier)
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|p| PersonLine {
            id: p.id as u32,
            name: p.full_name,
            company: p.company.unwrap_or_default(),
            title: p.title.unwrap_or_default(),
            email: p.email.unwrap_or_default(),
            tier: p.tier.as_str().to_string(),
            last_contacted: p.last_contacted.unwrap_or_default(),
            recruiter: p.is_recruiter,
        })
        .collect())
}

/// Import contacts from a vCard (.vcf) or CSV file's text. Nothing already saved is overwritten.
#[tauri::command]
#[specta::specta]
pub async fn import_contacts(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    file_name: String,
    text: String,
) -> Result<PeopleImport, String> {
    crate::license_cmd::require_write(&lic).await?;
    let lower = file_name.to_lowercase();
    let people = if lower.ends_with(".vcf") || text.trim_start().starts_with("BEGIN:VCARD") {
        ceevee_network::import::parse_vcards(&text)
    } else {
        ceevee_network::import::parse_csv(&text).map_err(|e| e.to_string())?
    };
    let s = ceevee_network::import::save(&db, &people, "import")
        .await
        .map_err(|e| e.to_string())?;
    Ok(PeopleImport {
        added: s.added as u32,
        matched: s.matched as u32,
        skipped: s.skipped as u32,
    })
}

/// Move a person between close, warm and weak.
#[tauri::command]
#[specta::specta]
pub async fn set_person_tier(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    tier: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let tier =
        serde_json::from_value::<ceevee_network::people::Tier>(serde_json::Value::String(tier))
            .map_err(|_| "Unknown tier.".to_string())?;
    ceevee_network::people::set_tier(&db, i64::from(id), tier)
        .await
        .map_err(|e| e.to_string())
}

/// Someone you are due to get in touch with.
#[derive(Debug, Clone, Serialize, Type)]
pub struct DueLine {
    pub id: u32,
    pub name: String,
    /// Where they work, or empty.
    pub company: String,
    /// `close`, `warm` or `weak`.
    pub tier: String,
    pub days_silent: u32,
    /// True when you have not been in touch since adding them.
    pub never_contacted: bool,
}

fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// The people you are overdue to contact, most overdue first.
#[tauri::command]
#[specta::specta]
pub async fn people_due(db: tauri::State<'_, ceevee_db::Db>) -> Result<Vec<DueLine>, String> {
    let rows = ceevee_network::reminders::due(&db, &now_iso(), 50)
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|d| DueLine {
            id: d.id as u32,
            name: d.name,
            company: d.company.unwrap_or_default(),
            tier: d.tier.as_str().to_string(),
            days_silent: d.days_silent.max(0) as u32,
            never_contacted: d.never_contacted,
        })
        .collect())
}

/// Put a reminder off for `days` days.
#[tauri::command]
#[specta::specta]
pub async fn snooze_person(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    days: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let until = (chrono::Utc::now() + chrono::Duration::days(i64::from(days.min(365))))
        .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    ceevee_network::reminders::snooze(&db, i64::from(id), Some(&until))
        .await
        .map_err(|e| e.to_string())
}

/// Record that you were in touch with someone just now (a message, call, meeting or email).
#[tauri::command]
#[specta::specta]
pub async fn log_contact(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    kind: String,
    summary: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let kind =
        serde_json::from_value::<ceevee_network::people::Kind>(serde_json::Value::String(kind))
            .map_err(|_| "Unknown kind of contact.".to_string())?;
    ceevee_network::people::add_touch(&db, i64::from(id), kind, &summary, &now_iso())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A planned meeting.
#[derive(Debug, Clone, Serialize, Type)]
pub struct MeetingLine {
    pub id: u32,
    pub person: String,
    pub title: String,
    /// ISO-8601 UTC.
    pub starts_at: String,
    pub minutes: u32,
}

/// Meetings still to be held, soonest first.
#[tauri::command]
#[specta::specta]
pub async fn list_meetings(
    db: tauri::State<'_, ceevee_db::Db>,
) -> Result<Vec<MeetingLine>, String> {
    let rows = ceevee_network::meetings::open(&db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|m| MeetingLine {
            id: m.id as u32,
            person: m.person,
            title: m.title,
            starts_at: m.starts_at,
            minutes: m.minutes as u32,
        })
        .collect())
}

/// Plan a meeting with a person. `starts_at` is `YYYY-MM-DDTHH:MM:SSZ` in UTC.
#[tauri::command]
#[specta::specta]
pub async fn plan_meeting(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    person: u32,
    title: String,
    starts_at: String,
    minutes: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_network::meetings::schedule(
        &db,
        i64::from(person),
        &title,
        &starts_at,
        i64::from(minutes),
    )
    .await
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Mark a meeting held, with optional notes. It goes into the person's timeline.
#[tauri::command]
#[specta::specta]
pub async fn finish_meeting(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
    notes: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_network::meetings::finish(&db, i64::from(id), &notes)
        .await
        .map_err(|e| e.to_string())
}

/// Remove a planned meeting.
#[tauri::command]
#[specta::specta]
pub async fn cancel_meeting(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_network::meetings::cancel(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// A short note to read before a meeting.
#[tauri::command]
#[specta::specta]
pub async fn meeting_prep(db: tauri::State<'_, ceevee_db::Db>, id: u32) -> Result<String, String> {
    ceevee_network::meetings::prep(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// The text of a calendar file (.ics) for a meeting.
#[tauri::command]
#[specta::specta]
pub async fn meeting_calendar_file(
    db: tauri::State<'_, ceevee_db::Db>,
    id: u32,
) -> Result<String, String> {
    ceevee_network::meetings::ics(&db, i64::from(id))
        .await
        .map_err(|e| e.to_string())
}

/// Someone who could introduce you at a job's company.
#[derive(Debug, Clone, Serialize, Type)]
pub struct IntroLine {
    pub id: u32,
    pub name: String,
    pub title: String,
    /// `close`, `warm` or `weak`.
    pub tier: String,
    /// True when they used to work there rather than working there now.
    pub former: bool,
    /// `asked`, `replied`, `referred`, or empty when you have not asked yet.
    pub asked: String,
}

async fn company_of_job(db: &ceevee_db::Db, job: u32) -> Result<(i64, String, String), String> {
    let p = ceevee_search::postings::get(db, i64::from(job))
        .await
        .map_err(|e| e.to_string())?;
    let Some(company_id) = p.company_id else {
        return Err("This job does not list a company.".to_string());
    };
    let name: String = ceevee_search::companies::get(db, company_id)
        .await
        .map(|c| c.name)
        .map_err(|e| e.to_string())?;
    Ok((company_id, name, p.title))
}

/// The people you know who could help with a job's company, best first.
#[tauri::command]
#[specta::specta]
pub async fn intro_paths(
    db: tauri::State<'_, ceevee_db::Db>,
    job: u32,
) -> Result<Vec<IntroLine>, String> {
    let Ok((company_id, _, _)) = company_of_job(&db, job).await else {
        return Ok(Vec::new());
    };
    let rows = ceevee_network::intros::paths(&db, company_id)
        .await
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|p| IntroLine {
            id: p.contact_id as u32,
            name: p.name,
            title: p.title.unwrap_or_default(),
            tier: p.tier.as_str().to_string(),
            former: p.link == ceevee_network::intros::Link::Worked,
            asked: p.asked.unwrap_or_default(),
        })
        .collect())
}

/// A short message to start from when asking `person` about a job's company. `ask` is
/// `referral` or `chat`. Nothing is sent.
#[tauri::command]
#[specta::specta]
pub async fn intro_draft(
    db: tauri::State<'_, ceevee_db::Db>,
    job: u32,
    person: u32,
    ask: String,
) -> Result<String, String> {
    let (_, company, title) = company_of_job(&db, job).await?;
    let ask = if ask == "chat" {
        ceevee_network::intros::Ask::Chat
    } else {
        ceevee_network::intros::Ask::Referral
    };
    let title = if ask == ceevee_network::intros::Ask::Referral {
        title
    } else {
        String::new()
    };
    ceevee_network::intros::draft(&db, i64::from(person), &company, &title, ask, &now_iso())
        .await
        .map_err(|e| e.to_string())
}

/// Record that you sent someone a message about a job's company.
#[tauri::command]
#[specta::specta]
pub async fn record_intro_ask(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    job: u32,
    person: u32,
    message: String,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    let (company_id, _, _) = company_of_job(&db, job).await?;
    ceevee_network::intros::record_ask(&db, i64::from(person), company_id, &message, &now_iso())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Someone who changed jobs recently.
#[derive(Debug, Clone, Serialize, Type)]
pub struct MoveLine {
    pub id: u32,
    pub name: String,
    /// Where they were, or empty.
    pub from_company: String,
    /// Where they are now, or empty.
    pub to_company: String,
    pub to_title: String,
}

/// How networking is going.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProgressView {
    /// People to be in touch with each week.
    pub goal: u32,
    /// People you were in touch with in the last 7 days.
    pub this_week: u32,
    /// Introductions asked for in the last 30 days, and how many got an answer or a referral.
    pub asked: u32,
    pub replied: u32,
    pub referred: u32,
    /// People who changed jobs in the last 30 days: a reason to say congratulations.
    pub moves: Vec<MoveLine>,
}

/// The weekly goal, the introduction results and people to congratulate.
#[tauri::command]
#[specta::specta]
pub async fn network_progress(db: tauri::State<'_, ceevee_db::Db>) -> Result<ProgressView, String> {
    let p = ceevee_network::progress::summary(&db, &now_iso())
        .await
        .map_err(|e| e.to_string())?;
    Ok(ProgressView {
        goal: p.goal as u32,
        this_week: p.this_week as u32,
        asked: p.asked as u32,
        replied: p.replied as u32,
        referred: p.referred as u32,
        moves: p
            .moves
            .into_iter()
            .map(|c| MoveLine {
                id: c.contact_id as u32,
                name: c.full_name,
                from_company: c.from_company.unwrap_or_default(),
                to_company: c.to_company.unwrap_or_default(),
                to_title: c.to_title.unwrap_or_default(),
            })
            .collect(),
    })
}

/// Set how many people to be in touch with each week.
#[tauri::command]
#[specta::specta]
pub async fn set_network_goal(
    lic: tauri::State<'_, std::sync::Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, ceevee_db::Db>,
    goal: u32,
) -> Result<(), String> {
    crate::license_cmd::require_write(&lic).await?;
    ceevee_network::progress::set_weekly_goal(&db, i64::from(goal))
        .await
        .map_err(|e| e.to_string())
}
