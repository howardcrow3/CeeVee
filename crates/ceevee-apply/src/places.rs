//! A person's place, read from how they wrote it in their profile ("Boston, MA"), so a form that
//! asks for the state or the country, or searches a list of cities, gets the full names.

const STATES: &[(&str, &str)] = &[
    ("AL", "Alabama"),
    ("AK", "Alaska"),
    ("AZ", "Arizona"),
    ("AR", "Arkansas"),
    ("CA", "California"),
    ("CO", "Colorado"),
    ("CT", "Connecticut"),
    ("DE", "Delaware"),
    ("DC", "District of Columbia"),
    ("FL", "Florida"),
    ("GA", "Georgia"),
    ("HI", "Hawaii"),
    ("ID", "Idaho"),
    ("IL", "Illinois"),
    ("IN", "Indiana"),
    ("IA", "Iowa"),
    ("KS", "Kansas"),
    ("KY", "Kentucky"),
    ("LA", "Louisiana"),
    ("ME", "Maine"),
    ("MD", "Maryland"),
    ("MA", "Massachusetts"),
    ("MI", "Michigan"),
    ("MN", "Minnesota"),
    ("MS", "Mississippi"),
    ("MO", "Missouri"),
    ("MT", "Montana"),
    ("NE", "Nebraska"),
    ("NV", "Nevada"),
    ("NH", "New Hampshire"),
    ("NJ", "New Jersey"),
    ("NM", "New Mexico"),
    ("NY", "New York"),
    ("NC", "North Carolina"),
    ("ND", "North Dakota"),
    ("OH", "Ohio"),
    ("OK", "Oklahoma"),
    ("OR", "Oregon"),
    ("PA", "Pennsylvania"),
    ("RI", "Rhode Island"),
    ("SC", "South Carolina"),
    ("SD", "South Dakota"),
    ("TN", "Tennessee"),
    ("TX", "Texas"),
    ("UT", "Utah"),
    ("VT", "Vermont"),
    ("VA", "Virginia"),
    ("WA", "Washington"),
    ("WV", "West Virginia"),
    ("WI", "Wisconsin"),
    ("WY", "Wyoming"),
];

pub(crate) const US: &str = "United States";

/// A place in the United States. `state` is the full name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UsPlace<'a> {
    pub city: &'a str,
    pub state: &'static str,
}

/// "Boston, MA", "Boston, Massachusetts" or either with a zip code or the country after it. `None`
/// for anything else: a place that only might be in the United States is not guessed at.
pub(crate) fn us_place(location: &str) -> Option<UsPlace<'_>> {
    let mut parts = location.split(',').map(str::trim);
    let city = parts.next().filter(|c| !c.is_empty())?;
    let state = parts
        .next()?
        .trim_end_matches(|c: char| c.is_ascii_digit() || c == '-' || c == ' ');
    if let Some(country) = parts.next() {
        let c = country.to_ascii_lowercase().replace('.', "");
        if !["us", "usa", "united states", "united states of america"].contains(&c.as_str()) {
            return None;
        }
    }
    STATES
        .iter()
        .find(|(short, name)| state.eq_ignore_ascii_case(short) || state.eq_ignore_ascii_case(name))
        .map(|(_, state)| UsPlace { city, state })
}

/// The two-letter form of a full state name.
pub(crate) fn short_state(name: &str) -> Option<&'static str> {
    STATES.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_usual_ways_to_write_a_us_place() {
        for l in [
            "Boston, MA",
            "Boston, ma 02110",
            "Boston, Massachusetts",
            "Boston, MA, USA",
            "Boston, Massachusetts, United States",
        ] {
            let p = us_place(l).unwrap_or_else(|| panic!("{l}"));
            assert_eq!((p.city, p.state), ("Boston", "Massachusetts"));
        }
        for l in [
            "",
            "Boston",
            "London, UK",
            "Remote, US",
            "Paris, IL, France",
        ] {
            assert_eq!(us_place(l), None, "{l}");
        }
        assert_eq!(short_state("Ohio"), Some("OH"));
    }
}
