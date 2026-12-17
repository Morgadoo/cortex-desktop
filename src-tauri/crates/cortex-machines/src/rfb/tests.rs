use super::*;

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
    let mut f = ViewOnly::default();
    let out = f.feed(&handshake()).unwrap();
    let mut want = b"RFB 003.008\n".to_vec();
    want.extend([1, 1]);
    assert_eq!(out, want);
}

#[test]
fn version_3_3_has_no_security_choice() {
    let mut f = ViewOnly::default();
    let mut b = b"RFB 003.003\n".to_vec();
    b.push(0);
    b.extend(update_request());
    let out = f.feed(&b).unwrap();
    assert_eq!(out.len(), 12 + 1 + 10);
}

#[test]
fn bad_versions_and_security_types_end_the_stream() {
    assert_eq!(
        ViewOnly::default().feed(b"GET / HTTP/1.1\r\n"),
        Err(RfbError::Version)
    );
    let mut f = ViewOnly::default();
    let mut b = b"RFB 003.008\n".to_vec();
    b.push(2);
    assert_eq!(f.feed(&b), Err(RfbError::Security(2)));
}

#[test]
fn input_never_reaches_the_machine() {
    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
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
    let out = f.feed(&b).unwrap();
    assert_eq!(
        out,
        update_request(),
        "only the update request goes through"
    );
}

#[test]
fn viewer_messages_pass() {
    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    let mut pixel = vec![0, 0, 0, 0];
    pixel.extend([32, 24, 0, 1, 0, 255, 0, 255, 0, 255, 16, 8, 0, 0, 0, 0]);
    let continuous = vec![150, 1, 0, 0, 0, 0, 5, 0, 3, 32];
    let fence = vec![248, 0, 0, 0, 0, 0, 0, 1, 2, 7, 8];
    for m in [pixel, continuous, fence, update_request()] {
        assert_eq!(f.feed(&m).unwrap(), m);
    }
}

#[test]
fn set_encodings_loses_the_input_extensions() {
    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    let asked = set_encodings(&[7, 50, -258, -309, -316, 0xC0A1_E5CEu32 as i32, -239, -312]);
    let out = f.feed(&asked).unwrap();
    assert_eq!(out, set_encodings(&[7, 50, -239, -312]));
}

#[test]
fn messages_split_anywhere_come_out_whole() {
    let mut whole = handshake();
    whole.extend(set_encodings(&[0, 1, -258]));
    whole.extend([5, 0, 0, 1, 0, 1]);
    whole.extend(update_request());
    let at_once = ViewOnly::default().feed(&whole).unwrap();
    let mut f = ViewOnly::default();
    let mut bytewise = Vec::new();
    for byte in &whole {
        bytewise.extend(f.feed(std::slice::from_ref(byte)).unwrap());
    }
    assert_eq!(bytewise, at_once);
    assert!(at_once.ends_with(&update_request()));
}

#[test]
fn unknown_or_oversized_messages_end_the_stream() {
    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    assert_eq!(f.feed(&[99]), Err(RfbError::Unknown(99)));

    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    assert_eq!(f.feed(&[255, 1]), Err(RfbError::Unknown(255)));

    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    assert_eq!(
        f.feed(&[6, 0, 0, 0, 0x10, 0, 0, 0]),
        Err(RfbError::TooLarge)
    );

    let mut f = ViewOnly::default();
    f.feed(&handshake()).unwrap();
    assert_eq!(
        f.feed(&[248, 0, 0, 0, 0, 0, 0, 0, 65]),
        Err(RfbError::TooLarge)
    );
}
