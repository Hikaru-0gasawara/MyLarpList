//! The one web client. Only this module talks to the internet.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const KEY_PARAMS: [&str; 6] = ["api_key", "apikey", "key", "token", "client_id", "access_token"];

/// Never carries an address, a header or a key, so it is safe to show and to log.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum NetError {
    #[error("The site did not answer. Check your connection and try again.")]
    NoAnswer,
    #[error("The site answered with an error (status {0}). Try again later.")]
    Status(u16),
    #[error("The site's answer is larger than 16 MB, so it was dropped.")]
    TooBig,
    #[error("Only secure (https) addresses are allowed.")]
    Refused,
}

pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Fetch: Send + Sync {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError>;
}

/// Blanks the value of every key-like query parameter.
pub fn redact(url: &str) -> String {
    let Some((base, query)) = url.split_once('?') else { return url.to_string() };
    let (query, fragment) = match query.split_once('#') {
        Some((q, f)) => (q, Some(f)),
        None => (query, None),
    };
    let params: Vec<String> = query
        .split('&')
        .map(|p| match p.split_once('=') {
            Some((name, _)) if KEY_PARAMS.contains(&name.to_ascii_lowercase().as_str()) => format!("{name}="),
            _ => p.to_string(),
        })
        .collect();
    let mut out = format!("{base}?{}", params.join("&"));
    if let Some(f) = fragment {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn require_https(url: &str) -> Result<(), NetError> {
    if url.starts_with("https://") { Ok(()) } else { Err(NetError::Refused) }
}

/// A call that carries a key (in a header or in the address) never follows a redirect, so the key cannot reach another host.
fn may_follow_redirects(url: &str, headers: &[(&str, &str)]) -> bool {
    headers.is_empty() && redact(url) == url
}

fn host_of(url: &str) -> &str {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..end];
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    authority.split(':').next().unwrap_or(authority)
}

type Clock = Box<dyn Fn() -> Instant + Send + Sync>;
type Sleeper = Box<dyn Fn(Duration) + Send + Sync>;

/// Per-site pacing: at most N calls in any window of D.
pub struct Gate {
    now: Clock,
    sleep: Sleeper,
    seen: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl Gate {
    pub fn new() -> Self {
        Self::with_clock(Box::new(Instant::now), Box::new(std::thread::sleep))
    }

    pub fn with_clock(now: Clock, sleep: Sleeper) -> Self {
        Gate { now, sleep, seen: Mutex::new(HashMap::new()) }
    }

    fn rule(host: &str) -> (usize, Duration) {
        match host {
            "api.tvmaze.com" => (20, Duration::from_secs(10)),
            "api.mangadex.org" => (5, Duration::from_secs(1)),
            _ => (1, Duration::from_secs(1)),
        }
    }

    /// Returns when one more call to `host` is allowed, and counts it.
    pub fn wait(&self, host: &str) {
        let (max, window) = Self::rule(host);
        loop {
            let pause = {
                let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
                let calls = seen.entry(host.to_string()).or_default();
                let now = (self.now)();
                while calls.front().is_some_and(|t| now.duration_since(*t) >= window) {
                    calls.pop_front();
                }
                if calls.len() < max {
                    calls.push_back(now);
                    return;
                }
                window - now.duration_since(calls[0])
            };
            (self.sleep)(pause);
        }
    }
}

/// The real client. Created once, in `run()`.
pub struct Web {
    agent: ureq::Agent,
    gate: Gate,
}

impl Web {
    pub fn new(version: &str) -> Self {
        let config = ureq::Agent::config_builder()
            .user_agent(format!("MyLarpList/{version} (+https://github.com/Hikaru-0gasawara/MyLarpList)"))
            .https_only(true)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(30)))
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::NativeTls)
                    .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Web { agent: config.into(), gate: Gate::new() }
    }
}

impl Fetch for Web {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
        require_https(url)?;
        self.gate.wait(host_of(url));
        let mut request = self.agent.get(url);
        if !may_follow_redirects(url, headers) {
            // A 3xx comes back as an answer (Status), not as an error.
            request = request.config().max_redirects(0).max_redirects_will_error(false).build();
        }
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        // Every ureq error is dropped here on purpose: its text may hold the address.
        let mut response = request.call().map_err(|_| NetError::NoAnswer)?;
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(NetError::Status(status));
        }
        let body = response
            .body_mut()
            .with_config()
            .limit(MAX_BYTES)
            .read_to_vec()
            .map_err(|e| if matches!(e, ureq::Error::BodyExceedsLimit(_)) { NetError::TooBig } else { NetError::NoAnswer })?;
        Ok(Reply { status, body })
    }
}

/// Test double: answers from files in `tests/fixtures/net`.
#[cfg(test)]
pub struct Recorded {
    answers: HashMap<String, (u16, Option<Vec<u8>>)>,
}

#[cfg(test)]
impl Recorded {
    /// Entries are (address without key, status, fixture file). `None` means no answer.
    pub fn new(entries: &[(&str, u16, Option<&str>)]) -> Self {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/net");
        let answers = entries
            .iter()
            .map(|(url, status, file)| {
                let body = file.map(|f| std::fs::read(dir.join(f)).unwrap_or_else(|_| panic!("missing fixture {f}")));
                (redact(url), (*status, body))
            })
            .collect();
        Recorded { answers }
    }
}

#[cfg(test)]
impl Fetch for Recorded {
    fn get(&self, url: &str, _headers: &[(&str, &str)]) -> Result<Reply, NetError> {
        require_https(url)?;
        let key = redact(url);
        let (status, body) = self.answers.get(&key).unwrap_or_else(|| panic!("no recorded reply for {key}"));
        let body = body.clone().ok_or(NetError::NoAnswer)?;
        if !(200..300).contains(status) {
            return Err(NetError::Status(*status));
        }
        Ok(Reply { status: *status, body })
    }
}

impl fmt::Debug for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Reply({}, {} bytes)", self.status, self.body.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A gate on a fake clock; the sleeper moves the clock and counts the pauses.
    fn fake_gate() -> (Gate, Arc<Mutex<Vec<Duration>>>) {
        let t0 = Instant::now();
        let offset = Arc::new(Mutex::new(Duration::ZERO));
        let pauses = Arc::new(Mutex::new(Vec::new()));
        let (o1, o2, p) = (offset.clone(), offset, pauses.clone());
        let gate = Gate::with_clock(
            Box::new(move || t0 + *o1.lock().unwrap()),
            Box::new(move |d| {
                *o2.lock().unwrap() += d;
                p.lock().unwrap().push(d);
            }),
        );
        (gate, pauses)
    }

    #[test]
    fn refuses_plain_http() {
        let none = Recorded::new(&[]);
        assert_eq!(none.get("http://api.tvmaze.com/search/shows?q=x", &[]).unwrap_err(), NetError::Refused);
    }

    #[test]
    fn a_call_with_a_key_never_follows_redirects() {
        assert!(may_follow_redirects("https://x.test/a?q=cats", &[]));
        assert!(!may_follow_redirects("https://x.test/a?apikey=K", &[]));
        assert!(!may_follow_redirects("https://x.test/a?q=1&Token=K", &[]));
        assert!(!may_follow_redirects("https://x.test/a", &[("X-MAL-CLIENT-ID", "K")]));
    }

    #[test]
    fn redact_hides_every_key_param() {
        let url = "https://x.test/a?q=cats&API_KEY=1&apikey=2&Key=3&token=4&client_id=5&access_token=6&page=2";
        assert_eq!(
            redact(url),
            "https://x.test/a?q=cats&API_KEY=&apikey=&Key=&token=&client_id=&access_token=&page=2"
        );
        assert_eq!(redact("https://x.test/a"), "https://x.test/a");
    }

    #[test]
    fn error_text_never_holds_the_url() {
        let err = Recorded::new(&[]).get("http://x.test/?api_key=SEGREDO", &[]).unwrap_err();
        for text in [err.to_string(), format!("{err:?}")] {
            assert!(!text.contains("SEGREDO") && !text.contains("x.test"));
        }
        for e in [NetError::NoAnswer, NetError::Status(500), NetError::TooBig, NetError::Refused] {
            assert!(!e.to_string().contains("://"));
        }
    }

    #[test]
    fn gate_lets_20_tvmaze_calls_in_10_seconds_and_holds_the_21st() {
        let (gate, pauses) = fake_gate();
        for _ in 0..20 {
            gate.wait("api.tvmaze.com");
        }
        assert!(pauses.lock().unwrap().is_empty());
        gate.wait("api.tvmaze.com");
        assert_eq!(*pauses.lock().unwrap(), vec![Duration::from_secs(10)]);
    }

    #[test]
    fn gate_spaces_unknown_hosts_one_per_second() {
        let (gate, pauses) = fake_gate();
        gate.wait("example.org");
        gate.wait("example.org");
        gate.wait("other.org"); // another host has its own count
        assert_eq!(*pauses.lock().unwrap(), vec![Duration::from_secs(1)]);
    }

    #[test]
    fn recorded_answers_known_urls_and_fails_loudly_on_unknown_ones() {
        let rec = Recorded::new(&[
            ("https://api.tvmaze.com/search/shows?q=x&api_key=", 200, Some("tvmaze-search-example.json")),
            ("https://api.tvmaze.com/off", 200, None),
            ("https://api.tvmaze.com/bad", 404, Some("tvmaze-search-example.json")),
        ]);
        let reply = rec.get("https://api.tvmaze.com/search/shows?q=x&api_key=SEGREDO", &[]).unwrap();
        assert_eq!(reply.status, 200);
        assert!(String::from_utf8(reply.body).unwrap().contains("Example Show"));
        assert_eq!(rec.get("https://api.tvmaze.com/off", &[]).unwrap_err(), NetError::NoAnswer);
        assert_eq!(rec.get("https://api.tvmaze.com/bad", &[]).unwrap_err(), NetError::Status(404));

        let unknown = std::panic::catch_unwind(|| {
            let _ = Recorded::new(&[]).get("https://api.tvmaze.com/other?token=SEGREDO", &[]);
        });
        let msg = *unknown.unwrap_err().downcast::<String>().unwrap();
        assert!(msg.contains("https://api.tvmaze.com/other?token=") && !msg.contains("SEGREDO"));
    }
}
