//! Runs one command to its end, reads its output and stops it with everything it started.

use super::refusals::timed_out;
use crate::support::child::gone;
use crate::tools::child_process::{background_command, not_wrapped, ChildWrapper};
use crate::tools::error::ToolError;
use cortex_machines::task_shell::Keeper;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::process::Command;
use tokio::time::timeout;

/// How long a command's output is still read after its shell ended: a job it left in the
/// background (`server &`) keeps the pipes open, and the call must not wait for that job.
const DRAIN_MS: u64 = 400;
/// What the model reads, after the command's own stderr, when the command left a job behind.
const LEFT_BEHIND: &str = "\n[A process this command left in the background was still attached \
    to the command's output, so it was stopped when the command ended. To leave one running, \
    send its output to a file: `cmd > cmd.log 2>&1 &`.]";

/// Runs `process` to its end or its time limit, stopping its whole process tree on a timeout.
/// The output read until then is not lost: the error carries its end, with what to do next
/// (change `harness-uplift-1`). A job the command left in the background does not hold the call:
/// once the shell has ended, what is still to read gets [`DRAIN_MS`]; a job that still holds
/// the output then is stopped, and the result says so ([`LEFT_BEHIND`]).
pub(super) async fn execute(
    mut process: Command,
    timeout_ms: u64,
    linked: Option<&cortex_machines::task_shell::Linked>,
    keeper: Option<&Arc<Keeper>>,
) -> Result<(std::process::ExitStatus, Vec<u8>, Vec<u8>), ToolError> {
    // Match Command::output's stdio defaults while retaining the process wrappers. A turn the
    // user stops drops this call: its shell must not run on. An isolated command has a keeper,
    // which ends it then, and its input and process group are the keeper's.
    process.stdout(Stdio::piped()).stderr(Stdio::piped());
    let started = match keeper {
        Some(_) => not_wrapped(process).spawn(),
        None => {
            process.stdin(Stdio::null()).kill_on_drop(true);
            background_command(process).spawn()
        }
    };
    let mut child = started.map_err(|e| ToolError::ExecutionFailed(e.to_string()))?;
    let mut stdout_pipe = child
        .stdout()
        .take()
        .ok_or_else(|| ToolError::ExecutionFailed("stdout pipe unavailable".into()))?;
    let mut stderr_pipe = child
        .stderr()
        .take()
        .ok_or_else(|| ToolError::ExecutionFailed("stderr pipe unavailable".into()))?;
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    // Retain the wrapper so timeout and output errors can both stop the process tree.
    let result = {
        // Both pipes are read while the command runs; what they got stays in the buffers when
        // the reading is given up.
        let read = async {
            tokio::try_join!(
                stdout_pipe.read_to_end(&mut stdout),
                stderr_pipe.read_to_end(&mut stderr),
            )
            .map(|_| ())
        };
        tokio::pin!(read);
        let waited = timeout(Duration::from_millis(timeout_ms), async {
            let mut read_all = false;
            let status = loop {
                tokio::select! {
                    done = &mut read, if !read_all => {
                        done?;
                        read_all = true;
                    }
                    status = child.wait() => break status?,
                    _ = tokio::time::sleep(Duration::from_millis(100)), if linked.is_some() => {
                        if let Some(view) = linked {
                            view.check_space()?;
                        }
                    }
                }
            };
            let left_behind = !read_all
                && timeout(Duration::from_millis(DRAIN_MS), &mut read)
                    .await
                    .is_err();
            Ok::<_, std::io::Error>((status, left_behind))
        })
        .await;
        match waited {
            Ok(Ok(status)) => Ok(status),
            Ok(Err(error)) => Err(error.to_string()),
            Err(_) => Err(String::new()),
        }
    };
    match result {
        Ok((status, left_behind)) => {
            if left_behind {
                // What it left would lose its output with this call, and fail at its next
                // line: it is stopped, and the model is told how to leave one running.
                let _ = stop(child.as_mut(), keeper).await;
                stderr.extend_from_slice(LEFT_BEHIND.as_bytes());
            }
            Ok((status, stdout, stderr))
        }
        Err(error) => {
            let error = if error.is_empty() {
                timed_out(timeout_ms, &stdout, &stderr)
            } else {
                error
            };
            stop(child.as_mut(), keeper).await.map_err(|e| {
                ToolError::ExecutionFailed(format!("{error}; failed to stop process tree: {e}"))
            })?;
            Err(ToolError::ExecutionFailed(error))
        }
    }
}

/// Ends the command with everything it started. A container's client ends by itself, once the
/// container is gone.
async fn stop(child: &mut dyn ChildWrapper, keeper: Option<&Arc<Keeper>>) -> std::io::Result<()> {
    if let Some(keeper) = keeper {
        keeper.stop();
        gone(keeper).await;
    }
    Box::into_pin(child.kill()).await
}
