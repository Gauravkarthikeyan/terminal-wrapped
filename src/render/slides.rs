//! What each slide of the reveal says. Pure, so it's tested without a terminal.

use crate::report::Report;
use crate::spark;
use crate::stats::{civil_date, weekday};

#[derive(Debug, PartialEq, Eq)]
pub struct Slide {
    /// Small line above the headline ("Your #1 program").
    pub kicker: String,
    /// The big reveal ("git").
    pub headline: String,
    /// Supporting lines, revealed one at a time.
    pub lines: Vec<String>,
}

fn slide(kicker: &str, headline: impl Into<String>, lines: Vec<String>) -> Slide {
    Slide {
        kicker: kicker.into(),
        headline: headline.into(),
        lines,
    }
}

pub fn slides(r: &Report) -> Vec<Slide> {
    let s = &r.stats;
    let mut out = Vec::new();

    let files = match r.sources.len() {
        1 => "from 1 history file".to_string(),
        n => format!("from {n} history files"),
    };
    let files = match r.year {
        Some(y) => format!("in {y}, {files}"),
        None => files,
    };
    out.push(slide(
        "Your shell remembers",
        format!("{} commands", group(s.total)),
        vec![files],
    ));

    if let Some((top, n)) = s.programs.first() {
        let max = *n;
        let runners: Vec<String> = s
            .programs
            .iter()
            .take(5)
            .map(|(p, n)| format!("{:<10} {} {}", truncate(p, 10), bar(*n, max, 24), group(*n)))
            .collect();
        out.push(slide("Your #1 program was", top.clone(), runners));
    }

    if let Some((sub, n)) = s.git.first() {
        let pushes = s
            .git
            .iter()
            .find(|(c, _)| c == "push")
            .map_or(0, |(_, n)| *n);
        let mut lines = vec![format!("{} times. It's always `git {sub}`.", group(*n))];
        if pushes > 0 {
            let force = match s.force_pushes {
                0 => "none of them forced. Respect.".to_string(),
                1 => "1 of them with --force.".to_string(),
                f => format!("{f} of them with --force."),
            };
            lines.push(format!("You pushed {} times, {force}", group(pushes)));
        }
        out.push(slide(
            "Your favourite git command",
            format!("git {sub}"),
            lines,
        ));
    }

    if let Some(peak) = r.peak_hour() {
        let mut lines = vec![
            format!("00 {} 23", spark::sparkline(&s.hours)),
            format!(
                "{:.0}% of your commands ran between midnight and 5 AM.",
                s.night_owl * 100.0
            ),
        ];
        if s.longest_streak > 1 {
            lines.push(format!(
                "Longest streak: {} days in a row.",
                s.longest_streak
            ));
        }
        out.push(slide(
            "Your terminal was busiest at",
            format!("{peak:02}:00"),
            lines,
        ));
    }

    if let Some((day, n)) = s.busiest_day.filter(|_| s.active_days > 1) {
        let usual = s.timestamped as f64 / s.active_days as f64;
        out.push(slide(
            "Your most chaotic day",
            date(day),
            vec![
                format!("{} commands in one day.", group(n)),
                format!("On an ordinary day you ran about {usual:.0}."),
            ],
        ));
    }

    if let Some(cmd) = s
        .longest_command
        .as_deref()
        .filter(|c| c.chars().count() >= LONG)
    {
        let mut lines = hard_wrap(cmd, ONE_LINER_WIDTH, 3);
        lines.push("All on one line. Was that a script?".to_string());
        out.push(slide(
            "Your longest one-liner",
            format!("{} characters", group(cmd.chars().count())),
            lines,
        ));
    }

    if let Some((cmd, secs)) = s.longest_running.as_ref().filter(|(_, secs)| *secs >= 60) {
        let mut lines = hard_wrap(cmd, ONE_LINER_WIDTH, 2);
        lines.push(
            match secs {
                0..600 => "Long enough to check your phone. Twice.",
                600..3600 => "Long enough to make tea and forget about it.",
                _ => "Long enough to go home.",
            }
            .to_string(),
        );
        out.push(slide("Your longest wait", duration(*secs), lines));
    }

    if let Some((top, n)) = s.paths.first() {
        let max = *n;
        let lines: Vec<String> = s
            .paths
            .iter()
            .take(4)
            .map(|(p, n)| {
                format!(
                    "{:<24} {} {}",
                    truncate_start(p, 24),
                    bar(*n, max, 16),
                    group(*n)
                )
            })
            .collect();
        out.push(slide(
            "The file you kept coming back to",
            truncate_start(top, 40),
            lines,
        ));
    }

    if s.sudo_retries > 0 {
        let mut lines = vec!["Ran it, got told no, ran it again with sudo.".to_string()];
        if let Some((program, n)) = &s.sudo_retry_top {
            let times = if *n == 1 {
                "once".to_string()
            } else {
                format!("{n} times")
            };
            lines.push(format!("Most often `{program}`: {times}."));
        }
        let headline = match s.sudo_retries {
            1 => "once".to_string(),
            n => format!("{} times", group(n)),
        };
        out.push(slide("You forgot sudo", headline, lines));
    }

    if let Some(c) = &r.compare {
        let change = s.total as f64 / c.previous_total as f64 - 1.0;
        let headline = format!("{:+.0}% commands", change * 100.0);
        let mut lines = vec![format!(
            "{} in {}, {} this year.",
            group(c.previous_total),
            c.previous_year,
            group(s.total)
        )];
        if let Some((p, before, now)) = &c.riser {
            lines.push(format!(
                "Fastest riser: `{p}`, {} → {}.",
                group(*before),
                group(*now)
            ));
        }
        if let Some((p, n)) = &c.newcomer {
            lines.push(format!("New this year: `{p}`, {} runs.", group(*n)));
        }
        out.push(slide(
            &format!("Compared with {}", c.previous_year),
            headline,
            lines,
        ));
    }

    if let Some(t) = r.typos.first() {
        let times = if t.count == 1 {
            "once".to_string()
        } else {
            format!("{} times", t.count)
        };
        let mut lines = vec![format!("{times}. You meant `{}`.", t.meant)];
        let others: Vec<String> = r
            .typos
            .iter()
            .skip(1)
            .take(3)
            .map(|t| t.typed.clone())
            .collect();
        if !others.is_empty() {
            lines.push(format!("Also: {}.", others.join(", ")));
        }
        out.push(slide("Your signature typo", t.typed.clone(), lines));
    }

    let v = &r.verdict;
    let mut lines = vec![v.persona.tagline.to_string()];
    if !v.traits.is_empty() {
        let names: Vec<&str> = v.traits.iter().take(3).map(|p| p.name).collect();
        lines.push(format!("With traces of {}.", names.join(", ")));
    }
    out.push(slide("Your terminal personality", v.persona.name, lines));
    out
}

/// Shorter than this, the longest command isn't worth a slide.
const LONG: usize = 40;
/// The card's text width, so a command with no spaces still fits.
const ONE_LINER_WIDTH: usize = 54;

/// 45 -> "45 s", 754 -> "12 min 34 s", 3900 -> "1 h 5 min".
pub fn duration(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min {} s", secs / 60, secs % 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

/// "Tue 14 Oct 2025".
pub fn date(days: i64) -> String {
    const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (y, m, d) = civil_date(days);
    format!("{} {d} {} {y}", DAYS[weekday(days)], MONTHS[m as usize - 1])
}

/// Cut into rows of `width` characters, at most `rows` of them, the last ending in "…" if cut short.
fn hard_wrap(text: &str, width: usize, rows: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = chars
        .chunks(width)
        .take(rows)
        .map(|c| c.iter().collect())
        .collect();
    if chars.len() > width * rows
        && let Some(last) = out.last_mut()
    {
        last.pop();
        last.push('…');
    }
    out
}

/// 12345 -> "12,345".
fn group(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn bar(n: usize, max: usize, width: usize) -> String {
    let filled = if max == 0 {
        0
    } else {
        (n * width).div_ceil(max)
    };
    "█".repeat(filled)
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max - 1).collect();
        t.push('…');
        t
    }
}

/// Like `truncate`, but keeps the end, which is the interesting part of a path.
fn truncate_start(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        s.to_string()
    } else {
        let tail: String = s.chars().skip(n - (max - 1)).collect();
        format!("…{tail}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{Entry, Shell};
    use std::path::PathBuf;

    fn entry(command: &str, timestamp: Option<i64>) -> Entry {
        Entry {
            command: command.into(),
            timestamp,
            shell: Shell::Zsh,
            elapsed: None,
            paths: vec![],
        }
    }

    #[test]
    fn number_grouping() {
        assert_eq!(group(0), "0");
        assert_eq!(group(999), "999");
        assert_eq!(group(1000), "1,000");
        assert_eq!(group(1234567), "1,234,567");
    }

    #[test]
    fn empty_history_still_gets_a_beginning_and_an_end() {
        let r = Report::build(vec![], &[], 0);
        let s = slides(&r);
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].headline, "0 commands");
        assert_eq!(s.last().unwrap().headline, "The Generalist");
    }

    #[test]
    fn a_full_history_gets_every_slide_in_order() {
        let mut entries = vec![];
        for i in 0..40 {
            entries.push(entry("git status", Some(1_764_000_000 + i * 60)));
            entries.push(entry("ls", Some(1_764_000_030 + i * 60)));
        }
        entries.push(entry("git push --force", Some(1_764_100_000)));
        entries.push(entry("apt install jq", None));
        entries.push(entry("sudo apt install jq", None));
        entries.push(entry(&format!("echo {}", "x".repeat(200)), None));
        let mut build = entry("cargo build --release", None);
        build.elapsed = Some(754);
        entries.push(build);
        entries.push(entry("sl", None));
        let r = Report::build(vec![(PathBuf::from("h"), entries.len())], &entries, 0);
        let all = slides(&r);
        let kickers: Vec<&str> = all.iter().map(|s| s.kicker.as_str()).collect();
        assert_eq!(
            kickers,
            [
                "Your shell remembers",
                "Your #1 program was",
                "Your favourite git command",
                "Your terminal was busiest at",
                "Your most chaotic day",
                "Your longest one-liner",
                "Your longest wait",
                "You forgot sudo",
                "Your signature typo",
                "Your terminal personality",
            ]
        );
        let git = &all[2];
        assert_eq!(git.headline, "git status");
        assert!(git.lines[1].contains("1 of them with --force"));
    }

    #[test]
    fn the_comparison_slide_shows_the_change_and_the_riser() {
        let entries: Vec<Entry> = (0..15).map(|i| entry("cargo test", Some(i))).collect();
        let mut r = Report::build(vec![], &entries, 0);
        r.compare =
            crate::compare::compare(2024, 10, &r.stats.programs, &[("cargo".to_string(), 5)]);
        let all = slides(&r);
        let c = all
            .iter()
            .find(|s| s.kicker == "Compared with 2024")
            .unwrap();
        assert_eq!(c.headline, "+50% commands");
        assert_eq!(c.lines[1], "Fastest riser: `cargo`, 5 → 15.");
    }

    #[test]
    fn durations_pick_a_sensible_unit() {
        assert_eq!(duration(45), "45 s");
        assert_eq!(duration(754), "12 min 34 s");
        assert_eq!(duration(3900), "1 h 5 min");
    }

    #[test]
    fn dates_read_like_a_calendar() {
        // 1_764_000_000 is Mon 24 Nov 2025 in UTC.
        assert_eq!(date(1_764_000_000 / 86_400), "Mon 24 Nov 2025");
    }

    #[test]
    fn the_longest_command_is_cut_into_card_width_rows() {
        let rows = hard_wrap(&"a".repeat(200), 54, 3);
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r.chars().count() == 54));
        assert!(rows[2].ends_with('…'));
        assert_eq!(hard_wrap("short", 54, 3), ["short"]);
    }

    #[test]
    fn long_program_names_are_cut_to_fit_the_bar_chart() {
        assert_eq!(truncate("docker-compose", 10), "docker-co…");
        assert_eq!(truncate("ls", 10), "ls");
        assert_eq!(truncate_start("src/render/slides.rs", 10), "…slides.rs");
    }
}
