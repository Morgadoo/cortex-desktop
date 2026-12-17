use super::*;

fn head(text: &str) -> Result<Head, Refusal> {
    parse(text.as_bytes())
}

fn forwarded(text: &str) -> String {
    match head(text).expect("parses").kind {
        Kind::Forward { head } => String::from_utf8(head).unwrap(),
        Kind::Tunnel => panic!("a tunnel"),
    }
}

fn allow_all(_: &str) -> bool {
    true
}

fn allow_none(_: &str) -> bool {
    false
}

#[test]
fn private_addresses_in_every_form_are_refused() {
    for ip in [
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.1",
        "192.168.1.1",
        "169.254.169.254",
        "100.64.0.1",
        "0.0.0.0",
        "255.255.255.255",
        "224.0.0.1",
        "240.0.0.1",
        "192.0.2.1",
        "198.18.0.1",
        "::1",
        "::",
        "fe80::1",
        "fc00::1",
        "fd12:3456::1",
        "fec0::1",
        "ff02::1",
        "::ffff:127.0.0.1",
        "::ffff:192.168.0.1",
        "::127.0.0.1",
        "64:ff9b::a00:1",
        "64:ff9b:1::1",
        "2002:7f00:1::1",
        "2001::1",
        "2001:db8::1",
    ] {
        assert!(is_private(ip.parse().unwrap()), "{ip}");
    }
    for ip in [
        "93.184.215.14",
        "1.1.1.1",
        "2606:4700::1111",
        "::ffff:93.184.215.14",
        "64:ff9b::5db8:d70e",
    ] {
        assert!(!is_private(ip.parse().unwrap()), "{ip}");
    }
}

#[test]
fn a_tunnel_is_read_with_its_host_and_port() {
    let h = head("CONNECT Example.COM.:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n").unwrap();
    assert_eq!(
        (h.method.as_str(), h.host.as_str(), h.port, h.kind.clone()),
        ("CONNECT", "example.com", 443, Kind::Tunnel)
    );
    assert_eq!(check(&h, MachineNetwork::Approved, allow_all), Ok(()));
}

#[test]
fn a_tunnel_to_another_port_is_refused() {
    for port in [22, 80, 8443, 25] {
        let h = head(&format!("CONNECT example.com:{port} HTTP/1.1\r\n\r\n")).unwrap();
        assert_eq!(
            check(&h, MachineNetwork::Open, allow_all),
            Err(Refusal::Port),
            "{port}"
        );
    }
    // A forward request may only go to port 80.
    let h = head("GET http://example.com:8080/ HTTP/1.1\r\n\r\n").unwrap();
    assert_eq!(
        check(&h, MachineNetwork::Open, allow_all),
        Err(Refusal::Port)
    );
}

#[test]
fn addresses_are_refused_in_every_mode() {
    for text in [
        "CONNECT 93.184.215.14:443 HTTP/1.1\r\n\r\n",
        "CONNECT [2606:4700::1111]:443 HTTP/1.1\r\n\r\n",
        "GET http://2130706433/ HTTP/1.1\r\n\r\n",
        "GET http://0x7f.1/ HTTP/1.1\r\n\r\n",
        "GET http://0177.0.0.1/ HTTP/1.1\r\n\r\n",
        "GET http://127.1/ HTTP/1.1\r\n\r\n",
        "GET http://[::ffff:127.0.0.1]/ HTTP/1.1\r\n\r\n",
    ] {
        let h = head(text).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(
            check(&h, MachineNetwork::Open, allow_all),
            Err(Refusal::Address),
            "{text}"
        );
    }
    assert_eq!(
        head("CONNECT ::1:443 HTTP/1.1\r\n\r\n"),
        Err(Refusal::Address)
    );
}

#[test]
fn modes_decide_after_the_host_and_port() {
    let h = head("CONNECT example.com:443 HTTP/1.1\r\n\r\n").unwrap();
    assert_eq!(
        check(&h, MachineNetwork::None, allow_all),
        Err(Refusal::NoNetwork)
    );
    assert_eq!(
        check(&h, MachineNetwork::Approved, allow_none),
        Err(Refusal::NotListed)
    );
    assert_eq!(
        check(&h, MachineNetwork::Approved, |host| host == "example.com"),
        Ok(())
    );
    assert_eq!(check(&h, MachineNetwork::Open, allow_none), Ok(()));
    // A name a resolver's search list would complete is not a domain.
    let h = head("CONNECT intranet:443 HTTP/1.1\r\n\r\n").unwrap();
    assert_eq!(
        check(&h, MachineNetwork::Open, allow_all),
        Err(Refusal::BadRequest)
    );
}

#[test]
fn a_forward_request_goes_out_in_origin_form_with_its_own_host() {
    let out = forwarded(
        "POST http://example.com/form?a=1 HTTP/1.1\r\nHost: example.com\r\nProxy-Connection: keep-alive\r\nProxy-Authorization: Basic eA==\r\nConnection: keep-alive, X-Secret\r\nX-Secret: 1\r\nKeep-Alive: 5\r\nUpgrade: websocket\r\nTE: trailers\r\nContent-Length: 3\r\nCookie: a=b\r\n\r\n",
    );
    assert_eq!(
        out,
        "POST /form?a=1 HTTP/1.1\r\nHost: example.com\r\nContent-Length: 3\r\nCookie: a=b\r\nConnection: close\r\n\r\n"
    );
    assert!(forwarded("GET http://example.com HTTP/1.1\r\n\r\n")
        .starts_with("GET / HTTP/1.1\r\nHost: example.com\r\n"));
    assert!(
        forwarded("GET http://example.com?x HTTP/1.1\r\n\r\n").starts_with("GET /?x HTTP/1.1\r\n")
    );
}

#[test]
fn a_request_that_could_mean_two_things_is_refused() {
    for text in [
        // Another site on the same server.
        "GET http://example.com/ HTTP/1.1\r\nHost: evil.net\r\n\r\n",
        "GET http://example.com/ HTTP/1.1\r\nHost: example.com\r\nHost: evil.net\r\n\r\n",
        // Credentials in the URL: `allowed@evil` reads two ways.
        "GET http://example.com@evil.net/ HTTP/1.1\r\n\r\n",
        // Two ways to find the body's end.
        "POST http://example.com/ HTTP/1.1\r\nContent-Length: 1\r\nTransfer-Encoding: chunked\r\n\r\n",
        "POST http://example.com/ HTTP/1.1\r\nContent-Length: 1\r\nContent-Length: 2\r\n\r\n",
        // Bare line ends, folded headers, control bytes.
        "GET http://example.com/ HTTP/1.1\nHost: example.com\r\n\r\n",
        "GET http://example.com/ HTTP/1.1\r\nX: a\r b\r\n\r\n",
        "GET http://example.com/ HTTP/1.1\r\n folded\r\n\r\n",
        "GET http://example.com/ HTTP/1.1\r\nX: a\0b\r\n\r\n",
        // Not a proxy request, or not one this proxy opens.
        "GET / HTTP/1.1\r\nHost: example.com\r\n\r\n",
        "GET https://example.com/ HTTP/1.1\r\n\r\n",
        "GET ftp://example.com/ HTTP/1.1\r\n\r\n",
        "GET http://example.com/ HTTP/2\r\n\r\n",
        "GET  http://example.com/ HTTP/1.1\r\n\r\n",
        "CONNECT example.com HTTP/1.1\r\n\r\n",
        "CONNECT example.com:99999 HTTP/1.1\r\n\r\n",
        "G(T http://example.com/ HTTP/1.1\r\n\r\n",
    ] {
        assert!(head(text).is_err(), "{text:?}");
    }
    let huge = format!(
        "GET http://example.com/ HTTP/1.1\r\nX: {}\r\n\r\n",
        "a".repeat(HEAD_LIMIT)
    );
    assert_eq!(head(&huge), Err(Refusal::BadRequest));
}

#[test]
fn a_host_header_with_the_same_port_is_kept_as_the_urls() {
    let out = forwarded("GET http://Example.com:80/ HTTP/1.1\r\nHost: example.com:80\r\n\r\n");
    assert!(out.contains("\r\nHost: example.com\r\n"));
}

#[test]
fn resolved_addresses_must_all_be_public_and_not_this_computer() {
    let public: IpAddr = "93.184.215.14".parse().unwrap();
    let other: IpAddr = "1.1.1.1".parse().unwrap();
    let loopback: IpAddr = "127.0.0.1".parse().unwrap();
    assert_eq!(check_addresses(&[public, other], &[]), Ok(()));
    assert_eq!(check_addresses(&[], &[]), Err(Refusal::Unresolved));
    // Rebinding: one private answer among public ones refuses the name.
    assert_eq!(
        check_addresses(&[public, loopback], &[]),
        Err(Refusal::Private)
    );
    // This computer's own public address, also in its IPv6-mapped form.
    assert_eq!(check_addresses(&[public], &[public]), Err(Refusal::Private));
    let mapped: IpAddr = "::ffff:93.184.215.14".parse().unwrap();
    assert_eq!(check_addresses(&[mapped], &[public]), Err(Refusal::Private));
    // A device on this computer's IPv6 network has a public address too: refused.
    let mine: IpAddr = "2a01:4f8:1:2::10".parse().unwrap();
    let nas: IpAddr = "2a01:4f8:1:2:aaaa::99".parse().unwrap();
    let away: IpAddr = "2a01:4f8:1:3::99".parse().unwrap();
    assert_eq!(check_addresses(&[nas], &[mine]), Err(Refusal::Private));
    assert_eq!(check_addresses(&[away], &[mine]), Ok(()));
    // This computer's loopback and link-local addresses do not block public IPv4 in IPv6 form.
    let own = ["::1".parse().unwrap(), "fe80::1".parse().unwrap()];
    assert_eq!(check_addresses(&[mapped], &own), Ok(()));
}

#[test]
fn the_blocked_page_names_the_host_without_markup() {
    let page =
        String::from_utf8(Refusal::NotListed.response("<script>x</script>.example.com")).unwrap();
    assert!(page.starts_with("HTTP/1.1 403 Forbidden\r\n"));
    assert!(page.contains("scriptxscript.example.com is not on this agent"));
    assert!(!page.contains("<script>"));
    assert!(String::from_utf8(Refusal::Unreachable.response("a.com"))
        .unwrap()
        .starts_with("HTTP/1.1 502"));
}

#[test]
fn heads_end_at_the_blank_line_and_responses_give_their_status() {
    assert_eq!(head_end(b"GET / HTTP/1.1\r\n\r\nbody"), Some(18));
    assert_eq!(head_end(b"GET / HTTP/1.1\r\n"), None);
    assert_eq!(
        response_status(b"HTTP/1.1 302 Found\r\nLocation: x"),
        Some(302)
    );
    assert_eq!(response_status(b"garbage"), None);
}

#[test]
fn a_stored_mode_reads_as_its_name() {
    assert_eq!(
        serde_json::to_string(&MachineNetwork::Approved).unwrap(),
        "\"approved\""
    );
    assert_eq!(MachineNetwork::default(), MachineNetwork::Approved);
}
