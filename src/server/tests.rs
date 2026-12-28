use super::*;

#[test]
fn server_starts_on_random_port_and_serves_count() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;
    srv.update(42, "Test Preset".to_string(), true, true);
    std::thread::sleep(Duration::from_millis(50));

    let body = ureq_get(&format!("http://127.0.0.1:{port}/count")).expect("/count response");
    let last_line = body.lines().last().unwrap_or("").trim();
    assert_eq!(last_line, "42", "expected plain int body, got: {body:?}");

    // Verify the overlay HTML endpoint exists and references /poll.
    let body = ureq_get(&format!("http://127.0.0.1:{port}/")).expect("/ response");
    assert!(
        body.contains("/poll"),
        "overlay HTML should use /poll long-polling, got: {body:?}"
    );
    assert!(
        !body
            .to_ascii_lowercase()
            .contains("access-control-allow-origin"),
        "the local API should not be readable cross-origin"
    );
}

#[test]
fn long_poll_endpoint_returns_initial_then_updated_count() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;

    // Seed an initial value.
    srv.update(7, "Mon".to_string(), true, false);
    std::thread::sleep(Duration::from_millis(50));

    // /poll?since=0 should return immediately because version > 0.
    let body =
        ureq_get(&format!("http://127.0.0.1:{port}/poll?since=0")).expect("initial /poll response");
    let last = body.lines().last().unwrap_or("").trim().to_string();
    let (version, count) = parse_poll_body(&last);
    assert_eq!(count, 7, "poll should return count 7, got: {last:?}");

    // Update to a new count; spawn a poll that starts before the update.
    let port2 = port;
    let poll_handle = std::thread::spawn(move || {
        // Request with since=current version so it will block briefly.
        ureq_get(&format!("http://127.0.0.1:{port2}/poll?since={version}"))
    });

    std::thread::sleep(Duration::from_millis(30));
    srv.update(99, "Mon".to_string(), true, false);

    let result = poll_handle
        .join()
        .expect("poll thread should not panic")
        .expect("updated /poll response");
    let last = result.lines().last().unwrap_or("").trim().to_string();
    let (_, count) = parse_poll_body(&last);
    assert_eq!(count, 99, "poll should return updated count, got: {last:?}");
}

#[test]
fn unchanged_updates_do_not_advance_the_poll_version() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");

    srv.update(42, "Test".to_string(), true, true);
    let first_version = srv.state.0.lock().version;
    srv.update(42, "Test".to_string(), true, true);

    assert_eq!(srv.state.0.lock().version, first_version);
}

#[test]
fn count_remains_available_while_a_long_poll_is_waiting() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;
    srv.update(7, "Test".to_string(), true, true);
    let version = srv.state.0.lock().version;

    let poll = std::thread::spawn(move || {
        ureq_get(&format!("http://127.0.0.1:{port}/poll?since={version}"))
    });
    std::thread::sleep(Duration::from_millis(50));

    let count_response = ureq_get(&format!("http://127.0.0.1:{port}/count"));
    srv.update(8, "Test".to_string(), true, true);
    let _ = poll.join();

    assert!(
        count_response
            .as_deref()
            .is_some_and(|body| body.lines().last().is_some_and(|line| line.trim() == "7")),
        "the regular endpoint was blocked by a pending long poll"
    );
}

#[test]
fn count_remains_available_when_every_long_poll_slot_is_waiting() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;
    srv.update(7, "Test".to_string(), true, true);
    let version = srv.state.0.lock().version;

    let polls: Vec<_> = (0..MAX_LONG_POLLS)
        .map(|_| {
            std::thread::spawn(move || {
                ureq_get(&format!("http://127.0.0.1:{port}/poll?since={version}"))
            })
        })
        .collect();
    std::thread::sleep(Duration::from_millis(100));

    let count_response = ureq_get(&format!("http://127.0.0.1:{port}/count"));
    srv.update(8, "Test".to_string(), true, true);
    for poll in polls {
        let _ = poll.join();
    }

    assert!(
        count_response
            .as_deref()
            .is_some_and(|body| body.lines().last().is_some_and(|line| line.trim() == "7")),
        "the regular endpoint was blocked when all long-poll workers were occupied"
    );
}

#[test]
fn future_poll_version_returns_the_current_snapshot_immediately() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;
    srv.update(7, "Test".to_string(), true, true);
    let started = std::time::Instant::now();

    let response = ureq_get(&format!("http://127.0.0.1:{port}/poll?since=999"))
        .expect("future version should not wait for the long-poll timeout");

    assert!(started.elapsed() < Duration::from_millis(250));
    assert_eq!(
        parse_poll_body(response.lines().last().unwrap_or("")),
        (1, 7)
    );
}

#[test]
fn dropping_server_wakes_a_pending_long_poll_promptly() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let port = srv.port;
    srv.update(7, "Test".to_string(), true, true);
    let version = srv.state.0.lock().version;

    let poll = std::thread::spawn(move || {
        ureq_get(&format!("http://127.0.0.1:{port}/poll?since={version}"))
    });
    std::thread::sleep(Duration::from_millis(50));
    let started = std::time::Instant::now();

    drop(srv);
    let _ = poll.join();

    assert!(
        started.elapsed() < Duration::from_secs(1),
        "server shutdown waited for the long-poll timeout"
    );
}

#[test]
fn requests_with_a_non_local_host_are_rejected() {
    let srv = CounterServer::start(0).expect("server should bind an ephemeral port");
    let response = ureq_get_with_host(
        &format!("http://127.0.0.1:{}/count", srv.port),
        "attacker.example",
    )
    .expect("server should return a rejection response");

    assert!(response.starts_with("HTTP/1.1 421"), "got: {response:?}");
    assert!(!response.lines().last().is_some_and(|line| line == "0"));
}

#[test]
fn host_validation_accepts_only_loopback_names_and_addresses() {
    for host in [
        "localhost",
        "localhost:7878",
        "127.0.0.1",
        "127.0.0.1:7878",
        "[::1]:7878",
    ] {
        assert!(host_value_is_local(host), "should accept {host}");
    }
    for host in [
        "example.com",
        "localhost.example.com",
        "127.0.0.1.example.com",
        "192.168.1.2:7878",
        "::1:7878",
    ] {
        assert!(!host_value_is_local(host), "should reject {host}");
    }
}

fn parse_poll_body(body: &str) -> (u64, u32) {
    let (version, count) = body
        .split_once(':')
        .unwrap_or_else(|| panic!("poll response should be version:count, got: {body:?}"));
    (
        version.parse().expect("poll version should be a u64"),
        count.parse().expect("poll count should be a u32"),
    )
}

fn ureq_get(url: &str) -> Option<String> {
    let (_scheme, rest) = url.split_once("://")?;
    let host = rest.split('/').next()?;
    ureq_get_with_host(url, host)
}

fn ureq_get_with_host(url: &str, host_header: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    let (_scheme, rest) = url.split_once("://")?;
    let (hostport, path_and_query) = rest
        .split_once('/')
        .map(|(a, b)| (a, format!("/{b}")))
        .unwrap_or((rest, "/".to_string()));
    let mut stream = TcpStream::connect(hostport).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_millis(500)))
        .ok()?;
    write!(
        stream,
        "GET {path_and_query} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut buf = String::new();
    stream.read_to_string(&mut buf).ok()?;
    Some(buf)
}
