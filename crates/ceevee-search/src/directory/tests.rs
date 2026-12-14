use super::*;

#[test]
fn the_list_is_clean() {
    let all = entries();
    assert!(all.len() >= 100, "the directory should be large");
    let mut seen = std::collections::HashSet::new();
    for e in all {
        assert!(!e.name.trim().is_empty());
        assert!(
            !e.token.is_empty()
                && e.token
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_:".contains(c)),
            "{} has an odd token {}",
            e.name,
            e.token
        );
        if e.kind == BoardKind::Workday {
            assert!(
                crate::sources::workday_parts(&e.token).is_some(),
                "{} {}",
                e.name,
                e.token
            );
        } else {
            assert!(!e.token.contains(':'), "{}", e.name);
        }
        assert!(
            seen.insert((e.name.clone(), e.kind.as_str(), e.token.clone())),
            "duplicate {}",
            e.name
        );
    }
    // Every line of the file was understood.
    let lines = DATA.lines().filter(|l| l.starts_with('[')).count();
    assert_eq!(
        lines,
        all.len(),
        "an entry names a board system CeeVee does not read"
    );
}

#[test]
fn finds_a_company_by_name_alias_or_legal_suffix() {
    let b = lookup("NVIDIA Corporation", &[]);
    assert_eq!(b[0].kind, BoardKind::Workday);
    assert_eq!(b[0].company, "NVIDIA Corporation");
    assert!(!lookup("stripe, inc.", &[]).is_empty());
    assert!(!lookup("Alphabet", &["Stripe".to_string()]).is_empty());
    assert!(lookup("Nobody At All", &[]).is_empty());
}

#[test]
fn two_names_can_share_one_board() {
    let a = lookup("Aetna", &[]);
    let c = lookup("CVS Health", &[]);
    assert_eq!(a[0].token, c[0].token);
}
