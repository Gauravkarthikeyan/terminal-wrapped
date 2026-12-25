//! Turning a pile of history entries into numbers worth bragging about.

use std::collections::{BTreeSet, HashMap};

use crate::parse::Entry;

const DAY: i64 = 86_400;

#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub total: usize,
    /// Commands that had a timestamp; the time-based stats only use these.
    pub timestamped: usize,
    /// First word of each command, `sudo` stripped, most used first.
    pub programs: Vec<(String, usize)>,
    /// `git <subcommand>` counts, most used first.
    pub git: Vec<(String, usize)>,
    /// Commands per local hour of day.
    pub hours: [usize; 24],
    /// Share of timestamped commands run between 00:00 and 04:59 local time.
    pub night_owl: f64,
    /// Most consecutive local days with at least one command.
    pub longest_streak: usize,
    pub sudo: usize,
    pub force_pushes: usize,
    /// Mean number of `|` pipes per command.
    pub pipes_per_command: f64,
    /// The local day with the most commands: (days since 1970-01-01, commands).
    pub busiest_day: Option<(i64, usize)>,
    /// Local days with at least one command.
    pub active_days: usize,
    /// The longest command by characters. Shown on the local slides only, never in JSON or the card.
    pub longest_command: Option<String>,
    /// A command run again straight away with `sudo` in front: what `sudo !!` leaves in a history.
    pub sudo_retries: usize,
    /// The program that needed it most, with its count.
    pub sudo_retry_top: Option<(String, usize)>,
    /// The command that ran longest and for how many seconds (zsh EXTENDED_HISTORY only).
    pub longest_running: Option<(String, u64)>,
    /// Files named in commands, most often first (fish only). Never leaves the local slides.
    pub paths: Vec<(String, usize)>,
}

/// `utc_offset` is the local time zone's offset from UTC, in seconds.
pub fn compute(entries: &[Entry], utc_offset: i64) -> Stats {
    let mut programs: HashMap<&str, usize> = HashMap::new();
    let mut git: HashMap<&str, usize> = HashMap::new();
    let mut hours = [0usize; 24];
    let mut days = BTreeSet::new();
    let mut per_day: HashMap<i64, usize> = HashMap::new();
    let mut retried: HashMap<&str, usize> = HashMap::new();
    let mut longest: Option<&str> = None;
    let mut slowest: Option<(&str, u64)> = None;
    let mut paths: HashMap<&str, usize> = HashMap::new();
    let (mut sudo, mut force_pushes, mut pipes, mut timestamped) = (0, 0, 0, 0);
    let mut previous: Option<&str> = None;

    for entry in entries {
        let command = entry.command.trim();
        // Bash and zsh expand `sudo !!` before saving it, so look for what it becomes.
        if let (Some(before), Some(again)) = (previous, command.strip_prefix("sudo "))
            && !before.starts_with("sudo ")
            && again.trim() == before
            && let Some(program) = before.split_whitespace().next()
        {
            *retried.entry(program).or_default() += 1;
        }
        for path in &entry.paths {
            *paths.entry(path.as_str()).or_default() += 1;
        }
        if let Some(secs) = entry.elapsed
            && !command.is_empty()
            && slowest.is_none_or(|(_, s)| secs > s)
        {
            slowest = Some((command, secs));
        }
        if !command.is_empty() {
            previous = Some(command);
            if longest.is_none_or(|l| command.chars().count() > l.chars().count()) {
                longest = Some(command);
            }
        }
        let mut words = entry.command.split_whitespace().peekable();
        if words.peek() == Some(&"sudo") {
            sudo += 1;
            words.next();
        }
        let Some(program) = words.next() else {
            continue;
        };
        *programs.entry(program).or_default() += 1;

        if program == "git" {
            let rest: Vec<&str> = words.collect();
            if let Some(sub) = git_subcommand(&rest) {
                *git.entry(sub).or_default() += 1;
                if sub == "push" && rest.iter().any(|w| is_force_flag(w)) {
                    force_pushes += 1;
                }
            }
        }

        pipes += entry.command.matches('|').count() - 2 * entry.command.matches("||").count();

        if let Some(ts) = entry.timestamp {
            timestamped += 1;
            let local = ts + utc_offset;
            hours[local.rem_euclid(DAY) as usize / 3600] += 1;
            days.insert(local.div_euclid(DAY));
            *per_day.entry(local.div_euclid(DAY)).or_default() += 1;
        }
    }
    // Ties go to the earliest day, so the answer doesn't depend on hash order.
    let busiest_day = per_day
        .iter()
        .map(|(&d, &n)| (d, n))
        .max_by_key(|&(d, n)| (n, std::cmp::Reverse(d)));
    let retried = ranked(retried);

    let night: usize = hours[..5].iter().sum();
    Stats {
        total: entries.len(),
        timestamped,
        programs: ranked(programs),
        git: ranked(git),
        hours,
        night_owl: ratio(night, timestamped),
        longest_streak: longest_run(&days),
        sudo,
        force_pushes,
        pipes_per_command: ratio(pipes, entries.len()),
        busiest_day,
        active_days: days.len(),
        longest_command: longest.map(str::to_string),
        sudo_retries: retried.iter().map(|(_, n)| n).sum(),
        sudo_retry_top: retried.into_iter().next(),
        longest_running: slowest.map(|(c, s)| (c.to_string(), s)),
        paths: ranked(paths),
    }
}

/// Days since 1970-01-01 to (year, month, day), proleptic Gregorian
/// (Howard Hinnant's `civil_from_days`).
pub fn civil_date(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Whether `entry` ran in `year`, local time. Entries without a timestamp can't say, so they don't.
pub fn in_year(entry: &Entry, year: i64, utc_offset: i64) -> bool {
    entry
        .timestamp
        .is_some_and(|ts| civil_date((ts + utc_offset).div_euclid(DAY)).0 == year)
}

/// 0 = Monday. 1970-01-01 was a Thursday.
pub fn weekday(days: i64) -> usize {
    (days + 3).rem_euclid(7) as usize
}

/// Skip git's global options (`-C <dir>`, `-c k=v`, `--no-pager`, ...).
fn git_subcommand<'a>(args: &[&'a str]) -> Option<&'a str> {
    let mut iter = args.iter();
    while let Some(&arg) = iter.next() {
        match arg {
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" => {
                iter.next();
            }
            a if a.starts_with('-') => {}
            a => return Some(a),
        }
    }
    None
}

fn is_force_flag(word: &str) -> bool {
    word == "-f" || word == "--force" || word.starts_with("--force-with-lease")
}

fn ranked(counts: HashMap<&str, usize>) -> Vec<(String, usize)> {
    let mut v: Vec<_> = counts
        .into_iter()
        .map(|(k, n)| (k.to_string(), n))
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v
}

fn ratio(part: usize, whole: usize) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64
    }
}

fn longest_run(days: &BTreeSet<i64>) -> usize {
    let (mut best, mut run, mut prev) = (0, 0, None);
    for &day in days {
        run = if prev == Some(day - 1) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(day);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::Shell;

    fn at(command: &str, timestamp: Option<i64>) -> Entry {
        Entry {
            command: command.to_string(),
            timestamp,
            shell: Shell::Bash,
            elapsed: None,
            paths: vec![],
        }
    }

    // 2025-11-24 00:00:00 UTC, a Monday
    const MIDNIGHT: i64 = 1_763_942_400;

    #[test]
    fn programs_skip_sudo_and_rank_by_count() {
        let s = compute(
            &[
                at("ls", None),
                at("sudo ls -la", None),
                at("cd /", None),
                at("   ", None),
            ],
            0,
        );
        assert_eq!(s.programs, [("ls".to_string(), 2), ("cd".to_string(), 1)]);
        assert_eq!(s.sudo, 1);
        assert_eq!(s.total, 4);
    }

    #[test]
    fn git_subcommands_and_force_pushes() {
        let s = compute(
            &[
                at("git -C repo status", None),
                at("git push --force", None),
                at("git push -f origin main", None),
                at("git push --force-with-lease", None),
                at("git push", None),
            ],
            0,
        );
        assert_eq!(s.git, [("push".to_string(), 4), ("status".to_string(), 1)]);
        assert_eq!(s.force_pushes, 3);
    }

    #[test]
    fn hours_and_night_owl_use_the_local_offset() {
        // 20:30 UTC is 02:00 in IST (+05:30).
        let ist = 5 * 3600 + 1800;
        let entries = [
            at("vim", Some(MIDNIGHT + 20 * 3600 + 1800)),
            at("ls", Some(MIDNIGHT + 6 * 3600)),
            at("pwd", None),
        ];
        let s = compute(&entries, ist);
        assert_eq!(s.hours[2], 1);
        assert_eq!(s.hours[11], 1);
        assert_eq!(s.timestamped, 2);
        assert!((s.night_owl - 0.5).abs() < 1e-9);
    }

    #[test]
    fn streak_counts_consecutive_days_only() {
        let days = [0, 1, 2, 5, 6];
        let entries: Vec<_> = days
            .iter()
            .map(|d| at("make", Some(MIDNIGHT + d * DAY + 60)))
            .collect();
        assert_eq!(compute(&entries, 0).longest_streak, 3);
    }

    #[test]
    fn pipes_ignore_logical_or() {
        let s = compute(
            &[
                at("ps aux | grep x | wc -l", None),
                at("make || true", None),
            ],
            0,
        );
        assert!((s.pipes_per_command - 1.0).abs() < 1e-9);
    }

    #[test]
    fn busiest_day_and_active_days_use_local_days() {
        let entries = [
            at("ls", Some(MIDNIGHT + 60)),
            at("ls", Some(MIDNIGHT + DAY + 60)),
            at("ls", Some(MIDNIGHT + DAY + 120)),
            at("ls", None),
        ];
        let s = compute(&entries, 0);
        assert_eq!(s.busiest_day, Some((MIDNIGHT / DAY + 1, 2)));
        assert_eq!(s.active_days, 2);
        // At UTC-2 the first command falls on the day before.
        assert_eq!(compute(&entries, -2 * 3600).active_days, 2);
    }

    #[test]
    fn dates_from_day_numbers() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(MIDNIGHT / DAY), (2025, 11, 24));
        assert_eq!(civil_date(11_016), (2000, 2, 29));
        assert_eq!(civil_date(-1), (1969, 12, 31));
        assert_eq!(weekday(0), 3); // Thursday
        assert_eq!(weekday(MIDNIGHT / DAY), 0); // Monday
    }

    #[test]
    fn sudo_retries_are_a_command_repeated_with_sudo() {
        let s = compute(
            &[
                at("apt install jq", None),
                at("sudo apt install jq", None),
                at("rm /etc/hosts", None),
                at("sudo rm /etc/hosts", None),
                at("apt update", None),
                at("sudo apt update", None),
                at("sudo ls", None),
                at("sudo sudo ls", None),
                at("make", None),
                at("sudo make install", None),
            ],
            0,
        );
        assert_eq!(s.sudo_retries, 3);
        assert_eq!(s.sudo_retry_top, Some(("apt".to_string(), 2)));
    }

    #[test]
    fn longest_running_command_needs_elapsed_times() {
        let mut slow = at("cargo build --release", None);
        slow.elapsed = Some(754);
        let mut quick = at("ls", None);
        quick.elapsed = Some(0);
        let s = compute(&[quick, slow, at("sleep 9999", None)], 0);
        assert_eq!(
            s.longest_running,
            Some(("cargo build --release".into(), 754))
        );
        assert_eq!(compute(&[at("ls", None)], 0).longest_running, None);
    }

    #[test]
    fn longest_command_counts_characters_not_bytes() {
        let s = compute(&[at("echo ééééé", None), at("echo abcdef", None)], 0);
        assert_eq!(s.longest_command.as_deref(), Some("echo abcdef"));
    }

    #[test]
    fn year_filter_uses_local_time_and_skips_untimed_entries() {
        // 2025-12-31 20:00 UTC is already 2026 in IST.
        let new_year_eve = at("ls", Some(1_767_211_200));
        assert!(in_year(&new_year_eve, 2025, 0));
        assert!(in_year(&new_year_eve, 2026, 5 * 3600 + 1800));
        assert!(!in_year(&at("ls", None), 2025, 0));
    }

    #[test]
    fn empty_history_is_all_zero() {
        assert_eq!(compute(&[], 0), Stats::default());
    }
}
