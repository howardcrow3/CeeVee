//! Work out what a form field is asking for from its label, so the filler can pull the answer
//! from the profile. Sensitive questions are flagged: they are only ever answered from the
//! person's saved answers, never guessed by a model.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    FirstName,
    LastName,
    FullName,
    Email,
    Phone,
    City,
    /// The state the person lives in.
    State,
    Country,
    /// What the person likes to be called.
    PreferredName,
    CurrentCompany,
    CurrentTitle,
    /// "Are you at least 18?"
    Adult,
    Relocate,
    /// Working from the employer's office, all or part of the week.
    Onsite,
    HearAbout,
    /// "Have you worked for us before?"
    WorkedHere,
    /// A statement to agree to; see [`crate::agree`].
    Agreement,
    LinkedIn,
    Website,
    ResumeUpload,
    CoverLetter,
    /// Work authorisation, sponsorship, veteran, disability, gender, race and similar.
    Sensitive,
    /// Salary or compensation expectations.
    Salary,
    Unknown,
}

fn has(s: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| s.contains(n))
}

/// Questions about the person that most forms ask in their own words. Only wordings with one clear
/// meaning count: a question that asks two things at once is left for the person.
fn common_question(l: &str) -> Option<FieldKind> {
    use FieldKind::*;
    if has(
        l,
        &[
            "did you hear",
            "did you first hear",
            "did you learn about",
            "did you first learn about",
            "did you find out about",
        ],
    ) {
        return Some(HearAbout);
    }
    if has(l, &["preferred name", "preferred first name"]) {
        return Some(PreferredName);
    }
    let worked = has(
        l,
        &[
            "worked for",
            "worked at",
            "worked with",
            "been employed",
            "employed by",
            "employed at",
            "employee of",
        ],
    );
    let someone_else = has(
        l,
        &[
            "relative",
            "family",
            "relationship",
            "government",
            "official",
            "refer",
            "interview",
            "applied",
            "compet",
            "audit",
            "terminat",
            "dismiss",
            "client",
            "customer",
            "vendor",
        ],
    );
    if worked && has(l, &["have you", "previously", "were you", "are you"]) && !someone_else {
        return Some(WorkedHere);
    }
    let asks_can = [
        "are you",
        "can you",
        "will you",
        "would you",
        "do you",
        "is this",
    ]
    .iter()
    .any(|p| l.starts_with(p));
    if asks_can {
        if has(l, &["18 years", "at least 18", "over 18", "age of 18"])
            && !has(l, &["under", "experience", "younger"])
        {
            return Some(Adult);
        }
        let where_now = has(
            l,
            &[
                "currently",
                "located",
                "live in",
                "reside",
                "based in",
                "without",
            ],
        );
        let relocate = l.contains("relocat");
        let office = has(
            l,
            &[
                "in-office",
                "in office",
                "onsite",
                "on-site",
                "on site",
                "hybrid",
                "in-person",
                "in person",
                "from the office",
                "from our office",
            ],
        );
        let willing = has(
            l,
            &["willing", "able to", "open to", "comfortable", "can you"],
        );
        match (relocate, office) {
            _ if where_now || !willing || has(l, &["travel", "sponsor"]) => {}
            (true, false) => return Some(Relocate),
            (false, true) => return Some(Onsite),
            _ => {}
        }
    }
    // "What is the name of your current or most recent employer?"
    let mut short = l.trim().trim_end_matches(['?', ':']).trim_end();
    for lead in [
        "please provide ",
        "please list ",
        "who is ",
        "what is ",
        "what's ",
        "the name of ",
        "your ",
    ] {
        short = short.strip_prefix(lead).unwrap_or(short);
    }
    let short = short
        .replace(['(', ')'], "")
        .replace("more recent", "most recent");
    match short.as_str() {
        "current company"
        | "current employer"
        | "current or most recent employer"
        | "current or most recent company"
        | "current/most recent employer"
        | "current/most recent company"
        | "most recent employer"
        | "most recent company"
        | "current or previous employer"
        | "current or previous company" => return Some(CurrentCompany),
        "current title"
        | "current job title"
        | "current role"
        | "current or most recent title"
        | "current or most recent job title"
        | "current/most recent title"
        | "most recent title"
        | "most recent job title"
        | "current or previous job title" => return Some(CurrentTitle),
        "state" | "state/province" | "state / province" | "state or province" | "state/region"
        | "state of residence" => return Some(State),
        "country" | "country/region" | "country of residence" => return Some(Country),
        _ => {}
    }
    let lives = has(l, &["reside", "live in", "you based", "you located"]) && !relocated(l);
    if lives && has(l, &["what country", "which country"]) {
        return Some(Country);
    }
    if lives
        && has(
            l,
            &[
                "what state",
                "which state",
                "what us state",
                "which us state",
            ],
        )
    {
        return Some(State);
    }
    None
}

fn relocated(l: &str) -> bool {
    has(l, &["relocat", "plan to", "will you"])
}

pub fn classify_field(label: &str) -> FieldKind {
    let l = label.to_ascii_lowercase();
    let l = l.trim().trim_end_matches('*').trim();
    if has(
        l,
        &[
            "authorized to work",
            "authorised to work",
            "sponsorship",
            "sponsor you",
            "authorization to work",
            "legally authorized",
            "legally work",
            "eligible to work",
            "right to work",
            "permitted to work",
            "visa",
            "veteran",
            "disability",
            "gender",
            "race",
            "ethnic",
            "pronoun",
            "sexual orientation",
            "criminal",
            "convicted",
            "citizenship",
            "military",
            "hispanic",
            "latino",
        ],
    ) {
        return FieldKind::Sensitive;
    }
    if has(l, &["salary", "compensation", "pay expectation"]) {
        return FieldKind::Salary;
    }
    if let Some(kind) = common_question(l) {
        return kind;
    }
    if has(l, &["cover letter"]) {
        return FieldKind::CoverLetter;
    }
    if has(l, &["resume", "résumé", "cv"]) && !has(l, &["curriculum"])
        || has(l, &["curriculum vitae"])
    {
        return FieldKind::ResumeUpload;
    }
    if has(l, &["linkedin"]) {
        return FieldKind::LinkedIn;
    }
    if has(l, &["website", "portfolio", "github"]) {
        return FieldKind::Website;
    }
    if has(l, &["first name", "given name"]) {
        return FieldKind::FirstName;
    }
    if has(l, &["last name", "surname", "family name"]) {
        return FieldKind::LastName;
    }
    if l == "name" || l == "full name" || l == "your name" {
        return FieldKind::FullName;
    }
    if has(l, &["email", "e-mail"]) {
        return FieldKind::Email;
    }
    if has(l, &["phone", "mobile", "telephone"]) {
        return FieldKind::Phone;
    }
    // "Do you live near the city of Austin?" wants a yes or no, not a city.
    let yes_no = [
        "do you",
        "are you",
        "can you",
        "will you",
        "would you",
        "if ",
    ]
    .iter()
    .any(|p| l.starts_with(p));
    if has(l, &["city", "location", "where are you based"]) && !yes_no {
        return FieldKind::City;
    }
    FieldKind::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;
    use FieldKind::*;

    #[test]
    fn common_labels() {
        for (label, want) in [
            ("First Name *", FirstName),
            ("Last name", LastName),
            ("Full name", FullName),
            ("Email address", Email),
            ("Phone number", Phone),
            ("LinkedIn Profile", LinkedIn),
            ("Personal website or portfolio", Website),
            ("Resume/CV", ResumeUpload),
            ("Cover letter", CoverLetter),
            ("Current city", City),
            ("Desired salary", Salary),
            ("Favourite colour", Unknown),
        ] {
            assert_eq!(classify_field(label), want, "{label}");
        }
    }

    #[test]
    fn sensitive_questions_are_never_treated_as_ordinary_fields() {
        for label in [
            "Are you legally authorized to work in the United States?",
            "Will you now or in the future require visa sponsorship?",
            "Veteran status",
            "Gender identity",
            "Please select your race/ethnicity",
            "Have you served in the military?",
            "Will you require us to sponsor you for a work permit in this location?",
            "Are you Hispanic or Latino?",
        ] {
            assert_eq!(classify_field(label), Sensitive, "{label}");
        }
    }

    #[test]
    fn everyday_questions() {
        for (label, want) in [
            ("How did you hear about this job?*", HearAbout),
            (
                "How did you first learn about Affirm as an employer?",
                HearAbout,
            ),
            ("Preferred First Name", PreferredName),
            ("Are you at least 18 years of age or older?", Adult),
            ("Are you under 18 years of age?", Unknown),
            ("Do you have 18 years of experience?", Unknown),
            ("Are you open to relocation for this role?", Relocate),
            (
                "Are you open to working in-person in one of our offices 25% of the time?",
                Onsite,
            ),
            (
                "Do you currently live in, or are you willing to relocate to, Austin?",
                Unknown,
            ),
            ("Are you willing to travel to our onsite meetings?", Unknown),
            ("Have you previously been employed at Affirm?", WorkedHere),
            ("Have you ever worked for Acme or its auditors?", Unknown),
            ("Do you have a relative employed by Acme?", Unknown),
            ("Current Company", CurrentCompany),
            ("Current title", CurrentTitle),
            ("State/Province", State),
            ("Country", Country),
            ("What country are you based in?", Country),
            ("Are you currently eligible to work in the US?", Sensitive),
            ("Location (City)", City),
            ("Do you reside near the city of Austin?", Unknown),
            ("Please state your reason", Unknown),
        ] {
            assert_eq!(classify_field(label), want, "{label}");
        }
    }

    #[test]
    fn the_current_job_is_known_however_it_is_asked() {
        for q in [
            "Who is your current or most recent employer?",
            "Please provide the name of your current (or most recent) company",
            "What is the name of your current or most recent employer?",
            "Current or most recent company?",
        ] {
            assert_eq!(classify_field(q), FieldKind::CurrentCompany, "{q}");
        }
        for q in [
            "What is your current or more recent job title?",
            "What is your current or previous job title?",
        ] {
            assert_eq!(classify_field(q), FieldKind::CurrentTitle, "{q}");
        }
        for q in [
            "Does your current employer know you are applying?",
            "What do you like about your current role?",
        ] {
            assert_eq!(classify_field(q), FieldKind::Unknown, "{q}");
        }
    }
}
