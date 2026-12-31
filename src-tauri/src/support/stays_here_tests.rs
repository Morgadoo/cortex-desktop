//! No test of the app leaves this computer, nor one of `cortex-sandbox`, which has this file too.
//!
//! A test has nothing to ask the internet: its answer comes from the test itself, or from a server
//! the test starts on this computer. This is what holds it to that. The test program has its own
//! `getaddrinfo` and `connect`, the two functions of the C library every client in it ends up
//! calling, whoever built the client. One that looks a name up, or connects, anywhere else ends
//! the test program and says where it was going.
//!
//! It holds for the test program, not for the programs a test starts. The one exception is asked for
//! by name: with [`FETCH_MODELS`] set, the program downloads the models that the live tests use.

use std::ffi::{c_char, c_int, c_void, CStr};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};

use libc::{addrinfo, sockaddr, sockaddr_in, sockaddr_in6, socklen_t};

/// Whether looking `host` up asks only this computer: an address, or its own name.
fn is_here(host: &str) -> bool {
    host.parse::<IpAddr>().is_ok()
        || host.eq_ignore_ascii_case("localhost")
        || host.to_ascii_lowercase().ends_with(".localhost")
}

/// Whether `address` is this computer's: its loopback, or one of its own on its network.
fn is_this_computer(address: IpAddr) -> bool {
    let address = match address {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(address, IpAddr::V4),
        IpAddr::V4(_) => address,
    };
    // Only an address of its own can be listened on.
    address.is_loopback() || UdpSocket::bind((address, 0)).is_ok()
}

/// Where a socket is told to connect to, when that is a place on a network.
///
/// # Safety
/// `address` is null or points to `length` bytes of a socket address.
unsafe fn place(address: *const sockaddr, length: socklen_t) -> Option<IpAddr> {
    let holds = |size: usize| !address.is_null() && length as usize >= size;
    if !holds(size_of::<sockaddr>()) {
        return None;
    }
    match c_int::from((*address).sa_family) {
        libc::AF_INET if holds(size_of::<sockaddr_in>()) => {
            let v4 = address.cast::<sockaddr_in>().read_unaligned();
            Some(Ipv4Addr::from(u32::from_be(v4.sin_addr.s_addr)).into())
        }
        libc::AF_INET6 if holds(size_of::<sockaddr_in6>()) => {
            let v6 = address.cast::<sockaddr_in6>().read_unaligned();
            Some(Ipv6Addr::from(v6.sin6_addr.s6_addr).into())
        }
        _ => None,
    }
}

/// Where `fetch_models_for_live_tests` puts what it downloads. CI sets it for that step alone.
const FETCH_MODELS: &str = "CORTEX_FETCH_MODELS";

fn may_leave() -> bool {
    std::env::var_os(FETCH_MODELS).is_some()
}

/// What the test program ends with, as when a test of it fails.
const STOPPED: c_int = 101;

/// Ends the test program. A panic would not do: it cannot cross a C function, and the app's own
/// code takes a failed request for an answer.
fn stop(what: &str, place: &str) -> ! {
    let thread = std::thread::current();
    let text = format!(
        "\n\nA test tried to {what} {place}, which is not this computer (thread {}).\n\
         Give it an answer from the test itself. `--test-threads=1` shows which test it is.\n\n",
        thread.name().unwrap_or("without a name")
    );
    // Straight to the terminal: what a test prints is kept, and would go with the program.
    unsafe { libc::write(libc::STDERR_FILENO, text.as_ptr().cast(), text.len()) };
    // At once and without a trace on this computer: `abort` would leave a core dump each time.
    unsafe { libc::_exit(STOPPED) }
}

/// The C library's own `name`.
///
/// # Safety
/// `F` is that function's type.
unsafe fn own<F: Copy>(name: &CStr) -> F {
    let found = libc::dlsym(libc::RTLD_NEXT, name.as_ptr());
    assert!(!found.is_null());
    std::mem::transmute_copy::<*mut c_void, F>(&found)
}

type Lookup = unsafe extern "C" fn(
    *const c_char,
    *const c_char,
    *const addrinfo,
    *mut *mut addrinfo,
) -> c_int;
type Connect = unsafe extern "C" fn(c_int, *const sockaddr, socklen_t) -> c_int;

#[no_mangle]
unsafe extern "C" fn getaddrinfo(
    node: *const c_char,
    service: *const c_char,
    hints: *const addrinfo,
    found: *mut *mut addrinfo,
) -> c_int {
    if !node.is_null() {
        let host = CStr::from_ptr(node).to_string_lossy();
        if !is_here(&host) && !may_leave() {
            stop("look up", &host);
        }
    }
    own::<Lookup>(c"getaddrinfo")(node, service, hints, found)
}

#[no_mangle]
unsafe extern "C" fn connect(socket: c_int, address: *const sockaddr, length: socklen_t) -> c_int {
    if let Some(to) = place(address, length).filter(|to| !is_this_computer(*to)) {
        // A datagram socket sends nothing when it connects: it asks this computer which of its
        // own addresses it would use.
        let mut kind: c_int = 0;
        let mut size = size_of::<c_int>() as socklen_t;
        let kind_at = (&raw mut kind).cast();
        libc::getsockopt(socket, libc::SOL_SOCKET, libc::SO_TYPE, kind_at, &mut size);
        if kind != libc::SOCK_DGRAM && !may_leave() {
            stop("connect to", &to.to_string());
        }
    }
    own::<Connect>(c"connect")(socket, address, length)
}

const LEAVES: &str = "CORTEX_TEST_LEAVES";

/// Not a test by itself: the program that `one_that_leaves_ends_the_program` starts.
#[tokio::test]
async fn leaves() {
    if let Ok(place) = std::env::var(LEAVES) {
        // Not by a proxy, which another test can have set for a moment in what this one inherits.
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let asked = client.get(place).send().await;
        println!("{:?}", asked.map(|answer| answer.status()));
    }
}

#[test]
fn one_that_leaves_ends_the_program() {
    let (_, here) = module_path!().split_once("::").unwrap();
    let leaves = format!("{here}::leaves");
    // Names and addresses kept for examples: they are nobody's, should the guard ever fail.
    for (address, said) in [
        ("http://cortex.invalid/", Some("look up cortex.invalid")),
        ("http://192.0.2.1/", Some("connect to 192.0.2.1")),
        ("http://[2001:db8::1]/", Some("connect to 2001:db8::1")),
        ("http://127.0.0.1:9/", None),
        ("http://localhost:9/", None),
    ] {
        let run = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", leaves.as_str(), "--nocapture"])
            .env(LEAVES, address)
            .env_remove(FETCH_MODELS)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&run.stderr);
        let answered = String::from_utf8_lossy(&run.stdout);
        let ended = if said.is_some() { STOPPED } else { 0 };
        let all = format!("{address}: {error}\n{answered}");
        assert_eq!(run.status.code(), Some(ended), "{all}");
        assert!(error.contains(said.unwrap_or_default()), "{all}");
        assert_eq!(answered.contains("Err("), said.is_none(), "{all}");
    }
}

#[test]
fn this_computers_own_addresses_are_not_elsewhere() {
    let own = UdpSocket::bind("0.0.0.0:0").and_then(|socket| {
        socket.connect("192.0.2.1:9")?;
        socket.local_addr()
    });
    // Without a network there is none to ask about.
    if let Ok(own) = own {
        assert!(is_this_computer(own.ip()), "{own}");
    }
    assert!(!is_this_computer("192.0.2.1".parse().unwrap()));
}
