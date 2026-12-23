//! `cp-instructions-report`: run the sequencer over a set of crease patterns
//! and write the report, the layer-order lists and the front and back pictures
//! of every finished form.
//!
//! The library reads no clock, file or environment variable; this binary
//! supplies all three.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use oristudio_fold::{CompletionLimits, FOLD_ENGINE_VERSION};
use oristudio_sequence::corpus::{Benchmark, CORPUS_VARIABLE, DecisionRun, SetRequest};
use oristudio_sequence::corpus_fs::{Corpus, PatternSource};
use oristudio_sequence::forms::DEFAULT_ORDERS;
use oristudio_sequence::harness::{
    PatternMeta, PatternOutcome, PatternRun, REPORT_VERSION, Report, RunConfig, run_text,
};
use oristudio_sequence::plan::TOOL_VERSION;
use oristudio_sequence::sequencer::{Clock, Limits};
use oristudio_sequence::{paint, report};
use serde_json::json;

const USAGE: &str = "\
usage: cp-instructions-report --set <benchmarks|broad|held-out|NAME... |FILE...> [options]

  --set            benchmarks, broad, held-out, benchmark names (kabuto crane frog-lily
                   modern) or .fold file paths
  --orders N       layer orders tried per pattern (default 16)
  --max-states N   states searched per order (default 20000)
  --time-limit S   seconds per order (default 60)
  --out DIR        output directory (default artifacts/cp-instructions/runs/<timestamp>-<set>)
  --corpus DIR     Flat-Folder's examples directory (default: $CP_INSTRUCTIONS_CORPUS)
  --no-pictures    skip the SVG pictures
  --decision-run   allow the held-out set: this run is the first decision run (spec 4, 8.3)
  --jobs N         patterns run side by side, broad set only (default 1); each pattern is
                   still deterministic, but its times are not comparable
";

struct Args {
    set: SetRequest,
    orders: usize,
    max_states: u64,
    time_limit: Duration,
    out: Option<PathBuf>,
    corpus: Option<PathBuf>,
    pictures: bool,
    decision_run: bool,
    workers: usize,
}

struct SystemClock(Instant);

impl Clock for SystemClock {
    fn now_ms(&self) -> f64 {
        self.0.elapsed().as_secs_f64() * 1000.0
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = parse(std::env::args().skip(1).collect())?;
    let repo_root = repo_root();
    let examples = args
        .corpus
        .clone()
        .or_else(|| std::env::var_os(CORPUS_VARIABLE).map(PathBuf::from));
    let corpus = Corpus::new(examples, repo_root.clone());
    let decision = args.decision_run.then(DecisionRun::declare);
    let resolved = corpus
        .resolve(&args.set, decision)
        .map_err(|error| error.to_string())?;

    let config = RunConfig {
        orders: args.orders,
        limits: Limits {
            max_states: args.max_states,
            time_budget: args.time_limit,
        },
        completion: CompletionLimits::default(),
    };
    if args.workers > 1 && args.set != SetRequest::Broad {
        return Err("--jobs is for the broad set only: benchmark and held-out runs go one at a time so the time gate means something".to_string());
    }
    let mut runs = run_sources(&resolved.sources, &config, args.workers.max(1));
    for missing in &resolved.missing {
        let meta = PatternMeta {
            name: missing.name.clone(),
            source: String::new(),
            published_orders: Benchmark::from_name(&missing.name)
                .and_then(Benchmark::published_orders),
            authored_order: None,
        };
        eprintln!("{}: missing ({})", missing.name, missing.reason);
        runs.push(PatternRun::missing(meta, missing.reason.clone()));
    }

    let out = args.out.clone().unwrap_or_else(|| {
        repo_root
            .join("artifacts/cp-instructions/runs")
            .join(format!("{}-{}", timestamp(), args.set.label()))
    });
    let report = Report {
        version: REPORT_VERSION,
        tool_version: TOOL_VERSION.to_string(),
        engine_version: FOLD_ENGINE_VERSION,
        move_search: oristudio_sequence::plan::MOVE_SEARCH,
        set: args.set.label(),
        orders_requested: args.orders,
        max_states: args.max_states,
        time_limit_ms: args.time_limit.as_millis() as u64,
        patterns: runs.iter().map(|run| run.report.clone()).collect(),
    };
    write_all(&out, &report, &runs, args.pictures)?;
    println!("{}", out.display());
    Ok(())
}

/// Run every source, `workers` at a time, reported in the sources' order.
fn run_sources(sources: &[PatternSource], config: &RunConfig, workers: usize) -> Vec<PatternRun> {
    let run_one = |source: &PatternSource| {
        let clock = SystemClock(Instant::now());
        let meta = PatternMeta {
            name: source.name.clone(),
            source: source.path.display().to_string(),
            published_orders: published_orders(source),
            authored_order: Benchmark::from_name(&source.name).and_then(Benchmark::authored_order),
        };
        let run = match std::fs::read_to_string(&source.path) {
            Ok(text) => run_text(meta, &text, config, &clock),
            Err(error) => PatternRun::missing(meta, error.to_string()),
        };
        eprintln!("{}: {}", source.name, outcome_line(&run));
        run
    };
    if workers <= 1 {
        return sources.iter().map(run_one).collect();
    }
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<PatternRun>>> =
        Mutex::new((0..sources.len()).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(source) = sources.get(i) else { break };
                    let run = run_one(source);
                    if let Ok(mut slots) = slots.lock() {
                        slots[i] = Some(run);
                    }
                }
            });
        }
    });
    slots
        .into_inner()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect()
}

fn published_orders(source: &PatternSource) -> Option<u64> {
    let named = Benchmark::from_name(&source.name).and_then(Benchmark::published_orders);
    source
        .published
        .as_ref()
        .and_then(|row| row.states)
        .or(named)
}

fn outcome_line(run: &PatternRun) -> String {
    match &run.report.outcome {
        PatternOutcome::Missing { reason } => format!("missing ({reason})"),
        PatternOutcome::Refused { refusal, .. } => format!("refused {}", refusal.code),
        PatternOutcome::Sequenced(s) => format!(
            "{} orders{}, best {}",
            s.count.orders,
            if s.count.exact { "" } else { " or more" },
            s.best
                .map_or("none".to_string(), |b| s.orders[b].index.to_string())
        ),
    }
}

fn write_all(
    out: &Path,
    report: &Report,
    runs: &[PatternRun],
    pictures: bool,
) -> Result<(), String> {
    create(out)?;
    write(
        &out.join("report.json"),
        &report::to_json(report).map_err(|e| e.to_string())?,
    )?;
    write(&out.join("report.md"), &report::to_markdown(report))?;

    for run in runs {
        let PatternOutcome::Sequenced(sequenced) = &run.report.outcome else {
            continue;
        };
        let name = &run.report.meta.name;
        let dir = out.join("orders").join(report::sanitize(name));
        create(&dir)?;
        let orders = json!({
            "pattern": name,
            "input_hash": sequenced.input_hash,
            "count": sequenced.count,
            "more_orders": sequenced.more_orders,
            "orders": sequenced
                .orders
                .iter()
                .map(|o| json!({ "index": o.index, "choice": o.choice, "authored": o.authored }))
                .collect::<Vec<_>>(),
        });
        write(
            &dir.join("orders.json"),
            &serde_json::to_string_pretty(&orders).map_err(|e| e.to_string())?,
        )?;
        if !pictures {
            continue;
        }
        for (order, stopped) in sequenced.orders.iter().zip(&run.stops) {
            let Some(state) = stopped else { continue };
            write(
                &out.join(report::stop_picture(name, order.index, "front")),
                &paint::front_svg(state),
            )?;
            write(
                &out.join(report::stop_picture(name, order.index, "back")),
                &paint::back_svg(state),
            )?;
        }
        for (order, form) in sequenced.orders.iter().zip(&run.forms) {
            let Some(form) = form else { continue };
            write(
                &dir.join(format!("order-{:02}.front.svg", order.index)),
                &paint::front_svg(&form.state),
            )?;
            write(
                &dir.join(format!("order-{:02}.back.svg", order.index)),
                &paint::back_svg(&form.state),
            )?;
        }
    }
    Ok(())
}

fn create(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| manifest.to_path_buf())
}

fn parse(argv: Vec<String>) -> Result<Args, String> {
    let mut args = Args {
        set: SetRequest::Benchmarks,
        orders: DEFAULT_ORDERS,
        max_states: Limits::default().max_states,
        time_limit: Limits::default().time_budget,
        out: None,
        corpus: None,
        pictures: true,
        decision_run: false,
        workers: 1,
    };
    let mut set_given = false;
    let mut it = argv.into_iter().peekable();
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--set" => {
                let mut words = Vec::new();
                while let Some(next) = it.peek() {
                    if next.starts_with("--") {
                        break;
                    }
                    words.extend(it.next());
                }
                args.set = parse_set(&words)?;
                set_given = true;
            }
            "--orders" => args.orders = number(&take(&mut it, "--orders")?)?,
            "--max-states" => args.max_states = number(&take(&mut it, "--max-states")?)?,
            "--time-limit" => {
                args.time_limit = Duration::from_secs_f64(number(&take(&mut it, "--time-limit")?)?)
            }
            "--out" => args.out = Some(PathBuf::from(take(&mut it, "--out")?)),
            "--corpus" => args.corpus = Some(PathBuf::from(take(&mut it, "--corpus")?)),
            "--no-pictures" => args.pictures = false,
            "--decision-run" => args.decision_run = true,
            "--jobs" => args.workers = number(&take(&mut it, "--jobs")?)?,
            "-h" | "--help" => return Err(USAGE.to_string()),
            other => return Err(format!("unknown argument {other}\n\n{USAGE}")),
        }
    }
    if !set_given {
        return Err(format!("--set is required\n\n{USAGE}"));
    }
    Ok(args)
}

fn take(it: &mut impl Iterator<Item = String>, name: &str) -> Result<String, String> {
    it.next().ok_or_else(|| format!("{name} needs a value"))
}

fn parse_set(words: &[String]) -> Result<SetRequest, String> {
    match words {
        [] => Err("--set needs a set or files".to_string()),
        [one] if one == "benchmarks" => Ok(SetRequest::Benchmarks),
        [one] if one == "broad" => Ok(SetRequest::Broad),
        [one] if one == "held-out" => Ok(SetRequest::HeldOut),
        _ => {
            let names: Option<Vec<Benchmark>> =
                words.iter().map(|w| Benchmark::from_name(w)).collect();
            Ok(match names {
                Some(names) => SetRequest::Named(names),
                None => SetRequest::Files(words.iter().map(PathBuf::from).collect()),
            })
        }
    }
}

fn number<T: std::str::FromStr>(text: &str) -> Result<T, String> {
    text.parse()
        .map_err(|_| format!("{text:?} is not a number"))
}

fn timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}
