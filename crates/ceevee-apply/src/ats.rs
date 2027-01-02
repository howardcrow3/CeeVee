//! Recognise the applicant tracking system behind an application URL.

use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ats {
    Greenhouse,
    Lever,
    Ashby,
    Workday,
    SmartRecruiters,
    Icims,
    Workable,
    /// Not recognised: the generic form filler handles it.
    Unknown,
}

impl Ats {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Greenhouse => "greenhouse",
            Self::Lever => "lever",
            Self::Ashby => "ashby",
            Self::Workday => "workday",
            Self::SmartRecruiters => "smartrecruiters",
            Self::Icims => "icims",
            Self::Workable => "workable",
            Self::Unknown => "unknown",
        }
    }
}

fn host_is(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

pub fn detect(url: &str) -> Ats {
    let Ok(u) = Url::parse(url) else {
        return Ats::Unknown;
    };
    let Some(host) = u.host_str().map(str::to_ascii_lowercase) else {
        return Ats::Unknown;
    };
    const TABLE: &[(&str, Ats)] = &[
        ("greenhouse.io", Ats::Greenhouse),
        ("lever.co", Ats::Lever),
        ("ashbyhq.com", Ats::Ashby),
        ("myworkdayjobs.com", Ats::Workday),
        ("myworkdaysite.com", Ats::Workday),
        ("smartrecruiters.com", Ats::SmartRecruiters),
        ("icims.com", Ats::Icims),
        ("workable.com", Ats::Workable),
    ];
    TABLE
        .iter()
        .find(|(d, _)| host_is(&host, d))
        .map_or(Ats::Unknown, |(_, a)| *a)
}

/// The address of the application form for a posting's address. Ashby and Lever show the job on one
/// page and the form on the next, and job feeds give the first. Any other address comes back as it is.
pub fn form_url(url: &str) -> String {
    let page = match detect(url) {
        Ats::Ashby => "application",
        Ats::Lever => "apply",
        _ => return url.to_string(),
    };
    let Ok(mut u) = Url::parse(url) else {
        return url.to_string();
    };
    let parts: Vec<String> = u
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(str::to_string).collect())
        .unwrap_or_default();
    // `company/job` is a posting. Anything longer already names a page, anything shorter is a list.
    if parts.len() == 2 {
        u.set_path(&format!("/{}/{page}", parts.join("/")));
    }
    u.to_string()
}

/// The form for a Greenhouse job that a company shows on its own site. Its address carries the job's
/// number (`gh_jid`); `token` is the company's board name.
pub fn greenhouse_form(url: &str, token: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    if token.is_empty() || detect(url) == Ats::Greenhouse {
        return None;
    }
    let (_, id) = u.query_pairs().find(|(k, _)| k == "gh_jid")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Url::parse_with_params(
        "https://job-boards.greenhouse.io/embed/job_app",
        [("for", token), ("token", id.as_ref())],
    )
    .ok()
    .map(Into::into)
}

/// What names the job behind an address, so that its description page, its form and a copy on the
/// company's own site count as one job. `None` when the address does not say which job it is.
pub fn job_key(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let query = |name: &str| {
        u.query_pairs()
            .find(|(k, v)| k == name && digits(v))
            .map(|(_, v)| v.into_owned())
    };
    let parts: Vec<&str> = u.path_segments()?.filter(|p| !p.is_empty()).collect();
    let ats = detect(url);
    // Greenhouse numbers its jobs across all companies.
    if let Some(id) = query("gh_jid") {
        return Some(format!("greenhouse:{id}"));
    }
    match ats {
        Ats::Greenhouse => {
            let at = parts.iter().position(|p| *p == "jobs");
            let id = at.and_then(|i| parts.get(i + 1)).filter(|p| digits(p));
            id.map(|p| p.to_string())
                .or_else(|| query("token"))
                .map(|id| format!("greenhouse:{id}"))
        }
        Ats::Ashby | Ats::Lever => {
            let id = parts.get(1)?;
            Some(format!("{}:{}", ats.as_str(), id.to_ascii_lowercase()))
        }
        // Nothing is known about how these name a job, so only the same address is the same job.
        _ => {
            let mut same = u.clone();
            same.set_fragment(None);
            Some(same.to_string().trim_end_matches('/').to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_common_systems() {
        assert_eq!(
            detect("https://boards.greenhouse.io/acme/jobs/123"),
            Ats::Greenhouse
        );
        assert_eq!(
            detect("https://job-boards.greenhouse.io/acme/jobs/1"),
            Ats::Greenhouse
        );
        assert_eq!(detect("https://jobs.lever.co/acme/abc/apply"), Ats::Lever);
        assert_eq!(detect("https://jobs.ashbyhq.com/acme/uuid"), Ats::Ashby);
        assert_eq!(
            detect("https://acme.wd5.myworkdayjobs.com/en-US/careers/job/x"),
            Ats::Workday
        );
        assert_eq!(detect("https://acme.icims.com/jobs/1/job"), Ats::Icims);
    }

    #[test]
    fn lookalike_hosts_are_not_matched() {
        assert_eq!(detect("https://notgreenhouse.io/x"), Ats::Unknown);
        assert_eq!(detect("https://greenhouse.io.evil.com/x"), Ats::Unknown);
        assert_eq!(detect("not a url"), Ats::Unknown);
    }

    #[test]
    fn ashby_and_lever_jobs_open_on_the_form() {
        for (url, want) in [
            (
                "https://jobs.ashbyhq.com/acme/0a-1b",
                "https://jobs.ashbyhq.com/acme/0a-1b/application",
            ),
            (
                "https://jobs.ashbyhq.com/acme/0a-1b/application?utm_source=x",
                "https://jobs.ashbyhq.com/acme/0a-1b/application?utm_source=x",
            ),
            (
                "https://jobs.lever.co/acme/0a-1b/?src=x",
                "https://jobs.lever.co/acme/0a-1b/apply?src=x",
            ),
            (
                "https://jobs.eu.lever.co/acme/0a-1b/apply",
                "https://jobs.eu.lever.co/acme/0a-1b/apply",
            ),
            ("https://jobs.lever.co/acme", "https://jobs.lever.co/acme"),
            (
                "https://boards.greenhouse.io/acme/jobs/1",
                "https://boards.greenhouse.io/acme/jobs/1",
            ),
            ("not a url", "not a url"),
        ] {
            assert_eq!(form_url(url), want);
        }
    }

    #[test]
    fn a_greenhouse_job_on_a_company_site_has_a_form_address() {
        assert_eq!(
            greenhouse_form("https://acme.com/careers/7?gh_jid=7", "acme").as_deref(),
            Some("https://job-boards.greenhouse.io/embed/job_app?for=acme&token=7")
        );
        for (url, token) in [
            ("https://boards.greenhouse.io/acme/jobs/7?gh_jid=7", "acme"),
            ("https://acme.com/careers/7", "acme"),
            ("https://acme.com/careers/7?gh_jid=7", ""),
            ("https://acme.com/careers/7?gh_jid=x%26for%3Dy", "acme"),
        ] {
            assert_eq!(greenhouse_form(url, token), None, "{url}");
        }
    }

    #[test]
    fn every_address_of_a_job_names_the_same_job() {
        for same in [
            &[
                "https://boards.greenhouse.io/acme/jobs/7",
                "https://job-boards.greenhouse.io/acme/jobs/7?gh_src=x#app",
                "https://job-boards.greenhouse.io/embed/job_app?for=acme&token=7",
                "https://acme.com/careers/analyst?gh_jid=7",
            ][..],
            &[
                "https://jobs.lever.co/acme/0A-1b",
                "https://jobs.lever.co/acme/0a-1b/apply?src=x",
            ],
            &["https://acme.com/jobs/1/", "https://acme.com/jobs/1#top"],
        ] {
            let keys: Vec<_> = same.iter().map(|u| job_key(u).unwrap()).collect();
            assert!(keys.windows(2).all(|k| k[0] == k[1]), "{keys:?}");
        }
        for (a, b) in [
            (
                "https://boards.greenhouse.io/acme/jobs/7",
                "https://boards.greenhouse.io/acme/jobs/8",
            ),
            (
                "https://www.indeed.com/viewjob?jk=1",
                "https://www.indeed.com/viewjob?jk=2",
            ),
        ] {
            assert_ne!(job_key(a), job_key(b));
        }
        for list in [
            "https://boards.greenhouse.io/acme",
            "https://jobs.lever.co/acme",
        ] {
            assert_eq!(job_key(list), None, "{list}");
        }
    }
}
