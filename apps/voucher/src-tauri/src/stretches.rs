//! Focus stretches on Windows, by the phone's rule (Enforcer.kt's
//! focusStretches): unbroken time in one focus source, where switching
//! between its programs or sites, or leaving for under 2 minutes, doesn't
//! end a stretch, and only whole minutes from 1 up count. Plain code, so it
//! is tested anywhere.

use crate::sites::{Span, matches};

/// A gap shorter than this (milliseconds) doesn't end a stretch.
const JOIN_UNDER_MS: i64 = 120_000;

/// One focus stretch: its source's id, when it started (Unix milliseconds),
/// and its whole minutes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub source: String,
    pub start: i64,
    pub minutes: u32,
}

/// Joins time in focus sources, as (source id, start, end) in Unix
/// milliseconds in any order, into stretches, oldest first.
pub fn join(mut spans: Vec<(String, i64, i64)>) -> Vec<Found> {
    spans.sort_by_key(|s| s.1);
    let mut out = Vec::new();
    let mut current: Option<(String, i64, i64)> = None;
    for (source, a, b) in spans {
        match &mut current {
            Some((s, _, stop)) if *s == source && a - *stop < JOIN_UNDER_MS => *stop = (*stop).max(b),
            _ => {
                if let Some(done) = current.take() {
                    out.push(done);
                }
                current = Some((source, a, b));
            }
        }
    }
    out.extend(current);
    out.into_iter()
        .map(|(source, start, stop)| Found { source, start, minutes: u32::try_from((stop - start) / 60_000).unwrap_or(0) })
        .filter(|f| f.minutes >= 1)
        .collect()
}

/// The time in each focus source, as (source id, start, end) in Unix
/// milliseconds, from the spans measured on this PC. A program goes to the
/// first source listing it in `programs` (file name, source id); a host goes
/// to the source holding its longest matching domain in `domains`.
pub fn focus_spans(spans: &[Span], programs: &[(String, String)], domains: &[(String, String)]) -> Vec<(String, i64, i64)> {
    let mut out = Vec::new();
    for span in spans {
        let (from, to) = (span.from * 1000, span.to * 1000);
        if let Some((_, id)) = programs.iter().find(|(p, _)| *p == span.program) {
            out.push((id.clone(), from, to));
        }
        let Some(host) = &span.host else { continue };
        if let Some((_, id)) = domains.iter().filter(|(d, _)| matches(host, d)).max_by_key(|(d, _)| d.len()) {
            out.push((id.clone(), from, to));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn span(source: &str, from: i64, to: i64) -> (String, i64, i64) {
        (source.into(), from * MIN, to * MIN)
    }

    #[test]
    fn short_gaps_and_switches_within_a_source_keep_a_stretch() {
        let found = join(vec![
            span("obsidian", 0, 20),
            // Back after a minute: the same stretch.
            span("obsidian", 21, 30),
            // A site of another source, then back: two new stretches.
            span("reading", 30, 45),
            span("obsidian", 45, 50),
            // Gone 2 minutes or more: a new one.
            span("obsidian", 52, 60),
        ]);
        let got: Vec<(&str, i64, u32)> = found.iter().map(|f| (f.source.as_str(), f.start / MIN, f.minutes)).collect();
        assert_eq!(got, vec![("obsidian", 0, 30), ("reading", 30, 15), ("obsidian", 45, 5), ("obsidian", 52, 8)]);
    }

    #[test]
    fn overlapping_time_counts_once_and_under_a_minute_is_dropped() {
        // A program and one of the same source's sites in front together.
        let found = join(vec![span("reading", 10, 40), span("reading", 0, 25), (String::from("anki"), 100 * MIN, 100 * MIN + 50_000)]);
        assert_eq!(found, vec![Found { source: "reading".into(), start: 0, minutes: 40 }]);
    }

    fn measured(program: &str, host: Option<&str>, from: i64, to: i64) -> Span {
        Span { program: program.into(), host: host.map(String::from), from: from * 60, to: to * 60, watched: false }
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn programs_and_sites_go_to_their_sources() {
        let spans = [
            measured("obsidian.exe", None, 0, 10),
            measured("brave.exe", Some("read.readwise.io"), 10, 20),
            measured("brave.exe", Some("readwise.io"), 20, 25),
            measured("steam.exe", None, 25, 30),
            measured("brave.exe", None, 30, 35),
        ];
        let programs = pairs(&[("obsidian.exe", "notes")]);
        let domains = pairs(&[("readwise.io", "review"), ("read.readwise.io", "reading")]);
        let got: Vec<(String, i64, i64)> = focus_spans(&spans, &programs, &domains);
        let want = [("notes", 0, 10), ("reading", 10, 20), ("review", 20, 25)];
        assert_eq!(got, want.map(|(s, a, b)| (s.to_string(), a * MIN, b * MIN)).to_vec());
    }

    #[test]
    fn a_browser_in_a_source_and_its_own_site_make_one_stretch() {
        let spans = [measured("brave.exe", Some("readwise.io"), 0, 10), measured("brave.exe", Some("github.com"), 10, 20)];
        let both = pairs(&[("brave.exe", "reading")]);
        let found = join(focus_spans(&spans, &both, &pairs(&[("readwise.io", "reading")])));
        assert_eq!(found, vec![Found { source: "reading".into(), start: 0, minutes: 20 }]);
    }

    #[test]
    fn a_browser_in_one_source_and_its_site_in_another_both_earn() {
        // As on the phone, for now: the same minutes count for both sources.
        let spans = [measured("brave.exe", Some("readwise.io"), 0, 10)];
        let got = focus_spans(&spans, &pairs(&[("brave.exe", "browsing")]), &pairs(&[("readwise.io", "reading")]));
        assert_eq!(got, vec![("browsing".to_string(), 0, 10 * MIN), ("reading".to_string(), 0, 10 * MIN)]);
    }
}
