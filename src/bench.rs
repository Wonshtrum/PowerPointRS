use std::fmt::Write;
use std::time::{Duration, Instant};

use powerpointrs::{
    runners::{checksum, Builder, ClickResult, DynRunner},
    scenario::{Case, Scenario},
    Color,
};

#[derive(Clone, Debug, Default)]
pub struct RunStats {
    pub setup_time: Duration,
    pub run_time: Duration,
    pub clicks: usize,
    pub updates: usize,
    pub halted_at: Option<usize>,
    pub iters: usize,
}

pub fn run<R: DynRunner + ?Sized>(runner: &mut R, scenario: &Scenario, case: &Case) -> RunStats {
    let mut stats = RunStats::default();
    let start = Instant::now();
    scenario.prepare(runner, case);
    let (x, y) = scenario.target.top_left();
    let iters0 = runner.iters();
    stats.setup_time = start.elapsed();
    let start = Instant::now();
    for _ in 0..scenario.clicks {
        match runner.click(x, y) {
            ClickResult::Continue => {}
            ClickResult::Update => stats.updates += 1,
            ClickResult::Halt => {
                stats.halted_at = Some(stats.clicks);
                break;
            }
        }
        stats.clicks += 1;
    }
    stats.run_time = start.elapsed();
    stats.iters = runner.iters() - iters0;
    stats
}

/// A scenario ready to be benchmarked
pub struct Job {
    pub name: String,
    pub scenario: Scenario,
    pub case: Case,
}

#[derive(Debug)]
pub struct Report {
    pub scenario: String,
    pub runner: &'static str,
    pub build_time: Duration,
    pub stats: RunStats,
    pub speedup: f64,
    pub checksum: u64,
    pub matches_reference: Option<bool>,
}

/// Every runner x every scenario. The first runner is the reference for the correctness column.
pub fn bench(
    runners: &[(&'static str, Builder)],
    jobs: impl Iterator<Item = Job>,
    quiet: bool,
) -> Vec<Report> {
    let mut reports = Vec::new();
    for Job {
        name: label,
        scenario,
        case,
    } in jobs
    {
        let mut reference = None;
        for (name, build) in runners {
            print!("Running {label} with {name}... ");
            _ = std::io::Write::flush(&mut std::io::stdout());
            let slide = scenario.slide.clone();
            let start = Instant::now();
            let mut runner = match build(slide, scenario.target.top_left()) {
                Ok(runner) => runner,
                Err(e) => {
                    println!("{e}");
                    continue;
                }
            };
            let build_time = start.elapsed();
            let stats = run(&mut *runner, &scenario, &case);
            let checksum = checksum(&*runner);
            let run_time = stats.run_time.as_secs_f64();
            let matches_reference = reference.map(|(r, _)| r == checksum);
            let speedup = reference.map_or(1., |(_, r)| r / run_time);
            reference.get_or_insert((checksum, run_time));
            reports.push(Report {
                scenario: label.clone(),
                runner: name,
                build_time,
                stats,
                speedup,
                checksum,
                matches_reference,
            });
            match matches_reference {
                None => {
                    println!("ref");
                    if !quiet {
                        println!("{}", runner.render_term(1., Color::WHITE));
                    }
                }
                Some(false) => {
                    println!("diff!");
                    if !quiet {
                        println!("{}", runner.render_term(1., Color::WRONG));
                    }
                }
                Some(true) => println!("ok"),
            }
        }
    }
    reports
}

#[derive(Debug, Clone, Copy)]
pub enum ReportFormat {
    Ascii,
    Svg,
    Csv,
}

#[allow(clippy::print_literal)]
pub fn render_ascii(reports: &[Report]) -> String {
    let width = reports
        .iter()
        .map(|r| r.scenario.len())
        .max()
        .unwrap_or(15)
        .max(15)
        + 1;
    let mut out = format!(
        "{:<width$} {:<15} {:>9} {:>10} {:>10} {:>11} {:>9} {:>9} {:>10} {:>10}  {}\n",
        "scenario",
        "runner",
        "build ms",
        "setup µs",
        "run ms",
        "ns/click",
        "speedup",
        "updates",
        "clicks",
        "hit-tests",
        "check",
    );
    for r in reports {
        let s = &r.stats;
        let per_click = s.run_time.as_nanos() as f64 / s.clicks.max(1) as f64;
        let check = match r.matches_reference {
            None => format!("ref {:08x}", r.checksum as u32),
            Some(true) => "ok".to_string(),
            Some(false) => "MISMATCH".to_string(),
        };
        _ = writeln!(
            out,
            "{:<width$} {:<15} {:>9.2} {:>10.0} {:>10.2} {:>11.0} {:>8.2}x {:>9} {:>10} {:>10}  {}",
            r.scenario,
            r.runner,
            r.build_time.as_secs_f64() * 1e3,
            s.setup_time.as_secs_f64() * 1e6,
            s.run_time.as_secs_f64() * 1e3,
            per_click,
            r.speedup,
            s.updates,
            s.clicks,
            s.iters,
            check
        );
    }
    out
}

pub fn render_csv(reports: &[Report]) -> String {
    let mut out = String::from("scenario, runner, build ms, setup µs, run ms, ns/click, speedup, updates, clicks, hit-tests, check\n");
    for r in reports {
        let s = &r.stats;
        let per_click = s.run_time.as_nanos() as f64 / s.clicks.max(1) as f64;
        let check = match r.matches_reference {
            None => format!("ref {:08x}", r.checksum as u32),
            Some(true) => "ok".to_string(),
            Some(false) => "MISMATCH".to_string(),
        };
        _ = writeln!(
            out,
            "{}, {}, {:.2}, {:.0}, {:.2}, {:.0}, {:.2}, {}, {}, {}, {}",
            r.scenario,
            r.runner,
            r.build_time.as_secs_f64() * 1e3,
            s.setup_time.as_secs_f64() * 1e6,
            s.run_time.as_secs_f64() * 1e3,
            per_click,
            r.speedup,
            s.updates,
            s.clicks,
            s.iters,
            check
        );
    }
    out
}

pub fn render_svg(reports: &[Report]) -> String {
    let ns = |r: &Report| r.stats.run_time.as_nanos() as f64 / r.stats.clicks.max(1) as f64;
    let max = reports.iter().map(ns).fold(10f64, f64::max).log2().ceil();
    let (left, plot, row) = (260., 520., 18.);
    let mut out = String::new();
    let mut y = 0.;
    let mut last = "";
    for r in reports {
        if r.scenario != last {
            last = &r.scenario;
            y += 8.;
            _ = write!(
                out,
                r#"<text x="8" y="{}" font-weight="bold">{last}</text>"#,
                y + 13.
            );
            y += row;
        }
        let (value, width) = (ns(r), ns(r).log2().max(1.) / max * plot);
        let color = if r.matches_reference == Some(false) {
            "#d33"
        } else {
            "#09f"
        };
        _ = write!(
            out,
            r#"<text x="{x}" y="{ty}" text-anchor="end">{name}</text><rect x="{left}" y="{y}" width="{width:.1}" height="14" fill="{color}"/><text x="{vx:.1}" y="{ty}">{value:.0}</text>"#,
            x = left - 8.,
            ty = y + 11.,
            name = r.runner,
            vx = left + width + 6.,
        );
        y += row;
    }
    let height = y + 10.;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="860" height="{height}" font-family="monospace" font-size="12"><rect width="100%" height="100%" fill="#fff"/>{out}</svg>"##
    )
}
