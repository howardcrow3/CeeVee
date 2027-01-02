use super::*;

#[test]
fn formats_a_yearly_range() {
    let s = summarize(Some("$120,000 - $160,000"), None).unwrap();
    assert_eq!(s.text, "$120k-$160k");
    assert_eq!(s.top, Some(160_000));
    assert!(s.extras.is_empty());
}

#[test]
fn formats_the_stored_long_form() {
    let s = summarize(Some("90000-120000 USD per year"), None).unwrap();
    assert_eq!(s.text, "$90k-$120k");
}

#[test]
fn formats_hourly_pay() {
    let s = summarize(Some("$55 - $70 per hour"), None).unwrap();
    assert_eq!(s.text, "$55-$70/hr");
    assert_eq!(s.top, Some(145_600));
}

#[test]
fn other_currency_keeps_the_posting_words_and_does_not_sort() {
    let s = summarize(Some("70,000 - 90,000 GBP"), None).unwrap();
    assert_eq!(s.text, "70,000 - 90,000 GBP");
    assert_eq!(s.top, None);
}

#[test]
fn no_pay_means_none() {
    assert!(summarize(None, Some("We are hiring a great PM. Competitive salary.")).is_none());
    assert!(summarize(Some("  "), None).is_none());
}

#[test]
fn reads_a_range_from_the_posting_text() {
    let body = "<p>The base salary range for this role is $150,000 - $190,000 per year.</p>";
    let s = summarize(None, Some(body)).unwrap();
    assert_eq!(s.text, "$150k-$190k");
}

#[test]
fn a_dollar_figure_far_from_pay_words_is_ignored() {
    let body = "We raised $500,000,000 in our last round and love puppies.";
    assert!(summarize(None, Some(body)).is_none());
}

#[test]
fn flags_salary_plus_when_the_posting_says_so() {
    let body = "Base salary: $140,000-$170,000. Eligible for an annual bonus and stock options.";
    let s = summarize(None, Some(body)).unwrap();
    assert_eq!(s.extras, vec!["bonus".to_string(), "equity".to_string()]);
}

#[test]
fn diversity_equity_inclusion_is_not_equity_pay() {
    let body = "Salary range $100,000-$120,000. We value diversity, equity and inclusion.";
    let s = summarize(None, Some(body)).unwrap();
    assert!(s.extras.is_empty(), "{:?}", s.extras);
}

#[test]
fn ote_in_the_pay_field_is_variable_pay() {
    let s = summarize(Some("$200k OTE"), None).unwrap();
    assert_eq!(s.extras, vec!["variable pay".to_string()]);
}
