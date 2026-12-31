//! Whether Aperio's core works on this tablet, before there is an app around it.
//!
//! Does with a database of its own what the app will do with yours, and says after each step how it
//! went. Everything it writes is in `aperio-probe-data` beside the program: it touches nothing
//! else, and deleting its folder removes it. Run a second time, also after a restart of the tablet,
//! it first looks whether what the last run wrote is still there.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{bail, ensure, Context};
use aperio_host::{HostEvent, HostObserver};
use aperio_remarkable::Engine;
use serde_json::{json, Value};

/// How the program starts itself to be killed while it writes.
const WRITER: &str = "--write-until-killed";
/// How many calendars the writer has made before it is killed.
const BEFORE_THE_KILL: usize = 40;
/// How many calendars are made to see how long one takes.
const WRITES: usize = 40;
const A_PAGE: &str = "https://aperiocal.app/";

type Said = anyhow::Result<String>;

struct Deaf;

impl HostObserver for Deaf {
    fn told(&self, _: HostEvent) {}
}

fn main() -> ExitCode {
    let mut arguments = std::env::args().skip(1);
    if arguments.next().as_deref() == Some(WRITER) {
        let dir = arguments.next().map(PathBuf::from);
        return match dir.context("no folder").and_then(|dir| write_on(&dir)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("{err:#}");
                ExitCode::FAILURE
            }
        };
    }
    let dir = match data_dir() {
        Ok(dir) => dir,
        Err(err) => {
            eprintln!("{err:#}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "Aperio probe {}, core {}",
        env!("CARGO_PKG_VERSION"),
        cal_core::VERSION
    );
    let steps: [(&str, fn(&Path) -> Said); 8] = [
        ("The tablet", the_tablet),
        ("Open the database", open),
        ("What the last run wrote", the_last_run),
        ("Write", write),
        ("Read while writing", read_while_writing),
        ("Killed while writing", killed_while_writing),
        ("Adapters", adapters),
        ("A page over HTTPS", a_page),
    ];
    let mut failed = 0;
    for (number, (name, step)) in (1..).zip(steps) {
        let began = Instant::now();
        let went = step(&dir);
        let took = began.elapsed().as_millis();
        match went {
            Ok(said) => println!("{number}. {name}: ok, {took} ms. {said}"),
            Err(err) => {
                failed += 1;
                println!("{number}. {name}: FAILED, {took} ms. {err:#}");
            }
        }
    }
    if failed == 0 {
        println!("All steps are ok.");
        ExitCode::SUCCESS
    } else {
        println!("{failed} steps failed.");
        ExitCode::FAILURE
    }
}

fn data_dir() -> anyhow::Result<PathBuf> {
    let program = std::env::current_exe()?;
    let beside = program.parent().context("the program is in no folder")?;
    Ok(beside.join("aperio-probe-data"))
}

fn opened(dir: &Path) -> anyhow::Result<Engine> {
    Engine::open(dir, Arc::new(Deaf))
}

/// The line of a file that begins with `key`, without it.
fn line_of(path: &str, key: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let rest = text.lines().find_map(|line| line.strip_prefix(key))?;
    Some(
        rest.trim_matches(|c: char| c == '"' || c == '=' || c == ':' || c.is_whitespace())
            .into(),
    )
}

/// What is there says itself; none of it is needed for the rest.
fn the_tablet(dir: &Path) -> Said {
    let mut said = String::new();
    let mut fact = |name: &str, value: Option<String>| {
        let value = value.unwrap_or_else(|| "unknown".into());
        write!(said, "{name}: {value}; ").expect("a string takes all");
    };
    let whole = |path: &str| {
        let text = std::fs::read_to_string(path).ok()?;
        Some(text.trim_matches(['\0', '\n']).to_owned())
    };
    fact(
        "machine",
        whole("/sys/devices/soc0/machine").or_else(|| whole("/proc/device-tree/model")),
    );
    fact("system", line_of("/etc/os-release", "PRETTY_NAME"));
    fact(
        "version",
        line_of("/etc/os-release", "IMG_VERSION").or_else(|| {
            line_of(
                "/usr/share/remarkable/update.conf",
                "REMARKABLE_RELEASE_VERSION",
            )
        }),
    );
    fact("kernel", whole("/proc/sys/kernel/osrelease"));
    fact("home", std::env::var("HOME").ok());
    fact("time zone", iana_time_zone::get_timezone().ok());
    fact("memory", line_of("/proc/meminfo", "MemTotal"));
    fact("free of it", line_of("/proc/meminfo", "MemAvailable"));
    std::fs::create_dir_all(dir)?;
    fact("the disk this is on", disk_of(dir));
    Ok(said.trim_end_matches("; ").to_owned() + ".")
}

/// Its file system and what is free, as `df` has it.
fn disk_of(dir: &Path) -> Option<String> {
    let dir = dir.canonicalize().ok()?;
    let mounts = std::fs::read_to_string("/proc/mounts").ok()?;
    let of_dir = mounts
        .lines()
        .filter_map(|line| {
            let mut words = line.split(' ').skip(1);
            Some((words.next()?, words.next()?))
        })
        .filter(|(at, _)| dir.starts_with(at))
        .max_by_key(|(at, _)| at.len());
    let (at, kind) = of_dir?;
    let df = Command::new("df").arg("-k").arg(&dir).output().ok()?;
    let df = String::from_utf8_lossy(&df.stdout);
    let free = df.lines().last()?.split_whitespace().rev().nth(2)?;
    Some(format!("{kind} at {at}, {free} kB free"))
}

fn open(dir: &Path) -> Said {
    let before = dir.join("aperio.sqlite").exists();
    let engine = opened(dir)?;
    let (mode, sqlite) = engine.host().db().with_conn(|conn| {
        let ask = |sql| conn.query_row(sql, [], |row| row.get::<_, String>(0));
        Ok::<_, anyhow::Error>((ask("PRAGMA journal_mode")?, ask("SELECT sqlite_version()")?))
    })?;
    ensure!(mode == "wal", "the journal is '{mode}', not 'wal'");
    let was = if before { "was there" } else { "is new" };
    let peak = line_of("/proc/self/status", "VmHWM").unwrap_or_else(|| "unknown".into());
    Ok(format!(
        "The database {was}. SQLite {sqlite} keeps a write-ahead log. Most memory so far: {peak}."
    ))
}

/// The ids noted as written, by this run and those before it.
fn noted(dir: &Path) -> anyhow::Result<Vec<String>> {
    match std::fs::read_to_string(dir.join("written.txt")) {
        Ok(text) => Ok(text.lines().map(str::to_owned).collect()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err.into()),
    }
}

fn note(dir: &Path, ids: &[String]) -> anyhow::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("written.txt"))?;
    for id in ids {
        writeln!(file, "{id}")?;
    }
    Ok(file.sync_all()?)
}

fn calendars(engine: &Engine) -> anyhow::Result<Vec<String>> {
    let rows = engine.call("list_calendars", &json!({}))?;
    let rows = rows.as_array().context("no list of calendars")?;
    Ok(rows
        .iter()
        .filter_map(|row| Some(row["id"].as_str()?.to_owned()))
        .collect())
}

/// Each calendar that was noted is there, and the database is sound.
fn all_there(dir: &Path) -> anyhow::Result<usize> {
    let engine = opened(dir)?;
    let there = calendars(&engine)?;
    let noted = noted(dir)?;
    let lost = noted.iter().filter(|id| !there.contains(id)).count();
    ensure!(lost == 0, "{lost} of {} calendars are lost", noted.len());
    let sound = engine.host().db().with_conn(|conn| {
        conn.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
    })?;
    ensure!(sound == "ok", "the database is damaged: {sound}");
    Ok(noted.len())
}

fn the_last_run(dir: &Path) -> Said {
    Ok(match all_there(dir)? {
        0 => "There was none.".into(),
        there => format!("All {there} calendars are still there."),
    })
}

fn make_calendar(engine: &Engine, name: &str) -> anyhow::Result<String> {
    let new = json!({ "new": { "kind": "calendars", "name": name } });
    let made: Value = engine.call("create_container", &new)?;
    let id = made["id"].as_str();
    Ok(id.with_context(|| format!("not made: {made}"))?.to_owned())
}

fn write(dir: &Path) -> Said {
    let engine = opened(dir)?;
    let mut slowest = Duration::ZERO;
    let mut ids = Vec::with_capacity(WRITES);
    let began = Instant::now();
    for n in 1..=WRITES {
        let at = Instant::now();
        ids.push(make_calendar(&engine, &format!("Written {n}"))?);
        slowest = slowest.max(at.elapsed());
    }
    let each = began.elapsed().as_millis() / WRITES as u128;
    note(dir, &ids)?;
    let slowest = slowest.as_millis();
    Ok(format!(
        "{WRITES} calendars, {each} ms each, the slowest {slowest} ms."
    ))
}

fn read_while_writing(dir: &Path) -> Said {
    let engine = opened(dir)?;
    let written = AtomicBool::new(false);
    let (ids, reads) = std::thread::scope(|scope| {
        let reader = scope.spawn(|| {
            let mut reads = Vec::new();
            while !written.load(Ordering::Relaxed) || reads.is_empty() {
                let at = Instant::now();
                calendars(&engine)?;
                reads.push(at.elapsed().as_millis());
            }
            anyhow::Ok(reads)
        });
        let ids: anyhow::Result<Vec<_>> = (1..=WRITES)
            .map(|n| make_calendar(&engine, &format!("Written beside a reader {n}")))
            .collect();
        written.store(true, Ordering::Relaxed);
        (ids, reader.join().expect("the reader does not panic"))
    });
    note(dir, &ids?)?;
    let reads = reads?;
    let slowest = reads.iter().max().copied().unwrap_or_default();
    Ok(format!(
        "Read {} times meanwhile, the slowest took {slowest} ms.",
        reads.len()
    ))
}

/// The side of [`killed_while_writing`] that is killed: names each calendar once it is written.
fn write_on(dir: &Path) -> anyhow::Result<()> {
    let engine = opened(dir)?;
    let mut out = std::io::stdout().lock();
    for n in 1.. {
        writeln!(
            out,
            "{}",
            make_calendar(&engine, &format!("Before the kill {n}"))?
        )?;
        out.flush()?;
    }
    Ok(())
}

fn killed_while_writing(dir: &Path) -> Said {
    let mut writer = Command::new(std::env::current_exe()?)
        .arg(WRITER)
        .arg(dir)
        .stdout(Stdio::piped())
        .spawn()?;
    let out = writer.stdout.take().context("the writer says nothing")?;
    let mut out = BufReader::new(out).lines();
    let mut ids: Vec<String> = out
        .by_ref()
        .take(BEFORE_THE_KILL)
        .collect::<Result<_, _>>()?;
    // At once and without a word to it, as the system does when memory runs out.
    writer.kill()?;
    writer.wait()?;
    // What it had still named before it was gone.
    ids.extend(out.map_while(Result::ok).filter(|id| !id.is_empty()));
    if ids.len() < BEFORE_THE_KILL {
        bail!("the writer ended by itself after {} calendars", ids.len());
    }
    note(dir, &ids)?;
    let there = all_there(dir)?;
    Ok(format!(
        "{} calendars written until then, all of them there afterwards; {there} in all.",
        ids.len()
    ))
}

fn adapters(dir: &Path) -> Said {
    let engine = opened(dir)?;
    let kinds = engine.call("list_adapter_kinds", &json!({ "lang": "en" }))?;
    let kinds = kinds.as_array().context("no list of adapters")?;
    let names: Vec<_> = kinds
        .iter()
        .filter_map(|kind| kind["name"].as_str())
        .collect();
    ensure!(!names.is_empty(), "none is named: {kinds:?}");
    Ok(format!("{}.", names.join(", ")))
}

/// The network, the clock and the certificates, as every provider needs them.
fn a_page(dir: &Path) -> Said {
    let engine = opened(dir)?;
    let status = engine.runtime().block_on(async {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()?;
        anyhow::Ok(client.get(A_PAGE).send().await?.status())
    })?;
    ensure!(status.is_success(), "{A_PAGE} answers {status}");
    Ok(format!("{A_PAGE} answers {status}."))
}
