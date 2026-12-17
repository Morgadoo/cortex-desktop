use super::*;

impl Filter {
    /// R6.5's view-only filter: what goes to the machine while the person does not hold it.
    fn view(&mut self, input: &[u8]) -> Result<Vec<u8>, RfbError> {
        self.feed(input, false).map(|fed| fed.out)
    }
}

const ORIGINS: [&str; 2] = ["tauri://localhost", "http://tauri.localhost"];
const TOKEN: &str = "a1b2c3d4e5f6";

fn check(target: &str, origin: Option<&str>) -> Result<(), Refusal> {
    check_request(target, origin, "/machine/agent-1", TOKEN, &ORIGINS)
}

#[test]
fn the_right_path_token_and_origin_pass() {
    assert_eq!(
        check(
            "/machine/agent-1?token=a1b2c3d4e5f6",
            Some("tauri://localhost")
        ),
        Ok(())
    );
    assert_eq!(
        check(
            "/machine/agent-1?x=1&token=a1b2c3d4e5f6",
            Some("http://tauri.localhost")
        ),
        Ok(())
    );
}

#[test]
fn no_token_or_a_wrong_token_is_refused() {
    let o = Some("tauri://localhost");
    assert_eq!(check("/machine/agent-1", o), Err(Refusal::Token));
    assert_eq!(check("/machine/agent-1?token=", o), Err(Refusal::Token));
    assert_eq!(
        check("/machine/agent-1?token=a1b2c3d4e5f7", o),
        Err(Refusal::Token)
    );
    assert_eq!(
        check("/machine/agent-1?token=a1b2c3d4e5f6x", o),
        Err(Refusal::Token)
    );
    assert_eq!(
        check("/machine/agent-1?tok=a1b2c3d4e5f6", o),
        Err(Refusal::Token)
    );
    // An empty expected token never matches, even an empty one.
    assert_eq!(
        check_request("/m?token=", o, "/m", "", &ORIGINS),
        Err(Refusal::Token)
    );
}

#[test]
fn another_origin_is_refused() {
    let target = "/machine/agent-1?token=a1b2c3d4e5f6";
    assert_eq!(check(target, None), Err(Refusal::Origin));
    assert_eq!(
        check(target, Some("http://localhost:1420")),
        Err(Refusal::Origin)
    );
    assert_eq!(check(target, Some("null")), Err(Refusal::Origin));
    assert_eq!(
        check(target, Some("https://evil.example")),
        Err(Refusal::Origin)
    );
}

#[test]
fn another_path_is_refused() {
    let o = Some("tauri://localhost");
    assert_eq!(
        check("/machine/agent-2?token=a1b2c3d4e5f6", o),
        Err(Refusal::Path)
    );
    assert_eq!(check("/?token=a1b2c3d4e5f6", o), Err(Refusal::Path));
}

/// The handshake a 3.8 viewer sends: version, security None, ClientInit not shared.
fn handshake() -> Vec<u8> {
    let mut b = b"RFB 003.008\n".to_vec();
    b.push(1);
    b.push(0);
    b
}

fn set_encodings(list: &[i32]) -> Vec<u8> {
    let mut b = vec![2, 0];
    b.extend(u16::try_from(list.len()).unwrap().to_be_bytes());
    for e in list {
        b.extend(e.to_be_bytes());
    }
    b
}

fn update_request() -> Vec<u8> {
    vec![3, 1, 0, 0, 0, 0, 5, 0, 3, 32]
}

#[test]
fn the_handshake_passes_and_client_init_is_shared() {
    let mut f = Filter::default();
    let out = f.view(&handshake()).unwrap();
    let mut want = b"RFB 003.008\n".to_vec();
    want.extend([1, 1]);
    assert_eq!(out, want);
}

#[test]
fn version_3_3_has_no_security_choice() {
    let mut f = Filter::default();
    let mut b = b"RFB 003.003\n".to_vec();
    b.push(0);
    b.extend(update_request());
    let out = f.view(&b).unwrap();
    assert_eq!(out.len(), 12 + 1 + 10);
}

#[test]
fn bad_versions_and_security_types_end_the_stream() {
    assert_eq!(
        Filter::default().view(b"GET / HTTP/1.1\r\n"),
        Err(RfbError::Version)
    );
    let mut f = Filter::default();
    let mut b = b"RFB 003.008\n".to_vec();
    b.push(2);
    assert_eq!(f.view(&b), Err(RfbError::Security(2)));
}

#[test]
fn input_never_reaches_the_machine() {
    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    let mut b = Vec::new();
    b.extend([4, 1, 0, 0, 0, 0, 0, 0x61]); // key 'a' down
    b.extend([5, 1, 0, 10, 0, 20]); // left click at 10,20
    b.extend([6, 0, 0, 0, 0, 0, 0, 3]);
    b.extend(b"abc"); // clipboard "abc"
    b.extend([6, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFC]);
    b.extend([0, 0, 0, 0]); // extended clipboard, 4 bytes
    b.extend([250, 0, 1, 2]); // XVP shutdown
    b.extend([251, 0, 4, 0, 3, 0, 1, 0]);
    b.extend([0u8; 16]); // SetDesktopSize, one screen
    b.extend([255, 0, 0, 1, 0, 0, 0, 0x61, 0, 0, 0, 30]); // QEMU key
    b.extend(update_request());
    let out = f.view(&b).unwrap();
    assert_eq!(
        out,
        update_request(),
        "only the update request goes through"
    );
}

#[test]
fn viewer_messages_pass() {
    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    let mut pixel = vec![0, 0, 0, 0];
    pixel.extend([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]);
    let continuous = vec![150, 1, 0, 0, 0, 0, 5, 0, 3, 32];
    let fence = vec![248, 0, 0, 0, 0, 0, 0, 1, 2, 7, 8];
    for m in [pixel, continuous, fence, update_request()] {
        assert_eq!(f.view(&m).unwrap(), m);
    }
}

#[test]
fn set_encodings_loses_the_input_extensions() {
    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    let asked = set_encodings(&[7, 50, -258, -309, -316, 0xC0A1_E5CEu32 as i32, -239, -312]);
    let out = f.view(&asked).unwrap();
    assert_eq!(out, set_encodings(&[7, 50, -239, -312]));
}

#[test]
fn messages_split_anywhere_come_out_whole() {
    let mut whole = handshake();
    whole.extend(set_encodings(&[0, 1, -258]));
    whole.extend([5, 0, 0, 1, 0, 1]);
    whole.extend(update_request());
    let at_once = Filter::default().view(&whole).unwrap();
    let mut f = Filter::default();
    let mut bytewise = Vec::new();
    for byte in &whole {
        bytewise.extend(f.view(std::slice::from_ref(byte)).unwrap());
    }
    assert_eq!(bytewise, at_once);
    assert!(at_once.ends_with(&update_request()));
}

#[test]
fn unknown_or_oversized_messages_end_the_stream() {
    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    assert_eq!(f.view(&[99]), Err(RfbError::Unknown(99)));

    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    assert_eq!(f.view(&[255, 1]), Err(RfbError::Unknown(255)));

    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    assert_eq!(
        f.view(&[6, 0, 0, 0, 0x10, 0, 0, 0]),
        Err(RfbError::TooLarge)
    );

    let mut f = Filter::default();
    f.view(&handshake()).unwrap();
    assert_eq!(
        f.view(&[248, 0, 0, 0, 0, 0, 0, 0, 65]),
        Err(RfbError::TooLarge)
    );
}

fn key(down: bool, sym: u32) -> Vec<u8> {
    let mut b = vec![4, u8::from(down), 0, 0];
    b.extend(sym.to_be_bytes());
    b
}

fn pointer(buttons: u8, x: u16, y: u16) -> Vec<u8> {
    let mut b = vec![5, buttons];
    b.extend(x.to_be_bytes());
    b.extend(y.to_be_bytes());
    b
}

#[test]
fn keys_and_pointer_pass_only_in_control_mode() {
    let mut f = Filter::default();
    f.feed(&handshake(), false).unwrap();
    let mut input = key(true, 0x61);
    input.extend(pointer(1, 10, 20));
    let dropped = f.feed(&input, false).unwrap();
    assert!(dropped.out.is_empty());
    assert!(
        dropped.input,
        "the person's input is seen even when dropped"
    );
    let forwarded = f.feed(&input, true).unwrap();
    assert_eq!(forwarded.out, input);
    assert!(forwarded.input);
}

#[test]
fn clipboard_power_and_size_stay_dropped_in_control_mode() {
    let mut f = Filter::default();
    f.feed(&handshake(), false).unwrap();
    let mut b = vec![6, 0, 0, 0, 0, 0, 0, 3];
    b.extend(b"abc");
    b.extend([250, 0, 1, 2]);
    b.extend([251, 0, 4, 0, 3, 0, 1, 0]);
    b.extend([0u8; 16]);
    b.extend([255, 0, 0, 1, 0, 0, 0, 0x61, 0, 0, 0, 30]);
    b.extend(update_request());
    let fed = f.feed(&b, true).unwrap();
    assert_eq!(fed.out, update_request());
    assert!(!fed.input);
    // Input extensions stay off in control mode too.
    let asked = set_encodings(&[7, -258, -316, 0xC0A1_E5CEu32 as i32]);
    assert_eq!(f.feed(&asked, true).unwrap().out, set_encodings(&[7]));
}

#[test]
fn a_bare_pointer_move_is_not_input() {
    let mut f = Filter::default();
    f.feed(&handshake(), false).unwrap();
    let moved = f.feed(&pointer(0, 5, 5), false).unwrap();
    assert!(!moved.input && moved.out.is_empty());
    // A wheel step is input (buttons 4 and 5 are bits 3 and 4).
    assert!(f.feed(&pointer(8, 5, 5), false).unwrap().input);
    // A key let go is not.
    assert!(!f.feed(&key(false, 0x61), false).unwrap().input);
}

#[test]
fn release_lets_go_of_what_is_held() {
    let mut f = Filter::default();
    f.feed(&handshake(), false).unwrap();
    let mut held = key(true, 0xffe1); // Shift down
    held.extend(key(true, 0x61));
    held.extend(key(false, 0x61));
    held.extend(pointer(1, 30, 40)); // button 1 down
    f.feed(&held, true).unwrap();
    let mut want = key(false, 0xffe1);
    want.extend(pointer(0, 30, 40));
    assert_eq!(f.release(), want);
    assert!(f.release().is_empty(), "nothing is held any more");
    // Dropped input is never released: it never went down in the machine.
    f.feed(&key(true, 0x62), false).unwrap();
    assert!(f.release().is_empty());
}
