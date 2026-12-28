use anyhow::{anyhow, Result};
use parking_lot::{Condvar, Mutex};
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server};

const MAX_LONG_POLLS: usize = 32;

// Long-polling approach chosen over SSE:
// tiny_http owns the TCP stream after `req.respond()` - there is no public
// API to keep writing to the same connection after that call returns.
// The `Response::from_reader` path finalises the response when the reader
// returns EOF, not when we choose to flush, so true SSE is not feasible
// without replacing the HTTP library.
//
// Long-polling (`GET /poll?since=<version>`) is simpler and has identical
// latency characteristics for this use-case: the server blocks on a Condvar
// until the version advances (or a 25 s timeout fires), then returns the new
// count as plain text.  The browser JS loops immediately on the returned
// value, giving sub-millisecond update latency in practice.

#[derive(Debug, Clone)]
pub struct OverlayState {
    pub count: u32,
    pub preset: String,
    pub armed: bool,
    pub styled: bool,
    /// Monotonically increasing; bumped on every `update()` call so
    /// long-poll handlers can detect real changes vs. spurious wakeups.
    pub version: u64,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self {
            count: 0,
            preset: String::new(),
            armed: true,
            styled: true,
            version: 0,
        }
    }
}

pub struct CounterServer {
    /// Shared state + condvar pair.  The Condvar is notified on every update
    /// so `/poll` handlers wake up promptly.
    state: Arc<(Mutex<OverlayState>, Condvar)>,
    shutdown: Arc<AtomicBool>,
    accept_handle: Option<JoinHandle<()>>,
    poll_handles: Arc<Mutex<Vec<JoinHandle<()>>>>,
    pub port: u16,
}

impl CounterServer {
    pub fn start(port: u16) -> Result<Self> {
        let addr = (IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let server = Arc::new(Server::http(addr).map_err(|e| anyhow!("http listen {port}: {e}"))?);
        let actual_port = server
            .server_addr()
            .to_ip()
            .map(|addr| addr.port())
            .unwrap_or(port);
        let state = Arc::new((Mutex::new(OverlayState::default()), Condvar::new()));
        let shutdown = Arc::new(AtomicBool::new(false));

        let poll_handles = Arc::new(Mutex::new(Vec::new()));
        let srv = Arc::clone(&server);
        let st = Arc::clone(&state);
        let sd = Arc::clone(&shutdown);
        let ph = Arc::clone(&poll_handles);
        let accept_handle = thread::Builder::new()
            .name("shiny-counter-http".into())
            .spawn(move || run(srv, st, sd, ph))?;

        Ok(Self {
            state,
            shutdown,
            accept_handle: Some(accept_handle),
            poll_handles,
            port: actual_port,
        })
    }

    pub fn update(&self, count: u32, preset: String, armed: bool, styled: bool) {
        let (lock, cvar) = &*self.state;
        let mut s = lock.lock();
        if s.count == count && s.preset == preset && s.armed == armed && s.styled == styled {
            return;
        }
        s.count = count;
        s.preset = preset;
        s.armed = armed;
        s.styled = styled;
        s.version = s.version.wrapping_add(1);
        // Wake all blocked /poll handlers.
        cvar.notify_all();
    }
}

impl Drop for CounterServer {
    fn drop(&mut self) {
        // Change the predicate while holding the mutex paired with the
        // condvar. This makes the predicate-check/wait transition atomic and
        // prevents a poll from missing the shutdown notification and keeping
        // application shutdown blocked for the full 25-second timeout.
        let (lock, cvar) = &*self.state;
        {
            let _guard = lock.lock();
            self.shutdown.store(true, Ordering::Release);
            cvar.notify_all();
        }
        if let Some(handle) = self.accept_handle.take() {
            let _ = handle.join();
        }
        for handle in self.poll_handles.lock().drain(..) {
            let _ = handle.join();
        }
    }
}

fn run(
    server: Arc<Server>,
    state: Arc<(Mutex<OverlayState>, Condvar)>,
    shutdown: Arc<AtomicBool>,
    poll_handles: Arc<Mutex<Vec<JoinHandle<()>>>>,
) {
    let active_polls = Arc::new(AtomicUsize::new(0));
    while !shutdown.load(Ordering::Acquire) {
        reap_finished_polls(&poll_handles);
        match server.recv_timeout(Duration::from_millis(200)) {
            Ok(Some(req)) if is_long_poll(&req) => {
                let previous = active_polls.fetch_add(1, Ordering::Relaxed);
                if previous >= MAX_LONG_POLLS {
                    active_polls.fetch_sub(1, Ordering::Relaxed);
                    let _ = req.respond(
                        Response::from_string("too many long polls").with_status_code(429),
                    );
                    continue;
                }

                let poll_state = Arc::clone(&state);
                let poll_shutdown = Arc::clone(&shutdown);
                let poll_count = Arc::clone(&active_polls);
                match thread::Builder::new()
                    .name("shiny-counter-poll".into())
                    .spawn(move || {
                        handle_request(req, &poll_state, &poll_shutdown);
                        poll_count.fetch_sub(1, Ordering::Relaxed);
                    }) {
                    Ok(handle) => poll_handles.lock().push(handle),
                    Err(_) => {
                        active_polls.fetch_sub(1, Ordering::Relaxed);
                    }
                }
            }
            Ok(Some(req)) => handle_request(req, &state, &shutdown),
            Ok(None) => continue,
            Err(_) => break,
        }
    }
    reap_finished_polls(&poll_handles);
}

fn is_long_poll(req: &tiny_http::Request) -> bool {
    matches!(req.method(), Method::Get) && req.url().split('?').next() == Some("/poll")
}

fn reap_finished_polls(handles: &Mutex<Vec<JoinHandle<()>>>) {
    let finished = {
        let mut handles = handles.lock();
        let mut finished = Vec::new();
        let mut index = 0;
        while index < handles.len() {
            if handles[index].is_finished() {
                finished.push(handles.swap_remove(index));
            } else {
                index += 1;
            }
        }
        finished
    };
    for handle in finished {
        let _ = handle.join();
    }
}

fn handle_request(
    req: tiny_http::Request,
    state: &Arc<(Mutex<OverlayState>, Condvar)>,
    shutdown: &Arc<AtomicBool>,
) {
    if !request_host_is_local(&req) {
        let _ = req.respond(Response::from_string("local host required").with_status_code(421));
        return;
    }
    if !matches!(req.method(), Method::Get) {
        let _ = req.respond(Response::from_string("method not allowed").with_status_code(405));
        return;
    }
    let url = req.url().to_string();
    let path = url.split('?').next().unwrap_or("/");
    match path {
        "/count" | "/count.txt" => {
            let (lock, _) = &**state;
            let snapshot = lock.lock().clone();
            let body = format!("{}", snapshot.count);
            let resp = decorate_response(Response::from_string(body), b"text/plain; charset=utf-8");
            let _ = req.respond(resp);
        }
        "/poll" => {
            // Long-poll: parse `?since=<version>`, block until version advances
            // or 25 s elapses, then return the new count as plain text.
            let raw_since: u64 = url
                .split('?')
                .nth(1)
                .and_then(|qs| {
                    qs.split('&').find_map(|kv| {
                        let (k, v) = kv.split_once('=')?;
                        if k == "since" {
                            v.parse().ok()
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or(0);

            let (lock, cvar) = &**state;
            let snapshot = {
                let mut guard = lock.lock();
                // Wait only when the client has exactly the current version.
                // Older and future values both receive the current snapshot
                // immediately, which also recovers from a server restart.
                // `while` not `if`: handles spurious wakeups from the OS as
                // well as the `notify_all` we send from `Drop` on shutdown.
                // Without this, a spurious wake returns the same version the
                // client already has and the JS spins re-polling immediately.
                let deadline = std::time::Instant::now() + Duration::from_secs(25);
                while guard.version == raw_since && !shutdown.load(Ordering::Acquire) {
                    let now = std::time::Instant::now();
                    if now >= deadline {
                        break;
                    }
                    let _ = cvar.wait_for(&mut guard, deadline - now);
                }
                guard.clone()
            };

            // Return `<version>:<count>` so the JS side can extract both in
            // one fetch without a second request.
            let body = format!("{}:{}", snapshot.version, snapshot.count);
            let resp = decorate_response(Response::from_string(body), b"text/plain; charset=utf-8");
            let _ = req.respond(resp);
        }
        "/" | "/index.html" => {
            let (lock, _) = &**state;
            let styled = lock.lock().styled;
            let body = if styled {
                OVERLAY_HTML_STYLED
            } else {
                OVERLAY_HTML_PLAIN
            };
            let resp = decorate_response(Response::from_string(body), b"text/html; charset=utf-8");
            let _ = req.respond(resp);
        }
        _ => {
            let _ = req.respond(Response::from_string("not found").with_status_code(404));
        }
    }
}

fn request_host_is_local(req: &tiny_http::Request) -> bool {
    req.headers()
        .iter()
        .find(|header| header.field.equiv("Host"))
        .is_some_and(|header| host_value_is_local(header.value.as_str()))
}

fn host_value_is_local(value: &str) -> bool {
    let value = value.trim();
    let host = if let Some(bracketed) = value.strip_prefix('[') {
        bracketed.split_once(']').map(|(host, _)| host)
    } else if value.matches(':').count() <= 1 {
        Some(value.split_once(':').map_or(value, |(host, _)| host))
    } else {
        None
    };
    host.is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost")
            || host
                .parse::<IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    })
}

// Pure HTML + JS, zero CSS.  Uses long-polling via /poll for low-latency
// updates; falls back to setInterval+fetch('/count.txt') on error so existing
// OBS setups never break.
const OVERLAY_HTML_PLAIN: &str = include_str!("server/overlay_plain.html");

const OVERLAY_HTML_STYLED: &str = include_str!("server/overlay_styled.html");

fn decorate_response<R: std::io::Read>(
    mut response: Response<R>,
    content_type: &[u8],
) -> Response<R> {
    for (name, value) in [
        (b"Content-Type".as_slice(), content_type),
        (
            b"Cache-Control".as_slice(),
            b"no-store, no-cache, must-revalidate".as_slice(),
        ),
    ] {
        if let Ok(header) = Header::from_bytes(name, value) {
            response.add_header(header);
        }
    }
    response
}

#[cfg(test)]
mod tests;
