//! Calculates in a process of its own: Cortex's executable started with one argument, which
//! reads the sheets on standard input and writes the results on standard output. What a formula
//! does to it (an endless calculation, all the memory, a crash) stays there (design D1).
//!
//! A workbook from somebody else is read there too, by calamine, which builds much more than a
//! file holds (every cell between two that are far apart, each repeated one) and can panic. Only
//! Linux limits the memory of the process; elsewhere its time is limited.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Mutex, PoisonError};
use std::time::Duration;

use serde::{de::DeserializeOwned, Serialize};

use super::cells::formula_of;
use super::engine::{calculate as run, Formula, Rows};
use crate::chat::toolkit::office_import::xlsx;
use crate::support::archive::Refusal;

/// The argument that starts Cortex to calculate a sheet.
const ARGUMENT: &str = "--calculate-sheet";
/// Those that start it to read a workbook, for the model and to import it.
pub(in crate::chat::toolkit) const READ: &str = "--read-workbook";
pub(in crate::chat::toolkit) const IMPORT: &str = "--import-workbook";
/// All that the process gets of the app's environment: where a system finds its libraries, and the
/// time zone.
const KEPT: [&str; 4] = ["LD_LIBRARY_PATH", "PATH", "SystemRoot", "TZ"];
/// What the results come after: a test's own process writes other lines first.
const MARK: &[u8] = b"\ncortex-sheet:";

pub(in crate::chat) const MAX_CELLS: usize = 200_000;
pub(in crate::chat) const MAX_FORMULAS: usize = 20_000;
/// A spreadsheet's widest sheet.
const MAX_COLUMNS: usize = 16_384;
const TIME: Duration = Duration::from_secs(5);
const READING: Duration = Duration::from_secs(60);
/// The longest answer that is taken from the process.
const ANSWER: u64 = 128 << 20;
/// Long chains of formulas are followed on the stack.
const STACK: usize = 256 << 20;

/// Why a sheet was not calculated. The window has a sentence for each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum NotCalculated {
    TooLarge,
    TooSlow,
    /// The process ended without an answer.
    Failed,
}

impl NotCalculated {
    /// The sentence of an export that stops and of the assistant's result.
    pub(in crate::chat) fn sentence(self) -> &'static str {
        match self {
            Self::TooLarge => {
                "This sheet is too large to calculate: at most 200,000 cells and 20,000 formulas."
            }
            Self::TooSlow => "This sheet took too long to calculate.",
            Self::Failed => {
                "This sheet could not be calculated. One of its formulas may use an extreme value."
            }
        }
    }
}

/// Every formula of `sheets` with its result, in order. It waits for the other process, so call
/// it from a blocking task. Without formulas nothing is started.
pub(in crate::chat) fn calculate(sheets: &[Rows]) -> Result<Vec<Formula>, NotCalculated> {
    let names = super::workbook_names(sheets.iter().map(|(name, _)| name.as_str()));
    within(sheets, &names, TIME)
}

/// [`calculate`] for a workbook whose sheets are called `names`, which its formulas then use.
pub(super) fn calculate_as(
    sheets: &[Rows],
    names: &[String],
) -> Result<Vec<Formula>, NotCalculated> {
    within(sheets, names, TIME)
}

fn within(
    sheets: &[Rows],
    names: &[String],
    time: Duration,
) -> Result<Vec<Formula>, NotCalculated> {
    let cells = || sheets.iter().flat_map(|(_, rows)| rows).flatten();
    let formulas = cells().filter(|c| formula_of(c).is_some()).count();
    if formulas == 0 {
        return Ok(Vec::new());
    }
    let wide = |row: &Vec<String>| row.len() > MAX_COLUMNS;
    if formulas > MAX_FORMULAS
        || cells().count() > MAX_CELLS
        || sheets.iter().flat_map(|(_, rows)| rows).any(wide)
    {
        return Err(NotCalculated::TooLarge);
    }
    let input = serde_json::to_vec(&(sheets, names)).map_err(|_| NotCalculated::Failed)?;
    answered(ARGUMENT, input, time)
}

/// The places for processes that read a workbook: each may take gigabytes, so two run together
/// and the others wait. The app keeps one of these (`ChatState::part`).
#[derive(Default)]
pub struct Readers([Mutex<()>; 2]);

/// What the process answers about the workbook in `bytes`, started with [`READ`] or [`IMPORT`].
pub(in crate::chat::toolkit) fn workbook<T: DeserializeOwned>(
    readers: &Readers,
    argument: &str,
    bytes: &[u8],
) -> Result<T, Refusal> {
    let free = readers.0.iter().find_map(|place| place.try_lock().ok());
    let _turn = free.unwrap_or_else(|| readers.0[0].lock().unwrap_or_else(PoisonError::into_inner));
    answered(argument, bytes.to_vec(), READING).unwrap_or_else(|e| match e {
        NotCalculated::Failed => Err(Refusal::Unreadable),
        _ => Err(Refusal::TooLarge),
    })
}

fn answered<T: DeserializeOwned>(
    argument: &str,
    input: Vec<u8>,
    time: Duration,
) -> Result<T, NotCalculated> {
    said(&ask(argument, input, time)?)
}

/// The answer in what the process wrote, which is not trusted: it may be cut short.
fn said<T: DeserializeOwned>(output: &[u8]) -> Result<T, NotCalculated> {
    if output.len() as u64 >= ANSWER {
        return Err(NotCalculated::TooLarge);
    }
    let at = output
        .windows(MARK.len())
        .position(|w| w == MARK)
        .ok_or(NotCalculated::Failed)?;
    serde_json::from_slice(&output[at + MARK.len()..]).map_err(|_| NotCalculated::Failed)
}

fn start(argument: &str) -> std::io::Result<Child> {
    let mut command = tokio::process::Command::from(command(argument)?);
    crate::support::child::without_open_files(&mut command);
    let mut command = command.into_std();
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    let gigabytes = if argument == ARGUMENT { 1 } else { 2 };
    #[cfg(target_os = "linux")]
    crate::chat::sandbox::limit_memory_of(&mut command, gigabytes << 30);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command.spawn()
}

/// Starts the process, gives it `input` and returns what it writes.
fn ask(argument: &str, input: Vec<u8>, time: Duration) -> Result<Vec<u8>, NotCalculated> {
    let mut child = start(argument).map_err(|e| {
        log::warn!("a sheet could not be calculated: {e}");
        NotCalculated::Failed
    })?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let (done, answer) = mpsc::channel();
    let (_until_here, ended) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        // A process that ends early does not read it all; its answer says so.
        let size = input.len() as u64;
        let _ = stdin.map(|mut pipe| {
            let _ = pipe.write_all(&size.to_le_bytes());
            let _ = pipe.write_all(&input);
            // Open for as long as the answer is wanted: see `answer`.
            ended.recv()
        });
    });
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = stdout.map(|pipe| pipe.take(ANSWER).read_to_end(&mut out));
        let _ = done.send(read.is_some_and(|r| r.is_ok()).then_some(out));
    });
    let result = answer.recv_timeout(time);
    // Also when it answered: nothing it does after that is wanted.
    let _ = child.kill();
    let _ = child.wait();
    match result {
        Ok(out) => out.ok_or(NotCalculated::Failed),
        Err(_) => Err(NotCalculated::TooSlow),
    }
}

fn bare(program: std::path::PathBuf) -> Command {
    let mut command = Command::new(program);
    let kept = |name| Some((name, std::env::var_os(name)?));
    command.env_clear().envs(KEPT.into_iter().filter_map(kept));
    command
}

#[cfg(not(test))]
fn command(argument: &str) -> std::io::Result<Command> {
    // The running program itself, also after an update replaced its file.
    let program = if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        std::env::current_exe()?
    };
    let mut command = bare(program);
    command.arg(argument);
    Ok(command)
}

/// In tests the running program is the test's: it starts at the test that plays the process.
#[cfg(test)]
fn command(argument: &str) -> std::io::Result<Command> {
    let mut command = bare(std::env::current_exe()?);
    command
        .args(["--exact", tests::CHILD, "--nocapture", "--test-threads=1"])
        .env(tests::CHILD_VAR, argument);
    Ok(command)
}

/// Does what Cortex was started for with one of the arguments above; `None` to go on. It comes
/// before anything else at start: this process opens no data, no keychain and no window.
pub(crate) fn maybe_run() -> Option<i32> {
    answer(&std::env::args().nth(1)?)
}

/// Reads the input, does what `argument` asks and writes the answer; the exit code.
fn answer(argument: &str) -> Option<i32> {
    let job: fn(&[u8]) -> Option<Vec<u8>> = match argument {
        ARGUMENT => |input| {
            let (sheets, names): (Vec<Rows>, Vec<String>) = serde_json::from_slice(input).ok()?;
            serde_json::to_vec(&run(&sheets, &names).ok()?).ok()
        },
        READ => super::answer,
        IMPORT => xlsx::answer,
        _ => return None,
    };
    let (mut size, mut input) = ([0; 8], Vec::new());
    let mut stdin = std::io::stdin();
    let read = stdin.read_exact(&mut size).and_then(|()| {
        let size = u64::from_le_bytes(size);
        stdin.by_ref().take(size).read_to_end(&mut input)
    });
    if !read.is_ok_and(|read| read as u64 == u64::from_le_bytes(size)) {
        // The app ended meanwhile. Never `None`, which starts Cortex.
        return Some(1);
    }
    std::thread::spawn(|| {
        // The pipe closes when the app does: nothing stays running without it.
        let _ = std::io::stdin().read(&mut [0]);
        std::process::exit(1);
    });
    let calculated = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || job(&input))
        .ok()
        .and_then(|thread| thread.join().ok().flatten());
    let Some(out) = calculated else {
        return Some(1);
    };
    let mut stdout = std::io::stdout().lock();
    let written = stdout.write_all(MARK).and_then(|()| stdout.write_all(&out));
    Some(i32::from(written.and_then(|()| stdout.flush()).is_err()))
}

#[cfg(test)]
mod tests;
