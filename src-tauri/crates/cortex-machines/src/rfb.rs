//! The rules of the agent's live screen (roadmap R6.5 and R6.6, report 07 §6.5 and §8), without
//! sockets: who may open the stream ([`check_request`]) and what of the viewer's bytes may reach
//! the machine ([`Filter`]). The app runs the sockets (`toolkit/machines/stream.rs`).
//!
//! The window's viewer (noVNC) cannot be trusted to keep its hands off: the bridge reads the RFB
//! protocol (RFC 6143) the viewer sends and forwards only what a viewer needs to receive the
//! screen, plus the person's keys and pointer while the person holds the machine (R6.6; the app
//! asks [`crate::policy::forwards_input`] for each message). Clipboard, power and screen-size
//! messages are dropped in every case; a message it cannot read ends the stream, since an unknown
//! message has no known length and cannot be skipped safely.

/// Why a WebSocket handshake was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The path is not this session's.
    Path,
    /// No token, or a different one.
    Token,
    /// No `Origin`, or not the app's own window.
    Origin,
}

/// Checks a handshake: `target` is the request's path and query, `origin` its `Origin` header.
/// Accepts only `path?token=<token>` from one of `origins`. The token is compared in constant
/// time, so its bytes cannot be guessed one by one from how long a refusal takes.
pub fn check_request(
    target: &str,
    origin: Option<&str>,
    path: &str,
    token: &str,
    origins: &[&str],
) -> Result<(), Refusal> {
    let (asked, query) = target.split_once('?').unwrap_or((target, ""));
    if asked != path {
        return Err(Refusal::Path);
    }
    let given = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("token="))
        .unwrap_or("");
    if token.is_empty() || !same(given.as_bytes(), token.as_bytes()) {
        return Err(Refusal::Token);
    }
    match origin {
        Some(o) if origins.contains(&o) => Ok(()),
        _ => Err(Refusal::Origin),
    }
}

/// Equal bytes, in a time that depends only on the lengths.
fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Why the viewer's stream was ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RfbError {
    /// The version line is not RFB 3.x.
    Version,
    /// The viewer chose a security type other than None (the machine's Xvnc offers only None).
    Security(u8),
    /// A message type this bridge does not know.
    Unknown(u8),
    /// A message larger than any viewer sends.
    TooLarge,
}

impl std::fmt::Display for RfbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RfbError::Version => write!(f, "not an RFB 3.x viewer"),
            RfbError::Security(t) => write!(f, "security type {t} is not allowed"),
            RfbError::Unknown(t) => write!(f, "unknown message type {t}"),
            RfbError::TooLarge => write!(f, "message too large"),
        }
    }
}

impl std::error::Error for RfbError {}

/// Pseudo-encodings that turn on input extensions: QEMU extended keys, XVP (shutdown and
/// reboot), extended mouse buttons (which change a pointer event's length) and the extended
/// clipboard. Removed from SetEncodings, so the machine never expects those messages.
const INPUT_ENCODINGS: [i32; 4] = [-258, -309, -316, 0xC0A1_E5CEu32 as i32];

/// The longest clipboard text skipped before the stream is ended.
const CUT_TEXT_LIMIT: usize = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// "RFB 003.00x\n" (12 bytes).
    Version,
    /// One byte, the chosen security type (3.7 and 3.8 only).
    Security,
    /// One byte, the shared flag.
    ClientInit,
    Messages,
}

/// The viewer→machine filter of one stream. Feed it the bytes as they come, in any pieces; it
/// returns what may go to the machine.
#[derive(Debug)]
pub struct Filter {
    stage: Stage,
    pending: Vec<u8>,
    /// Keys forwarded down and not yet up (keysyms).
    keys: Vec<u32>,
    /// The buttons forwarded down, and where the pointer was last forwarded.
    buttons: u8,
    at: (u16, u16),
}

impl Default for Filter {
    fn default() -> Self {
        Filter {
            stage: Stage::Version,
            pending: Vec::new(),
            keys: Vec::new(),
            buttons: 0,
            at: (0, 0),
        }
    }
}

/// What one [`Filter::feed`] gives.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Fed {
    /// The bytes that may go to the machine.
    pub out: Vec<u8>,
    /// The person pressed a key, a button or the wheel (forwarded or not). A bare pointer move is
    /// not input: the viewer sends one whenever the mouse crosses the screen.
    pub input: bool,
}

/// A key or pointer message the person sent.
enum Seen {
    Key { down: bool, sym: u32 },
    Pointer { buttons: u8, x: u16, y: u16 },
}

/// What to do with one whole message.
enum Step {
    /// Not all of it has arrived.
    Wait,
    Forward(usize),
    Drop(usize),
    /// Forward these bytes instead of the message's `usize` bytes.
    Replace(usize, Vec<u8>),
}

impl Filter {
    /// The bytes of `input` (after what came before) that may reach the machine, or why the
    /// stream must end. `forward_input`: the person holds the machine, so their keys and pointer
    /// go through too.
    pub fn feed(&mut self, input: &[u8], forward_input: bool) -> Result<Fed, RfbError> {
        self.pending.extend_from_slice(input);
        let mut fed = Fed::default();
        loop {
            let (step, seen) = self.step()?;
            if let Some(seen) = &seen {
                fed.input |= match *seen {
                    Seen::Key { down, .. } => down,
                    Seen::Pointer { buttons, .. } => buttons != 0,
                };
            }
            let step = match (step, seen) {
                (Step::Drop(n), Some(seen)) if forward_input => {
                    self.hold(seen);
                    Step::Forward(n)
                }
                (step, _) => step,
            };
            let used = match step {
                Step::Wait => break,
                Step::Forward(n) => {
                    fed.out.extend_from_slice(&self.pending[..n]);
                    n
                }
                Step::Drop(n) => n,
                Step::Replace(n, bytes) => {
                    fed.out.extend(bytes);
                    n
                }
            };
            self.pending.drain(..used);
        }
        Ok(fed)
    }

    /// Remembers what a forwarded key or pointer message holds down.
    fn hold(&mut self, seen: Seen) {
        match seen {
            Seen::Key { down: true, sym } if !self.keys.contains(&sym) => self.keys.push(sym),
            Seen::Key { down: true, .. } => {}
            Seen::Key { down: false, sym } => self.keys.retain(|k| *k != sym),
            Seen::Pointer { buttons, x, y } => {
                self.buttons = buttons;
                self.at = (x, y);
            }
        }
    }

    /// The messages that let go of every key and button forwarded and still down, so the person
    /// giving the machine back never leaves one held inside it. Empty when nothing is held.
    pub fn release(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        for sym in self.keys.drain(..) {
            out.extend([4, 0, 0, 0]);
            out.extend(sym.to_be_bytes());
        }
        if self.buttons != 0 {
            self.buttons = 0;
            out.extend([5, 0]);
            out.extend(self.at.0.to_be_bytes());
            out.extend(self.at.1.to_be_bytes());
        }
        out
    }

    fn step(&mut self) -> Result<(Step, Option<Seen>), RfbError> {
        let b = &self.pending;
        match self.stage {
            Stage::Version => {
                if b.len() < 12 {
                    return Ok((Step::Wait, None));
                }
                let minor = match &b[..12] {
                    b"RFB 003.003\n" => 3,
                    b"RFB 003.007\n" => 7,
                    b"RFB 003.008\n" => 8,
                    _ => return Err(RfbError::Version),
                };
                self.stage = if minor >= 7 {
                    Stage::Security
                } else {
                    Stage::ClientInit
                };
                Ok((Step::Forward(12), None))
            }
            Stage::Security => match b.first() {
                None => Ok((Step::Wait, None)),
                Some(1) => {
                    self.stage = Stage::ClientInit;
                    Ok((Step::Forward(1), None))
                }
                Some(&other) => Err(RfbError::Security(other)),
            },
            Stage::ClientInit => {
                if b.is_empty() {
                    return Ok((Step::Wait, None));
                }
                self.stage = Stage::Messages;
                // Shared: the panel must never disconnect another viewer of the machine.
                Ok((Step::Replace(1, vec![1]), None))
            }
            Stage::Messages => Ok((message(b)?, seen(b))),
        }
    }
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_be_bytes([b[at], b[at + 1]]))
}

/// One viewer message: forwarded, dropped, rewritten, or waited for.
fn message(b: &[u8]) -> Result<Step, RfbError> {
    let Some(&kind) = b.first() else {
        return Ok(Step::Wait);
    };
    // The message's full length, once enough of it has arrived to know it.
    let need = |len: usize| b.len() >= len;
    let step = match kind {
        // SetPixelFormat, FramebufferUpdateRequest, EnableContinuousUpdates.
        0 => fixed(b, 20, true),
        3 => fixed(b, 10, true),
        150 => fixed(b, 10, true),
        // SetEncodings: rewritten without the input extensions.
        2 => {
            if !need(4) {
                return Ok(Step::Wait);
            }
            let len = 4 + 4 * u16_at(b, 2);
            if !need(len) {
                return Ok(Step::Wait);
            }
            let kept: Vec<[u8; 4]> = b[4..len]
                .as_chunks::<4>()
                .0
                .iter()
                .copied()
                .filter(|c| !INPUT_ENCODINGS.contains(&i32::from_be_bytes(*c)))
                .collect();
            let count = u16::try_from(kept.len()).unwrap_or(u16::MAX);
            let mut out = vec![2, 0];
            out.extend(count.to_be_bytes());
            out.extend(kept.into_iter().flatten());
            Step::Replace(len, out)
        }
        // ClientFence: 9 bytes and a payload of at most 64.
        248 => {
            if !need(9) {
                return Ok(Step::Wait);
            }
            let payload = usize::from(b[8]);
            if payload > 64 {
                return Err(RfbError::TooLarge);
            }
            fixed(b, 9 + payload, true)
        }
        // KeyEvent, PointerEvent (fixed length: extended buttons are never turned on), XVP.
        // Dropped here; [`Filter::feed`] forwards the first two while the person holds the machine.
        4 => fixed(b, 8, false),
        5 => fixed(b, 6, false),
        250 => fixed(b, 4, false),
        // ClientCutText: the length is negative for the extended form.
        6 => {
            if !need(8) {
                return Ok(Step::Wait);
            }
            let raw = i32::from_be_bytes([b[4], b[5], b[6], b[7]]);
            let text = raw.unsigned_abs() as usize;
            if text > CUT_TEXT_LIMIT {
                return Err(RfbError::TooLarge);
            }
            fixed(b, 8 + text, false)
        }
        // SetDesktopSize: 8 bytes and 16 per screen.
        251 => {
            if !need(8) {
                return Ok(Step::Wait);
            }
            fixed(b, 8 + 16 * usize::from(b[6]), false)
        }
        // QEMU: only the extended key event (sub-type 0, 12 bytes) is known.
        255 => match b.get(1) {
            None => Step::Wait,
            Some(0) => fixed(b, 12, false),
            Some(_) => return Err(RfbError::Unknown(kind)),
        },
        other => return Err(RfbError::Unknown(other)),
    };
    Ok(step)
}

/// The key or pointer message at the start of `b`, once it has all arrived.
fn seen(b: &[u8]) -> Option<Seen> {
    match b.first()? {
        4 if b.len() >= 8 => Some(Seen::Key {
            down: b[1] != 0,
            sym: u32::from_be_bytes([b[4], b[5], b[6], b[7]]),
        }),
        5 if b.len() >= 6 => Some(Seen::Pointer {
            buttons: b[1],
            x: u16::from_be_bytes([b[2], b[3]]),
            y: u16::from_be_bytes([b[4], b[5]]),
        }),
        _ => None,
    }
}

/// A message of `len` bytes, forwarded or dropped once it is all there.
fn fixed(b: &[u8], len: usize, forward: bool) -> Step {
    match (b.len() >= len, forward) {
        (false, _) => Step::Wait,
        (true, true) => Step::Forward(len),
        (true, false) => Step::Drop(len),
    }
}

#[cfg(test)]
mod tests;
