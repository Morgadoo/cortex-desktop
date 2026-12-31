//! Calculates in a process of its own: Cortex's executable started with one argument, which
//! reads the sheets on standard input and writes the results on standard output. What a formula
//! does to it (an endless calculation, all the memory, a crash) stays there (design D1).

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde::Serialize;

use super::cells::formula_of;
use super::engine::{calculate as run, Formula, Rows};

/// The argument that starts Cortex to calculate a sheet.
const ARGUMENT: &str = "--calculate-sheet";
/// What the results come after: a test's own process writes other lines first.
const MARK: &[u8] = b"\ncortex-sheet:";

pub(in crate::chat) const MAX_CELLS: usize = 200_000;
pub(in crate::chat) const MAX_FORMULAS: usize = 20_000;
/// A spreadsheet's widest sheet.
const MAX_COLUMNS: usize = 16_384;
const TIME: Duration = Duration::from_secs(5);
#[cfg(target_os = "linux")]
const MEMORY: u64 = 1 << 30;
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
    let output = ask(input, time)?;
    let at = output
        .windows(MARK.len())
        .position(|w| w == MARK)
        .ok_or(NotCalculated::Failed)?;
    serde_json::from_slice(&output[at + MARK.len()..]).map_err(|_| NotCalculated::Failed)
}

/// Starts the process, gives it `input` and returns what it writes.
fn ask(input: Vec<u8>, time: Duration) -> Result<Vec<u8>, NotCalculated> {
    let failed = |e: std::io::Error| {
        log::warn!("a sheet could not be calculated: {e}");
        NotCalculated::Failed
    };
    let mut command = command().map_err(failed)?;
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    crate::chat::sandbox::limit_memory_of(&mut command, MEMORY);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = command.spawn().map_err(failed)?;
    let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
    let (done, answer) = mpsc::channel();
    std::thread::spawn(move || {
        // A process that ends early does not read it all; its answer says so.
        let _ = stdin.map(|mut pipe| pipe.write_all(&input));
    });
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = stdout.map(|mut pipe| pipe.read_to_end(&mut out));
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

#[cfg(not(test))]
fn command() -> std::io::Result<Command> {
    // The running program itself, also after an update replaced its file.
    let program = if cfg!(target_os = "linux") {
        "/proc/self/exe".into()
    } else {
        std::env::current_exe()?
    };
    let mut command = Command::new(program);
    command.arg(ARGUMENT);
    Ok(command)
}

/// In tests the running program is the test's: it starts at the test that plays the process.
#[cfg(test)]
fn command() -> std::io::Result<Command> {
    let mut command = Command::new(std::env::current_exe()?);
    command
        .args(["--exact", tests::CHILD, "--nocapture", "--test-threads=1"])
        .env(tests::CHILD_VAR, ARGUMENT);
    Ok(command)
}

/// Calculates and exits when Cortex was started for it; `None` to go on. It comes before
/// anything else at start: this process opens no data, no keychain and no window.
pub(crate) fn maybe_run() -> Option<i32> {
    (std::env::args().nth(1).as_deref() == Some(ARGUMENT)).then(answer)
}

/// Reads the sheets, calculates them and writes the results; the exit code.
fn answer() -> i32 {
    let mut input = Vec::new();
    if std::io::stdin().read_to_end(&mut input).is_err() {
        return 1;
    }
    let work = move || {
        let (sheets, names): (Vec<Rows>, Vec<String>) = serde_json::from_slice(&input).ok()?;
        let formulas = run(&sheets, &names).ok()?;
        serde_json::to_vec(&formulas).ok()
    };
    let calculated = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(work)
        .ok()
        .and_then(|thread| thread.join().ok().flatten());
    let Some(out) = calculated else { return 1 };
    let mut stdout = std::io::stdout().lock();
    let written = stdout.write_all(MARK).and_then(|()| stdout.write_all(&out));
    i32::from(written.and_then(|()| stdout.flush()).is_err())
}

#[cfg(test)]
mod tests;
