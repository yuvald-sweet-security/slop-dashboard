//! Shows the page to browsers. The page runs here, and the browser gets its changes through a websocket.

use std::collections::VecDeque;
use std::io::{ErrorKind, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, UdpSocket};
use std::path::Path;
use std::pin::Pin;
use std::process::ExitCode;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as Segment, Request, State};
use axum::http::header::{self, HeaderName};
use axum::http::{HeaderMap, HeaderValue, StatusCode, Uri};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use dioxus::prelude::*;
use dioxus_liveview::{LiveViewError, LiveViewPool, interpreter_glue};
use futures_util::{Sink, Stream};
use tokio::time::{Instant, Sleep};

use crate::cinema;
use crate::config::Config;
use crate::engine::{self, Client, Engine, Msg, Post};
use crate::feed::{Input, Reader, feed};
use crate::forge::Forge;
use crate::host::{Shell, page};
use crate::stats::Period;
use crate::ui::{CSS, Scope};

pub const RUNNING: &str = "Slop Meter is already running. Quit it, then start it again.";

const PHONE_CSS: &str = include_str!("phone.css");
const CLIENT_JS: &str = include_str!("client.js");
const ICON: &str = include_str!("../packaging/icon.svg");
/// The page loads again when this changes, so it needs the version.
const INDEX: &str = concat!(
    "<!doctype html><html lang=en><head><meta charset=utf-8><title>Slop Meter</title>",
    "<meta name=viewport content=\"width=device-width,initial-scale=1,viewport-fit=cover\">",
    "<meta name=theme-color content=\"#0a0d1c\">",
    "<link rel=icon href=/icon.svg><link rel=stylesheet href=/style.css>",
    "<script src=/glue.js></script><script src=/client.js defer data-version=",
    env!("CARGO_PKG_VERSION"),
    "></script></head><body><div id=main></div></body></html>"
);
/// The script that applies the changes needs `unsafe-eval`, and the page has inline styles.
const POLICY: &str = "default-src 'none'; script-src 'self' 'unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self'; form-action 'none'; base-uri 'none'; frame-ancestors 'none'";
/// Browsers send something every 30 seconds, or every minute in the background.
const QUIET: Duration = Duration::from_secs(150);
/// A click is much smaller.
const MAX_MESSAGE: usize = 256 * 1024;
const MAX_GIFS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    /// Listen to other devices too.
    pub lan: bool,
    pub port: Option<u16>,
    /// The address of a proxy in front of the server.
    pub url: Option<Url>,
}

/// Where a browser finds the server, without a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Url {
    scheme: &'static str,
    /// With the port, unless it is the usual one.
    host: String,
}

impl Url {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.to_ascii_lowercase();
        let (scheme, rest, usual) = if let Some(rest) = text.strip_prefix("https://") {
            ("https", rest, ":443")
        } else {
            ("http", text.strip_prefix("http://")?, ":80")
        };
        let host = rest.strip_suffix('/').unwrap_or(rest);
        let host = host.strip_suffix(usual).unwrap_or(host);
        let valid = |b: u8| b.is_ascii_alphanumeric() || b".-:[]".contains(&b);
        (!host.is_empty() && host.bytes().all(valid)).then(|| Url {
            scheme,
            host: host.into(),
        })
    }
}

/// Decides who gets in.
struct Gate {
    key: String,
    port: u16,
    lan: bool,
    url: Option<Url>,
}

#[derive(Debug, PartialEq)]
enum Access {
    /// Another website may be behind it.
    Refused,
    /// It doesn't know the key.
    Locked,
    /// It came with the link.
    Welcome,
    Open,
}

impl Gate {
    /// How the browser reached the server, if that is a way that the user chose. Another website can point its own name
    /// to this computer, but it can't make a browser send an IP address or the name of the proxy as the host.
    fn origin(&self, host: &str) -> Option<String> {
        if let Some(url) = &self.url
            && host.eq_ignore_ascii_case(&url.host)
        {
            return Some(format!("{}://{}", url.scheme, url.host));
        }
        let ip = match host.parse::<SocketAddr>() {
            Ok(address) => Some(address.ip()),
            Err(_) => host.trim_matches(['[', ']']).parse().ok(),
        };
        let known = match ip {
            Some(ip) => self.lan || ip.is_loopback(),
            None => host == "localhost" || host == format!("localhost:{}", self.port),
        };
        known.then(|| format!("http://{host}"))
    }

    fn check(&self, uri: &Uri, headers: &HeaderMap) -> Access {
        let Some(origin) = one(headers, &header::HOST).and_then(|host| self.origin(host)) else {
            return Access::Refused;
        };
        // Browsers always send it with a websocket, and other programs can send anything anyway.
        let socket = headers.contains_key(header::UPGRADE);
        let from = headers.contains_key(header::ORIGIN);
        if (socket || from) && one(headers, &header::ORIGIN) != Some(&origin) {
            return Access::Refused;
        }
        let cookie = self.cookie();
        let mut cookies = headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().split_once('='));
        if let Some(key) = uri.query().and_then(|q| q.strip_prefix("key="))
            && uri.path() == "/"
        {
            return if same(key, &self.key) {
                Access::Welcome
            } else {
                Access::Locked
            };
        }
        if cookies.any(|(name, key)| name == cookie && same(key, &self.key)) {
            Access::Open
        } else {
            Access::Locked
        }
    }

    /// Browsers share cookies between the ports of a computer, so the name has the port.
    fn cookie(&self) -> String {
        format!("slop-meter-{}", self.port)
    }

    fn welcome(&self) -> Response {
        let secure = match &self.url {
            Some(url) if url.scheme == "https" => "; Secure",
            _ => "",
        };
        // Not `Strict`, which would leave it out right after a click on the link in another website.
        let cookie = format!(
            "{}={}; Path=/; Max-Age=31536000; HttpOnly; SameSite=Lax{secure}",
            self.cookie(),
            self.key
        );
        let headers = [(header::LOCATION, "/"), (header::SET_COOKIE, &cookie)];
        (StatusCode::SEE_OTHER, headers).into_response()
    }
}

/// The value of a header that is there exactly once.
fn one<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

/// Takes the same time wherever the first difference is.
fn same(a: &str, b: &str) -> bool {
    let differences = a
        .bytes()
        .zip(b.bytes())
        .fold(0, |all, (a, b)| all | (a ^ b));
    a.len() == b.len() && std::hint::black_box(differences) == 0
}

/// The secret in `dir`, which only the user can read. The first time, it makes one up.
fn key(dir: &Path) -> Result<String, String> {
    let path = dir.join("server-key");
    let failed =
        |e: &dyn std::fmt::Display| format!("Slop Meter can't use {}: {e}", path.display());
    match std::fs::read_to_string(&path) {
        Ok(key) => {
            let key = key.trim();
            if key.len() < 32 || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
                return Err(failed(&"it is damaged. Delete it to get a new link."));
            }
            return Ok(key.into());
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(failed(&e)),
    }
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|e| failed(&e))?;
    let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&path)
        .and_then(|mut file| file.write_all(key.as_bytes()))
        .map_err(|e| failed(&e))?;
    Ok(key)
}

/// Ready to listen.
pub struct Server {
    listener: TcpListener,
    gate: Gate,
}

impl Server {
    pub fn bind(dir: &Path, forge: Forge, options: Options) -> Result<Self, String> {
        // They spell "SLOP" and the one after it, because both can run at the same time.
        let port = options.port.unwrap_or(match forge {
            Forge::GitLab => 7567,
            Forge::GitHub => 7568,
        });
        let ip = if options.lan {
            Ipv4Addr::UNSPECIFIED
        } else {
            Ipv4Addr::LOCALHOST
        };
        let key = key(dir)?;
        let listener = TcpListener::bind((ip, port))
            .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
            .map_err(|e| format!("Slop Meter can't listen on port {port}: {e}"))?;
        let port = listener.local_addr().map_or(port, |address| address.port());
        let gate = Gate {
            key,
            port,
            lan: options.lan,
            url: options.url,
        };
        Ok(Server { listener, gate })
    }

    /// The link that lets a browser in, with a QR code if another device can use it.
    pub fn invitation(&self) -> String {
        let gate = &self.gate;
        let address = match &gate.url {
            Some(url) => format!("{}://{}", url.scheme, url.host),
            None => {
                let ip = if gate.lan { own_address() } else { None };
                let ip = ip.unwrap_or(Ipv4Addr::LOCALHOST.into());
                format!("http://{}", SocketAddr::new(ip, gate.port))
            }
        };
        let link = format!("{address}/?key={}", gate.key);
        let text = format!("Open Slop Meter in a browser. The link is a secret:\n{link}");
        let code = qrcode::QrCode::new(&link)
            .ok()
            .filter(|_| gate.lan || gate.url.is_some());
        match code {
            Some(code) => {
                // Light on dark, as most terminals are.
                let code = code
                    .render::<qrcode::render::unicode::Dense1x2>()
                    .dark_color(qrcode::render::unicode::Dense1x2::Light)
                    .light_color(qrcode::render::unicode::Dense1x2::Dark)
                    .build();
                format!("{text}\n{code}")
            }
            None => text,
        }
    }

    /// Serves on its own thread. Takes the lines for the pages.
    pub fn run(self, forge: Forge, post: impl Post) -> Sender<Arc<str>> {
        let (lines, received) = channel::<Arc<str>>();
        let (reader, input) = feed(forge);
        let post = Mutex::new(post);
        let _ = SHARED.set(Shared {
            input,
            reader,
            post: Box::new(move |msg| post.lock().unwrap_or_else(PoisonError::into_inner)(msg)),
            gifs: Mutex::default(),
        });
        std::thread::spawn(move || {
            for line in received {
                shared().reader.read(&line);
            }
        });
        std::thread::spawn(move || {
            let served = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .and_then(|runtime| {
                    runtime.block_on(async {
                        let listener = tokio::net::TcpListener::from_std(self.listener)?;
                        axum::serve(listener, router(self.gate)).await
                    })
                });
            if let Err(e) = served {
                eprintln!("the server stopped: {e}");
            }
        });
        lines
    }
}

/// The one that other devices in the network most likely reach.
fn own_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // This sends nothing. It only looks up the way to an address that is reserved for documentation.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

/// Runs only the server, without anything on the screen.
pub fn run(forge: Forge, made_up: bool, config: &Config, options: Options) -> ExitCode {
    let started = || {
        let dir = engine::dir(forge, made_up);
        let lock = engine::lock(&dir)?.ok_or(RUNNING)?;
        let server = Server::bind(&dir, forge, options)?;
        Ok::<_, String>((dir, lock, server))
    };
    let (dir, _lock, server) = match started() {
        Ok(started) => started,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    println!("{}", server.invitation());
    let (post, messages) = channel();
    let post = move |msg| drop(post.send(msg));
    let mut engine = Engine::start(forge, made_up, dir, config, post.clone());
    engine.connect(Client::Server, server.run(forge, post));
    for msg in messages {
        if let Err(message) = engine.handle(msg) {
            eprintln!("{message}");
        }
    }
    ExitCode::SUCCESS
}

/// What all browsers share.
struct Shared {
    input: Input,
    reader: Reader,
    post: Box<dyn Fn(Msg) + Send + Sync>,
    /// The latest ones, with their numbers.
    gifs: Mutex<VecDeque<(u64, Bytes)>>,
}

static SHARED: OnceLock<Shared> = OnceLock::new();

fn shared() -> &'static Shared {
    SHARED.get().expect("set before serving")
}

fn router(gate: Gate) -> Router {
    let pool = LiveViewPool::new();
    let glue = interpreter_glue("/ws");
    let glue = glue.trim().trim_start_matches("<script>");
    let glue = Bytes::from(glue.trim_end_matches("</script>").to_string());
    let file = |kind: &'static str, body: Bytes| {
        get(move || async move { ([(header::CONTENT_TYPE, kind)], body) })
    };
    let script = "text/javascript; charset=utf-8";
    Router::new()
        .route("/", file("text/html; charset=utf-8", INDEX.into()))
        .route("/glue.js", file(script, glue))
        .route("/client.js", file(script, CLIENT_JS.into()))
        .route(
            "/style.css",
            file("text/css; charset=utf-8", [CSS, PHONE_CSS].concat().into()),
        )
        .route("/icon.svg", file("image/svg+xml", ICON.into()))
        .route("/gif/{number}", get(gif))
        .route(
            "/ws",
            get(move |uri: Uri, socket: WebSocketUpgrade| async move {
                let start = view(uri.query().unwrap_or_default());
                socket
                    .max_message_size(MAX_MESSAGE)
                    .on_upgrade(move |socket| async move {
                        let make =
                            move || VirtualDom::new_with_props(Session, SessionProps { start });
                        let _ = pool.launch_virtualdom(Line::new(socket), make).await;
                    })
            }),
        )
        .layer(from_fn_with_state(Arc::new(gate), guard))
}

/// Runs before everything else, also for paths that don't exist.
async fn guard(State(gate): State<Arc<Gate>>, request: Request, next: Next) -> Response {
    let mut response = match gate.check(request.uri(), request.headers()) {
        Access::Refused => StatusCode::FORBIDDEN.into_response(),
        Access::Locked => (
            StatusCode::UNAUTHORIZED,
            "Open the link that Slop Meter printed when it started.",
        )
            .into_response(),
        Access::Welcome => gate.welcome(),
        Access::Open => next.run(request).await,
    };
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    response
}

async fn gif(Segment(number): Segment<u64>) -> Response {
    let gifs = shared().gifs.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((_, gif)) = gifs.iter().find(|(n, _)| *n == number) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let name = format!("attachment; filename=\"{}\"", cinema::file_name());
    let headers = [
        (header::CONTENT_TYPE, "image/gif"),
        (header::CONTENT_DISPOSITION, &name),
    ];
    (headers, gif.clone()).into_response()
}

/// What the browser showed before the connection broke, like `Team,Week`.
fn view(query: &str) -> (Scope, Period) {
    let (scope, period) = query.split_once(',').unwrap_or_default();
    (
        Scope::ALL
            .into_iter()
            .find(|s| s.name() == scope)
            .unwrap_or_default(),
        Period::ALL
            .into_iter()
            .find(|p| p.name() == period)
            .unwrap_or_default(),
    )
}

/// Runs a function of `client.js` in the browser.
fn call(function: &str, argument: &str) {
    let argument = serde_json::Value::from(argument);
    document::eval(&format!("slop.{function}({argument})"));
}

/// The page of one browser.
#[component]
fn Session(start: (Scope, Period)) -> Element {
    let date = use_signal(|| None);
    let ongif = use_callback(|gif: Vec<u8>| {
        let mut gifs = shared().gifs.lock().unwrap_or_else(PoisonError::into_inner);
        let number = gifs.back().map_or(0, |(number, _)| number + 1);
        gifs.push_back((number, gif.into()));
        if gifs.len() > MAX_GIFS {
            gifs.pop_front();
        }
        call("download", &format!("/gif/{number}"));
        String::new()
    });
    page(Shell {
        input: &shared().input,
        date,
        start,
        onview: |scope, period| call("keep", &format!("{},{}", scope.name(), period.name())),
        open: |url| call("open", url),
        tell: |line| {
            let shared = shared();
            // The other browsers get it too.
            shared.reader.read(line);
            if let Some(msg) = Msg::read(Client::Server, line) {
                (shared.post)(msg);
            }
        },
        ongif: Some(ongif),
    })
}

/// A websocket that ends when the browser is gone without a word.
struct Line {
    socket: WebSocket,
    quiet: Pin<Box<Sleep>>,
}

impl Line {
    fn new(socket: WebSocket) -> Self {
        let quiet = Box::pin(tokio::time::sleep(QUIET));
        Line { socket, quiet }
    }
}

impl Stream for Line {
    type Item = Result<Vec<u8>, LiveViewError>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Option<Self::Item>> {
        match Pin::new(&mut self.socket).poll_next(cx) {
            Poll::Ready(Some(Ok(message))) => {
                self.quiet.as_mut().reset(Instant::now() + QUIET);
                Poll::Ready(Some(Ok(message.into_data().into())))
            }
            Poll::Ready(_) => Poll::Ready(None),
            Poll::Pending => {
                ready!(self.quiet.as_mut().poll(cx));
                Poll::Ready(None)
            }
        }
    }
}

impl Sink<Vec<u8>> for Line {
    type Error = LiveViewError;

    fn poll_ready(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Result<(), Self::Error>> {
        let ready = Pin::new(&mut self.socket).poll_ready(cx);
        ready.map_err(|_| LiveViewError::SendingFailed)
    }

    fn start_send(mut self: Pin<&mut Self>, item: Vec<u8>) -> Result<(), Self::Error> {
        let message = Message::Binary(item.into());
        let sent = Pin::new(&mut self.socket).start_send(message);
        sent.map_err(|_| LiveViewError::SendingFailed)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Result<(), Self::Error>> {
        let flushed = Pin::new(&mut self.socket).poll_flush(cx);
        flushed.map_err(|_| LiveViewError::SendingFailed)
    }

    fn poll_close(mut self: Pin<&mut Self>, cx: &mut Context) -> Poll<Result<(), Self::Error>> {
        let closed = Pin::new(&mut self.socket).poll_close(cx);
        closed.map_err(|_| LiveViewError::SendingFailed)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::TcpStream;

    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";

    fn gate(lan: bool, url: Option<&str>) -> Gate {
        Gate {
            key: KEY.into(),
            port: 7567,
            lan,
            url: url.map(|url| Url::parse(url).unwrap()),
        }
    }

    fn check(gate: &Gate, uri: &str, headers: &[(&'static str, &str)]) -> Access {
        let mut map = HeaderMap::new();
        for (name, value) in headers {
            map.append(*name, value.parse().unwrap());
        }
        gate.check(&uri.parse().unwrap(), &map)
    }

    #[test]
    fn only_the_key_opens() {
        let gate = gate(false, None);
        let host = ("host", "localhost:7567");
        let visit = |uri: &str, cookie: &str| check(&gate, uri, &[host, ("cookie", cookie)]);
        let good = format!("slop-meter-7567={KEY}");
        for path in ["/", "/?", "/ws", "/style.css", "/gif/0", "/nothing"] {
            assert_eq!(check(&gate, path, &[host]), Access::Locked, "{path}");
            assert_eq!(visit(path, &good), Access::Open, "{path}");
            for bad in [
                "slop-meter-7567=",
                &good[..good.len() - 1],
                &format!("{good}0"),
                &good.replace("7567", "7568"),
                &good.replace("9a", "9b"),
            ] {
                assert_eq!(visit(path, bad), Access::Locked, "{path} {bad}");
            }
        }
        assert_eq!(visit("/", &format!("a=b; {good}; c=d")), Access::Open);
        assert_eq!(
            check(&gate, &format!("/?key={KEY}"), &[host]),
            Access::Welcome
        );
        assert_eq!(
            check(&gate, &format!("/ws?key={KEY}"), &[host]),
            Access::Locked
        );
        assert_eq!(check(&gate, "/?key=", &[host]), Access::Locked);
        assert_eq!(visit("/?key=wrong", &good), Access::Locked);
    }

    #[test]
    fn names_of_other_websites_are_refused() {
        let cookie = format!("slop-meter-7567={KEY}");
        let visit = |gate: &Gate, host| check(gate, "/", &[("host", host), ("cookie", &cookie)]);
        let local = gate(false, None);
        for host in [
            "localhost",
            "localhost:7567",
            "127.0.0.1:7567",
            "[::1]:7567",
        ] {
            assert_eq!(visit(&local, host), Access::Open, "{host}");
        }
        let elsewhere = [
            "evil.example",
            "localhost.evil.example:7567",
            "127.0.0.1.evil.example",
            "",
        ];
        for host in elsewhere.into_iter().chain(["192.0.2.7:7567"]) {
            assert_eq!(visit(&local, host), Access::Refused, "{host}");
        }
        let lan = gate(true, None);
        assert_eq!(visit(&lan, "192.0.2.7:7567"), Access::Open);
        assert_eq!(visit(&lan, "[2001:db8::7]:7567"), Access::Open);
        let proxied = gate(false, Some("https://Slop.example.com:443/"));
        assert_eq!(visit(&proxied, "slop.example.com"), Access::Open);
        for gate in [&lan, &proxied] {
            for host in elsewhere {
                assert_eq!(visit(gate, host), Access::Refused, "{host}");
            }
        }
        // Without a host, or with two of them, nobody knows.
        assert_eq!(check(&local, "/", &[("cookie", &cookie)]), Access::Refused);
        let twice = [
            ("host", "localhost"),
            ("host", "localhost"),
            ("cookie", &cookie),
        ];
        assert_eq!(check(&local, "/", &twice), Access::Refused);
    }

    #[test]
    fn other_websites_cannot_connect() {
        let cookie = format!("slop-meter-7567={KEY}");
        let visit = |gate: &Gate, host, more: &[(&'static str, &str)]| {
            let mut headers = vec![("host", host), ("cookie", &*cookie)];
            headers.extend(more);
            check(gate, "/ws", &headers)
        };
        let local = gate(false, None);
        let host = "127.0.0.1:7567";
        let socket = ("upgrade", "websocket");
        let own = ("origin", "http://127.0.0.1:7567");
        assert_eq!(visit(&local, host, &[socket, own]), Access::Open);
        assert_eq!(visit(&local, host, &[socket]), Access::Refused);
        assert_eq!(visit(&local, host, &[socket, own, own]), Access::Refused);
        for origin in [
            "null",
            "http://evil.example",
            "http://127.0.0.1:9999",
            "http://localhost:7567",
            "https://127.0.0.1:7567",
        ] {
            let origin = ("origin", origin);
            assert_eq!(visit(&local, host, &[socket, origin]), Access::Refused);
            assert_eq!(visit(&local, host, &[origin]), Access::Refused);
        }
        let proxied = gate(false, Some("https://slop.example.com"));
        let host = "slop.example.com";
        let own = ("origin", "https://slop.example.com");
        assert_eq!(visit(&proxied, host, &[socket, own]), Access::Open);
        let plain = ("origin", "http://slop.example.com");
        assert_eq!(visit(&proxied, host, &[socket, plain]), Access::Refused);
    }

    #[test]
    fn addresses_have_no_path() {
        let parse = |text| Url::parse(text).map(|url| (url.scheme, url.host));
        assert_eq!(
            parse("http://a.example:80"),
            Some(("http", "a.example".into()))
        );
        assert_eq!(
            parse("https://a.example:8443/"),
            Some(("https", "a.example:8443".into()))
        );
        for bad in [
            "a.example",
            "ftp://a.example",
            "https://",
            "https://a.example/b",
            "https://b@a.example",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_key_stays_the_same_and_private() {
        let dir = std::env::temp_dir().join(format!("slop-meter-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = key(&dir).unwrap();
        assert_eq!(first.len(), 64);
        assert_eq!(key(&dir).unwrap(), first);
        let file = dir.join("server-key");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        std::fs::remove_file(&file).unwrap();
        assert_ne!(key(&dir).unwrap(), first);
        std::fs::write(&file, "").unwrap();
        assert!(key(&dir).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Over a real connection, because the gate has to be in front of every route.
    #[test]
    fn nothing_is_served_without_the_key() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let gate = Gate {
            port: address.port(),
            ..gate(false, None)
        };
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread();
            let runtime = { runtime }.enable_all().build().unwrap();
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                axum::serve(listener, router(gate)).await.unwrap();
            });
        });
        let ask = |path: &str, more: &str| {
            let mut stream = TcpStream::connect(address).unwrap();
            let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\n{more}\r\n");
            stream.write_all(request.as_bytes()).unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).unwrap();
            answer
        };
        let close = "Connection: close\r\n";
        let cookie = format!("Cookie: slop-meter-{}={KEY}\r\n", address.port());
        let socket = format!(
            "Connection: Upgrade, close\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: AAAAAAAAAAAAAAAAAAAAAA==\r\nOrigin: http://{address}\r\n"
        );
        for path in [
            "/",
            "/ws",
            "/glue.js",
            "/client.js",
            "/style.css",
            "/icon.svg",
            "/gif/0",
            "/x",
        ] {
            let answer = ask(path, close);
            assert!(answer.starts_with("HTTP/1.1 401"), "{path}: {answer}");
            assert!(!answer.contains("set-cookie"), "{path}");
        }
        assert!(ask("/ws", &socket).starts_with("HTTP/1.1 401"));
        let foreign = format!(
            "{cookie}{}",
            socket.replace("Origin: http://", "Origin: http://evil.")
        );
        assert!(ask("/ws", &foreign).starts_with("HTTP/1.1 403"));

        let welcome = ask(&format!("/?key={KEY}"), close);
        assert!(welcome.starts_with("HTTP/1.1 303"), "{welcome}");
        assert!(welcome.contains("HttpOnly; SameSite=Lax"));
        let page = ask("/", &format!("{close}{cookie}"));
        assert!(
            page.starts_with("HTTP/1.1 200") && page.contains("id=main"),
            "{page}"
        );
        assert!(page.contains("content-security-policy"));
        assert!(ask("/x", &format!("{close}{cookie}")).starts_with("HTTP/1.1 404"));
    }

    #[test]
    fn a_page_comes_back_as_it_was() {
        assert_eq!(view("Team,Week"), (Scope::Team, Period::Week));
        assert_eq!(view(""), (Scope::Mine, Period::Day));
        assert_eq!(view("x,Month"), (Scope::Mine, Period::Month));
    }
}
