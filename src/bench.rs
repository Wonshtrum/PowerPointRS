use std::time::{Duration, Instant};

use powerpointrs::{
    experiments,
    render::Canvas,
    runners::{Builder, ClickResult, DynRunner},
    Color, Slide,
};

#[derive(Clone, Debug)]
pub struct Script {
    pub target: (f32, f32),
    pub setup: Vec<(f32, f32)>,
    pub steps: usize,
}

#[derive(Clone, Debug, Default)]
pub struct RunStats {
    pub setup_time: Duration,
    pub run_time: Duration,
    pub clicks: usize,
    pub updates: usize,
    pub halted_at: Option<usize>,
    pub iters: usize,
}

pub fn run<R: DynRunner + ?Sized>(runner: &mut R, script: &Script) -> RunStats {
    let mut stats = RunStats::default();
    let start = Instant::now();
    for &(x, y) in &script.setup {
        if let ClickResult::Halt = runner.click(x, y) {
            stats.halted_at = Some(stats.clicks);
            break;
        }
        stats.clicks += 1;
    }
    let (x, y) = script.target;
    let iters0 = runner.iters();
    stats.setup_time = start.elapsed();
    if stats.halted_at.is_none() {
        let start = Instant::now();
        for _ in 0..script.steps {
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
    }
    stats.iters = runner.iters() - iters0;
    stats
}

pub struct Scenario {
    pub name: String,
    pub slide: Slide,
    pub script: Script,
}

pub fn rule110(rows: usize, cols: usize) -> Scenario {
    let slide = experiments::rule110(rows, cols);
    let width = slide.width;
    let setup = vec![
        (15., 15.), // trigger main
        // set rule 110 (0b01101110)
        (22., 4.),
        (26., 4.),
        (34., 4.),
        (38., 4.),
        (42., 4.),
        // set initial state
        (width, 10.),
    ];
    Scenario {
        name: format!("rule110 {rows}x{cols}"),
        slide,
        script: Script {
            target: (0., 20.),
            setup,
            // same ratio as the original bin (26500 clicks for 60x60)
            steps: rows * cols * 26500 / 3600,
        },
    }
}
pub fn cpu(n_bytes: usize) -> Scenario {
    let slide = experiments::cpu(n_bytes);
    let mut setup = vec![
        (3., 3.), //trigger main
    ];
    let bytes = [
        0b1101000, 5, // LDX #
        0b1101001, 6, // LDY #
        0b1110000, 8,         // JMP .test
        0b1000011, // dec Y
        0b11010,   // add X
        0b1100001, // test Y
        0b1110111, 6,         // BNE
        0b1001000, // KEY
    ];
    for (i, byte) in bytes.iter().enumerate() {
        for j in 0..8 {
            if (byte >> j) & 1 == 1 {
                let (x, y) = (14 + i * 6, 37 + 2 * j);
                setup.push((x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }
    Scenario {
        name: format!("cpu {n_bytes}"),
        slide,
        script: Script {
            target: (0., 10.),
            setup,
            steps: 5400,
        },
    }
}

type ScenarioFn = fn() -> Scenario;
pub fn scenarios() -> Vec<ScenarioFn> {
    vec![
        || rule110(20, 20),
        || rule110(40, 40),
        || rule110(60, 60),
        || rule110(120, 120),
        || cpu(16),
        || cpu(64 * 1024),
    ]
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

fn checksum(runner: &dyn DynRunner) -> (Canvas, u64) {
    // FNV-1a over the final frame
    let canvas = runner.render_flat(1., Color::WHITE);
    let mut h = 0xcbf29ce484222325u64;
    for p in &canvas.pixels {
        for b in [p.r, p.g, p.b] {
            h = (h ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    (canvas, h)
}

/// Every runner x every scenario. The first runner is the reference for the correctness column.
pub fn bench(runners: &[(&'static str, Builder)], scenarios: &[ScenarioFn]) -> Vec<Report> {
    let mut reports = Vec::new();
    for scenario in scenarios {
        let scenario = scenario();
        let mut reference = None;
        for (name, build) in runners {
            print!("Running {} with {name}... ", scenario.name);
            _ = std::io::Write::flush(&mut std::io::stdout());
            let slide = scenario.slide.clone();
            let start = Instant::now();
            let mut runner = build(slide, scenario.script.target).unwrap();
            let build_time = start.elapsed();
            let stats = run(&mut *runner, &scenario.script);
            let (canvas, checksum) = checksum(&*runner);
            let run_time = stats.run_time.as_secs_f64();
            let matches_reference = reference.map(|(r, _)| r == checksum);
            let speedup = reference.map_or(1., |(_, r)| r / run_time);
            reference.get_or_insert((checksum, run_time));
            reports.push(Report {
                scenario: scenario.name.clone(),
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
                    println!("{}", runner.render_term(1., Color::WHITE));
                }
                Some(false) => {
                    println!("diff!\n{canvas}");
                    println!("{}", runner.render_term(1., Color::WHITE));
                }
                Some(true) => println!("ok"),
            }
        }
    }
    reports
}

#[allow(clippy::print_literal)]
pub fn print(reports: &[Report]) {
    println!(
        "{:<16} {:<15} {:>9} {:>10} {:>10} {:>11} {:>9} {:>9} {:>10} {:>10}  {}",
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
        "check"
    );
    for r in reports {
        let s = &r.stats;
        let per_click = s.run_time.as_nanos() as f64 / s.clicks.max(1) as f64;
        let check = match r.matches_reference {
            None => format!("ref {:08x}", r.checksum as u32),
            Some(true) => "ok".to_string(),
            Some(false) => "MISMATCH".to_string(),
        };
        println!(
            "{:<16} {:<15} {:>9.2} {:>10.0} {:>10.2} {:>11.0} {:>8.2}x {:>9} {:>10} {:>10}  {}",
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
}
