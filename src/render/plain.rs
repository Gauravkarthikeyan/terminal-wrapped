//! Everything at once, no colour. Used with `--plain` and when stdout is a pipe.

use std::io::{self, Write};

use crate::report::Report;
use crate::spark;

use super::slides;

pub fn write(out: &mut impl Write, r: &Report) -> io::Result<()> {
    let s = &r.stats;
    for (path, n) in &r.sources {
        writeln!(out, "{n:>7} commands  {}", path.display())?;
    }
    writeln!(out)?;
    match r.year {
        Some(y) => writeln!(out, "{} commands in {y}", s.total)?,
        None => writeln!(
            out,
            "{} commands, {} with timestamps",
            s.total, s.timestamped
        )?,
    }
    writeln!(out, "top programs:")?;
    for (program, n) in s.programs.iter().take(5) {
        writeln!(out, "  {n:>6}  {program}")?;
    }
    if !s.git.is_empty() {
        let git: Vec<String> = s
            .git
            .iter()
            .take(3)
            .map(|(c, n)| format!("{c} ({n})"))
            .collect();
        writeln!(out, "git: {}", git.join(", "))?;
    }
    if let Some(peak) = r.peak_hour() {
        writeln!(out, "busiest hour: {peak:02}:00")?;
        writeln!(out, "  00 {} 23", spark::sparkline(&s.hours))?;
        writeln!(
            out,
            "night owl: {:.0}% of commands between 00:00 and 05:00",
            s.night_owl * 100.0
        )?;
        let days = if s.longest_streak == 1 { "day" } else { "days" };
        writeln!(out, "longest streak: {} {days}", s.longest_streak)?;
    }
    if let Some((day, n)) = s.busiest_day.filter(|_| s.active_days > 1) {
        writeln!(
            out,
            "most chaotic day: {} ({n} commands)",
            slides::date(day)
        )?;
    }
    if let Some(cmd) = &s.longest_command {
        writeln!(out, "longest command: {} characters", cmd.chars().count())?;
    }
    if let Some(c) = &r.compare {
        let change = s.total as f64 / c.previous_total as f64 - 1.0;
        writeln!(
            out,
            "vs {}: {:+.0}% commands ({} → {})",
            c.previous_year,
            change * 100.0,
            c.previous_total,
            s.total
        )?;
        if let Some((prog, before, now)) = &c.riser {
            writeln!(out, "  fastest riser: {prog} ({before} → {now})")?;
        }
        if let Some((prog, n)) = &c.newcomer {
            writeln!(out, "  new this year: {prog} ({n})")?;
        }
    }
    if let Some((cmd, secs)) = &s.longest_running {
        let program = cmd.split_whitespace().next().unwrap_or("");
        writeln!(out, "longest wait: {program}, {}", slides::duration(*secs))?;
    }
    if !s.paths.is_empty() {
        let list: Vec<String> = s
            .paths
            .iter()
            .take(3)
            .map(|(p, n)| format!("{p} ({n})"))
            .collect();
        writeln!(out, "most touched files: {}", list.join(", "))?;
    }
    if s.sudo_retries > 0 {
        writeln!(out, "forgot sudo: {} times", s.sudo_retries)?;
    }
    if !r.typos.is_empty() {
        let list: Vec<String> = r
            .typos
            .iter()
            .take(3)
            .map(|t| format!("{} → {} ({}x)", t.typed, t.meant, t.count))
            .collect();
        writeln!(out, "typos: {}", list.join(", "))?;
    }
    let v = &r.verdict;
    writeln!(out)?;
    writeln!(out, "you are {}", v.persona.name)?;
    writeln!(out, "  {}", v.persona.tagline)?;
    if !v.traits.is_empty() {
        let names: Vec<&str> = v.traits.iter().map(|p| p.name).collect();
        writeln!(out, "  with traces of: {}", names.join(", "))?;
    }
    writeln!(out)?;
    writeln!(
        out,
        "sudo: {}  force pushes: {}  pipes per command: {:.2}",
        s.sudo, s.force_pushes, s.pipes_per_command
    )
}
