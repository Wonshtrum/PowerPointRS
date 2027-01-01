use std::{
    hash::{Hash, Hasher},
    io::{BufRead, Write},
    thread,
    time::Duration,
};

use clap::{Args, Parser, Subcommand};
use powerpointrs::{
    experiments::FAMILIES,
    runners::{self, checksum, ClickResult},
    scenario::{Case, Family, Scenario},
    Color,
};

use crate::bench::{self, Job, ReportFormat};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run headlessly and print the table (default: the full report)
    Bench {
        /// Family to run, all of them if omitted
        #[arg(num_args=0..)]
        families: Vec<String>,
        #[command(flatten)]
        options: Options,
        /// Runners to use (repeatable), all of them if omitted
        #[arg(short, long)]
        runner: Vec<String>,
        #[arg(short, long, default_value = "ascii", value_parser = parse_format)]
        format: ReportFormat,
        #[arg(short, long)]
        output: Option<String>,
        #[arg(short, long)]
        quiet: bool,
    },
    /// Check slide and runner behavior
    Check {
        /// Family to check
        family: String,
        #[arg(short = 'P', long)]
        preset: Option<usize>,
        #[arg(short, long = "param", num_args=1..)]
        params: Vec<String>,
        /// Runners to use (repeatable), all of them if omitted
        #[arg(short, long)]
        runner: Vec<String>,
        #[arg(short, long)]
        samples: Option<u64>,
        #[arg(short = 'S', long)]
        seed: Option<u64>,
        /// Check a single case
        #[arg(long, conflicts_with = "samples")]
        case: Option<String>,
        /// Compare with the first runner after every click (slow)
        #[arg(short, long)]
        lockstep: bool,
        #[arg(short, long)]
        verbose: bool,
    },
    /// Watch one scenario with one runner in the terminal
    Play {
        family: String,
        #[command(flatten)]
        options: Options,
        #[arg(short, long, default_value = "basic/raw")]
        runner: String,
        /// Skip clicks not tagged as "update"
        #[arg(short, long)]
        skip: bool,
        /// Time to wait between each click (waits for input if not set)
        #[arg(short, long, value_parser = parse_wait)]
        wait: Option<Duration>,
    },
    #[cfg(feature = "pptx_format")]
    /// Serialize a scenario slide to pptx
    Export {
        family: String,
        #[arg(short = 'P', long)]
        preset: Option<usize>,
        #[arg(short, long = "param", num_args=1..)]
        params: Vec<String>,
        #[arg(short, long, default_value = "out.pptx")]
        output: String,
    },
    /// List families, parameters and runners
    List,
}

#[derive(Args)]
struct Options {
    /// Preset for all parameters
    #[arg(short = 'P', long)]
    preset: Option<usize>,
    /// Parameter as name=value (repeatable)
    #[arg(short, long = "param", num_args=1..)]
    params: Vec<String>,
    /// Click count of each input, one digit per input
    #[arg(long)]
    case: Option<String>,
}

fn parse_wait(s: &str) -> Result<Duration, String> {
    s.strip_suffix("ms")
        .and_then(|n| n.parse().ok())
        .map(|n| Duration::from_millis(n))
        .ok_or_else(|| String::from("expected `<n>ms`"))
}

fn parse_format(f: &str) -> Result<ReportFormat, String> {
    match f {
        "ascii" => Ok(ReportFormat::Ascii),
        "csv" => Ok(ReportFormat::Csv),
        "svg" => Ok(ReportFormat::Svg),
        f => Err(format!("unknown format \"{f}\"")),
    }
}

fn family(name: &str) -> Result<&'static Family, String> {
    FAMILIES
        .iter()
        .find(|f| f.name == name)
        .ok_or_else(|| format!("unknown family `{name}`, see `list`"))
}

fn values(family: &Family, preset: usize, params: &[String]) -> Result<Vec<usize>, String> {
    let mut values = family
        .presets
        .get(preset)
        .ok_or_else(|| {
            let last = family.presets.len() - 1;
            format!("{} has presets 0 to {last}", family.name)
        })?
        .to_vec();
    for param in params {
        let (name, value) = param.split_once('=').ok_or("parameters are name=value")?;
        let i = family
            .params
            .iter()
            .position(|p| *p == name)
            .ok_or_else(|| format!("{} has no parameter `{name}`", family.name))?;
        values[i] = value
            .parse()
            .ok()
            .ok_or_else(|| format!("bad value for `{name}`"))?;
    }
    Ok(values)
}

fn job(family: &Family, values: &[usize], case: Option<&str>) -> Result<Job, String> {
    let scenario = (family.build)(values);
    let case = match case {
        None => scenario.default.clone(),
        Some(digits) => {
            let counts = digits
                .chars()
                .filter(|c| *c != '_')
                .map(|c| c.to_digit(10).map(|c| c as u8))
                .collect::<Option<Vec<_>>>()
                .ok_or("a case is made of digits")?;
            if counts.len() > scenario.inputs.len() {
                return Err(format!(
                    "the case doesn't fit the {} inputs",
                    scenario.inputs.len()
                ));
            }
            Case(counts)
        }
    };
    Ok(Job {
        name: family.label(values),
        scenario,
        case,
    })
}

fn select(names: &[String]) -> Result<Vec<(&'static str, runners::Builder)>, String> {
    let all = runners::all();
    if let Some(bad) = names
        .iter()
        .find(|n| !all.iter().any(|r| r.0 == n.as_str()))
    {
        return Err(format!("unknown runner `{bad}`, see `list`"));
    }
    Ok(all
        .into_iter()
        .filter(|r| names.is_empty() || names.iter().any(|n| n == r.0))
        .collect())
}

fn play(job: Job, runner: &str, skip: bool, wait: Option<Duration>) -> Result<(), String> {
    let (_, build) = select(&[runner.to_string()])?[0];
    let Job {
        name,
        scenario,
        case,
    } = job;
    let (x, y) = scenario.target.top_left();
    let mut runner = build(scenario.slide.clone(), (x, y))?;
    scenario.prepare(&mut *runner, &case);
    let mut lines = std::io::stdin().lock().lines();
    for click in 1..=scenario.clicks {
        let result = runner.click(x, y);
        let halted = matches!(result, ClickResult::Halt);
        if skip && !halted && click != scenario.clicks && !matches!(result, ClickResult::Update) {
            continue;
        }
        println!("\x1b[2J\x1b[H{}", runner.render_term(1., Color::WHITE));
        println!(
            "{name}, click {click}{}",
            if halted { ", halted" } else { "" }
        );
        if halted {
            break;
        }
        if let Some(delay) = wait {
            thread::sleep(delay);
        } else {
            println!("enter: continue, q: quit");
            match lines.next() {
                Some(Ok(line)) if line.trim() != "q" => {}
                _ => break,
            }
        }
    }
    Ok(())
}

pub fn check(
    name: &str,
    s: &Scenario,
    runners: &[(&str, runners::Builder)],
    case: Option<Case>,
    samples: Option<u64>,
    seed: Option<u64>,
    lockstep: bool,
    verbose: bool,
) -> Result<(), String> {
    println!("Scenario: {name}");
    let mut supported = Vec::new();
    for &(runner, build) in runners {
        match build(s.slide.clone(), s.target.top_left()) {
            Ok(_) => supported.push((runner, build)),
            Err(e) => println!("skipped {runner}: {e}"),
        }
    }
    let Some(&(ref_runner, ref_builder)) = supported.first() else {
        return Err("no runner can run this scenario".into());
    };
    if s.validate.is_none() {
        println!("no validator for this scenario, outputs are not checked");
    }
    if supported.len() < 2 {
        println!("only {ref_runner}: nothing to compare with");
        if s.validate.is_none() {
            return Err("nothing to check".into());
        }
    }

    let (cases, n): (Box<dyn Iterator<Item = Case> + '_>, u64) = match (case, samples) {
        (Some(mut case), _) => {
            case.0.resize(s.inputs.len(), 0);
            (Box::new(std::iter::once(case)), 1)
        }
        (None, Some(n)) => {
            let seed = seed.unwrap_or_else(|| {
                let mut h = std::hash::DefaultHasher::new();
                std::time::SystemTime::now().hash(&mut h);
                h.finish()
            });
            println!("Seed: {seed}");
            (Box::new(s.samples(seed, n)), n)
        }
        (None, None) => {
            let count = s
                .count()
                .ok_or("too many cases to try them all, use --samples")?;
            (Box::new((0..count).map(|i| s.case(i))), count)
        }
    };

    println!();
    for (i, case) in cases.enumerate() {
        println!("\x1b[1A\x1b[2Kcheck {}/{n}: {}", i + 1, case.short());
        let mut ref_checksum = None;
        for &(runner, build) in &supported {
            let mut r = build(s.slide.clone(), s.target.top_left())?;
            let mut other = match lockstep && runner != ref_runner {
                true => Some(ref_builder(s.slide.clone(), s.target.top_left())?),
                false => None,
            };
            let result = s.check(&mut *r, other.as_deref_mut().map(|r| r as _), &case);
            let checksum = checksum(&*r);
            ref_checksum.get_or_insert(checksum);
            if let Err(e) = result {
                println!("{}", r.render_term(1., Color::WRONG));
                return Err(format!("{runner} (reference {ref_runner})': {e}",));
            } else if ref_checksum != Some(checksum) {
                println!("{runner} (reference {ref_runner}): mismatch");
                println!("{}", r.render_term(1., Color::WRONG));
            } else if verbose && runner == ref_runner {
                println!("{}", r.render_term(1., Color::WHITE));
            }
        }
    }
    Ok(())
}

#[cfg(feature = "pptx_format")]
fn export(job: Job, output: &str) -> Result<(), String> {
    use powerpointrs::{package::Deck, Effect};
    let timeline = &job.scenario.slide.timeline;
    let marks = std::iter::once(&timeline.main_context)
        .chain(&timeline.contexts)
        .flat_map(|c| &c.animations)
        .any(|a| {
            matches!(
                a.effect,
                Effect::SlideOut {
                    complete: false,
                    ..
                }
            )
        });
    if marks {
        return Err(format!("unsupported: {} uses `Mark`", job.name));
    }
    Deck::from(job.scenario.slide)
        .save(output)
        .map_err(|e| e.to_string())?;
    println!("wrote {output}");
    Ok(())
}

fn execute(command: Command) -> Result<(), String> {
    match command {
        Command::Bench {
            families,
            options,
            runner,
            format,
            output,
            quiet,
        } => {
            let runners = select(&runner)?;
            let plain =
                options.preset.is_none() && options.params.is_empty() && options.case.is_none();
            let all_presets = |f: &'static Family| f.presets.iter().map(move |v| (f, v.to_vec()));
            let jobs: Vec<(&Family, Vec<usize>)> = match families.as_slice() {
                [name] if !plain => {
                    let f = family(name)?;
                    vec![(f, values(f, options.preset.unwrap_or(0), &options.params)?)]
                }
                _ if !plain => return Err("--param and --case need a exactly one family".into()),
                [] if options.params.is_empty() && options.case.is_none() => {
                    FAMILIES.iter().flat_map(all_presets).collect()
                }
                names => names
                    .iter()
                    .map(String::as_str)
                    .map(family)
                    .collect::<Result<Vec<_>, _>>()?
                    .into_iter()
                    .flat_map(all_presets)
                    .collect(),
            };
            // check the case before anything runs
            if let (Some(case), Some((f, v))) = (&options.case, jobs.first()) {
                job(f, v, Some(case))?;
            }
            let case = options.case.as_deref();
            let jobs = jobs
                .iter()
                .map(|(f, v)| job(f, v, case).expect("checked above"));

            let reports = bench::bench(&runners, jobs, quiet);
            let render = match format {
                ReportFormat::Ascii => bench::render_ascii(&reports),
                ReportFormat::Csv => bench::render_csv(&reports),
                ReportFormat::Svg => bench::render_svg(&reports),
            };
            if let Some(path) = output {
                let mut file = std::fs::File::create(path).unwrap();
                file.write_all(render.as_bytes()).unwrap();
            } else {
                println!("{render}");
            }
            Ok(())
        }
        Command::Check {
            family: name,
            preset,
            params,
            runner,
            samples,
            seed,
            case,
            lockstep,
            verbose,
        } => {
            let f = family(&name)?;
            let v = values(f, preset.unwrap_or(0), &params)?;
            let Job {
                name,
                scenario,
                case: parsed,
            } = job(f, &v, case.as_deref())?;
            check(
                &name,
                &scenario,
                &select(&runner)?,
                case.map(|_| parsed),
                samples,
                seed,
                lockstep,
                verbose,
            )
        }
        Command::Play {
            family: name,
            options,
            runner,
            skip,
            wait,
        } => {
            let f = family(&name)?;
            let v = values(f, options.preset.unwrap_or(0), &options.params)?;
            play(job(f, &v, options.case.as_deref())?, &runner, skip, wait)
        }
        #[cfg(feature = "pptx_format")]
        Command::Export {
            family: name,
            preset,
            params,
            output,
        } => {
            let f = family(&name)?;
            let v = values(f, preset.unwrap_or(0), &params)?;
            export(job(f, &v, None)?, &output)
        }
        Command::List => {
            println!("families:");
            for f in FAMILIES {
                println!("  {}:", f.name);
                for preset in f.presets {
                    let preset = f
                        .params
                        .iter()
                        .zip(*preset)
                        .map(|(n, v)| format!("{n}={v}"))
                        .collect::<Vec<_>>()
                        .join(" ");
                    println!("    {preset}");
                }
            }
            println!("runners:");
            for (name, _) in runners::all() {
                println!("  {name}");
            }
            Ok(())
        }
    }
}

pub fn main() {
    let command = Cli::parse().command.unwrap_or(Command::Bench {
        families: Vec::new(),
        options: Options {
            preset: None,
            params: Vec::new(),
            case: None,
        },
        runner: Vec::new(),
        format: ReportFormat::Ascii,
        output: None,
        quiet: false,
    });
    if let Err(e) = execute(command) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
