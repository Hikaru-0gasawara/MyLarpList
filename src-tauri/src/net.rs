//! The one web client. Only this module talks to the internet.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io::Read;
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
    #[error("The site's answer could not be read. Try again later.")]
    Unreadable,
    #[error("The site asked the app to slow down. Try again in a minute.")]
    Busy,
    /// A fixed sentence of a Source module, never built from a reply, an address or a key.
    #[error("{0}")]
    Said(&'static str),
}

impl NetError {
    /// Whether it goes away by itself: no connection, too many calls, or the site itself has trouble.
    pub fn passes(&self) -> bool {
        matches!(self, NetError::NoAnswer | NetError::Busy | NetError::Status(500..))
    }
}

/// Why the body of an answer did not come whole. A connection cut in the middle is one that did not answer.
fn broken(e: ureq::Error) -> NetError {
    match e {
        ureq::Error::BodyExceedsLimit(_) => NetError::TooBig,
        ureq::Error::Io(_) | ureq::Error::Timeout(_) => NetError::NoAnswer,
        _ => NetError::Unreadable,
    }
}

pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Fetch: Send + Sync {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError>;
    /// Same rules as `get`, and never follows a redirect.
    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError>;
    /// A call to a server of the person, which may be in their house, with its key in a header. Never follows a redirect. `post`: the body of a POST.
    fn own(&self, _url: &str, _key: &str, _post: Option<&str>) -> Result<Reply, NetError> {
        Err(NetError::Refused)
    }
    /// A big download, resumable from byte `from` when `tag` is the validator the last call returned. Only on `hosts`.
    fn stream(&self, _url: &str, _hosts: &[&str], _from: u64, _tag: Option<&str>) -> Result<Opened, NetError> {
        Err(NetError::Refused)
    }
}

/// An open download. The body is not limited to 16 MB: the caller keeps its own cap.
pub struct Opened {
    /// The body starts at byte 0, so the stored part must be emptied.
    pub restart: bool,
    /// The validator to keep for the next resume. `None`: it cannot be resumed.
    pub tag: Option<String>,
    /// Size of the whole file, when known.
    pub total: Option<u64>,
    pub body: Box<dyn Read + Send>,
}

/// Same site (ignoring case), or, for an entry that starts with ".", a subdomain of it (not the bare domain).
pub fn host_allowed(host: &str, hosts: &[&str]) -> bool {
    let host = host.to_ascii_lowercase();
    hosts.iter().any(|h| {
        let h = h.to_ascii_lowercase();
        if h.starts_with('.') { host.len() > h.len() && host.ends_with(&h) } else { host == h }
    })
}

/// Where a redirect goes: an absolute https address on an allowed site, or a path on the current site. Anything else is `Refused`.
pub fn next_hop(current: &str, location: &str, hosts: &[&str]) -> Result<String, NetError> {
    if location.starts_with("https://") {
        return if host_allowed(host_of(location), hosts) { Ok(location.to_string()) } else { Err(NetError::Refused) };
    }
    if location.starts_with('/') && !location.starts_with("//") && !location.contains('\\') {
        let rest = current.strip_prefix("https://").ok_or(NetError::Refused)?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        return Ok(format!("https://{}{location}", &rest[..end]));
    }
    Err(NetError::Refused)
}

/// Reads "bytes a-b/total" and "bytes a-b/*" as (a, total).
fn content_range(v: &str) -> Option<(u64, Option<u64>)> {
    let (span, total) = v.trim().strip_prefix("bytes ")?.split_once('/')?;
    let start = span.split_once('-')?.0.trim().parse().ok()?;
    let total = match total.trim() {
        "*" => None,
        t => Some(t.parse().ok()?),
    };
    Some((start, total))
}

/// What one call got back, before the status is judged.
#[derive(Debug)]
struct Answer {
    status: u16,
    retry_after: Option<String>,
    location: Option<String>,
    body: Vec<u8>,
}

/// A 429 waits for `Retry-After` (up to 10 s; 2 s without it) and tries once more. A longer wait or a second 429 is `Busy`.
/// So does a 503 that says how long to wait, as MusicBrainz answers when it is full; a second one stays a 503.
fn retry_on_429(mut once: impl FnMut() -> Result<Answer, NetError>, sleep: &dyn Fn(Duration)) -> Result<Answer, NetError> {
    let first = once()?;
    let asked = first.retry_after.as_deref().map(|v| v.trim().parse::<u64>());
    let wait = match (first.status, asked) {
        (429, None) => 2,
        (429 | 503, Some(Ok(s))) if s <= 10 => s,
        (429, _) => return Err(NetError::Busy),
        _ => return Ok(first),
    };
    sleep(Duration::from_secs(wait));
    let second = once()?;
    if second.status == 429 { Err(NetError::Busy) } else { Ok(second) }
}

/// Who may serve the images of a Source. No image comes from any other site.
pub fn image_hosts(source: &str) -> &'static [&'static str] {
    match source {
        "tmdb" => &["image.tmdb.org"],
        "tvmaze" => &["static.tvmaze.com"],
        "kitsu" => &["media.kitsu.app"],
        "myanimelist" => &["api-cdn.myanimelist.net", "cdn.myanimelist.net"],
        "mangadex" => &["uploads.mangadex.org"],
        "mangaupdates" => &["cdn.mangaupdates.com"],
        "openlibrary" => &["covers.openlibrary.org"],
        "wikipedia" => &["upload.wikimedia.org", "thumb.wikimedia.org"],
        "steam" => &["shared.akamai.steamstatic.com", "shared.fastly.steamstatic.com", "shared.cloudflare.steamstatic.com"],
        "igdb" => &["images.igdb.com"],
        "vndb" => &["t.vndb.org", "s.vndb.org"],
        "musicbrainz" => &["coverartarchive.org"],
        "comicvine" => &["comicvine.gamespot.com"],
        "gcd" => &["files1.comics.org"],
        "itunes" => &["is1-ssl.mzstatic.com", "is2-ssl.mzstatic.com", "is3-ssl.mzstatic.com", "is4-ssl.mzstatic.com", "is5-ssl.mzstatic.com"],
        "librivox" => &["archive.org"],
        "boardgamegeek" => &["cf.geekdo-images.com"],
        "youtube" => &["i.ytimg.com"],
        "mangabaka" => &["cdn.mangabaka.org"],
        _ => &[],
    }
}

/// Whether this address is on a site of the Source.
pub fn serves(source: &str, url: &str) -> bool {
    image_hosts(source).iter().any(|h| h.eq_ignore_ascii_case(host_of(url)))
}

/// Downloads a cover or a thumbnail: only from a site of the Source, never with a header, only PNG, JPEG or WebP up to 10 MB.
pub fn fetch_image(f: &dyn Fetch, source: &str, url: &str) -> Result<(Vec<u8>, &'static str), NetError> {
    require_public(url)?;
    if !serves(source, url) {
        return Err(NetError::Refused);
    }
    let body = f.get(url, &[])?.body;
    if body.len() as u64 > 10 * 1024 * 1024 {
        return Err(NetError::TooBig);
    }
    let ext = crate::covers::extension(&body).ok_or(NetError::Unreadable)?;
    Ok((body, ext))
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

/// Only https, and never this computer or the network of the house: an address may come from a reply, such as that of the feed of a podcast.
/// shortcut: a public name that leads to a private address still passes, look at the address itself if a Source ever needs it.
fn require_public(url: &str) -> Result<(), NetError> {
    let host = host_of(url).trim_end_matches('.').to_ascii_lowercase();
    let public = host.rsplit_once('.').is_some_and(|(_, last)| last.bytes().any(|b| b.is_ascii_alphabetic()) && !last.starts_with("0x") && !["local", "localhost", "internal", "lan", "home", "arpa"].contains(&last));
    if url.starts_with("https://") && public { Ok(()) } else { Err(NetError::Refused) }
}

/// Whether the address is of this computer or of the network of the house.
pub(crate) fn at_home(url: &str) -> bool {
    use std::net::IpAddr;
    let Some(host) = url.parse::<ureq::http::Uri>().ok().and_then(|u| u.host().map(|h| h.trim_matches(['[', ']']).trim_end_matches('.').to_ascii_lowercase())) else { return false };
    match host.parse() {
        // 100.64.0.0/10 is the network that joins the devices of one person from afar.
        Ok(IpAddr::V4(ip)) => ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64,
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.segments()[0] & 0xfe00 == 0xfc00 || ip.segments()[0] & 0xffc0 == 0xfe80,
        Err(_) => !host.is_empty() && host.rsplit_once('.').is_none_or(|(_, last)| ["local", "localhost", "internal", "lan", "home", "arpa"].contains(&last)),
    }
}

/// The key of a server never crosses the internet in the open.
fn require_own(url: &str) -> Result<(), NetError> {
    if url.starts_with("https://") || url.starts_with("http://") && at_home(url) { Ok(()) } else { Err(NetError::Said("Without https, only an address of your own network can be used: the key would cross the internet in the open.")) }
}

/// Where a redirect of a plain call goes: any public site, always by https.
fn moved(current: &str, location: &str) -> Result<String, NetError> {
    let next = match location.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None if location.starts_with("https://") => location.to_owned(),
        None => next_hop(current, location, &[])?,
    };
    require_public(&next).map(|()| next)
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
            // Wikimedia allows 200 a minute: the few calls of one work go at once, and a long check stays near one a second.
            "www.wikidata.org" | "pt.wikipedia.org" | "en.wikipedia.org" => (10, Duration::from_secs(10)),
            // IGDB allows 4 a second, and Steam 100,000 a day.
            "api.igdb.com" | "api.steampowered.com" => (4, Duration::from_secs(1)),
            // The store of Steam has no written limit, and is known to refuse after about 200 in 5 minutes.
            "store.steampowered.com" => (3, Duration::from_secs(5)),
            // VNDB allows 200 in 5 minutes.
            "api.vndb.org" => (6, Duration::from_secs(10)),
            // MangaBaka allows 30 searches a minute, five at once.
            "api.mangabaka.org" => (5, Duration::from_secs(10)),
            // Apple allows about 20 a minute.
            "itunes.apple.com" => (10, Duration::from_secs(30)),
            // TMDB allows about 40 a second.
            "api.mangadex.org" | "api.themoviedb.org" => (5, Duration::from_secs(1)),
            "image.tmdb.org" | "static.tvmaze.com" | "media.kitsu.app" | "cdn.myanimelist.net" | "api-cdn.myanimelist.net" | "uploads.mangadex.org" | "cdn.mangaupdates.com"
            | "covers.openlibrary.org" | "upload.wikimedia.org" | "thumb.wikimedia.org" | "images.igdb.com" | "t.vndb.org" | "coverartarchive.org" | "archive.org" | "cdn.mangabaka.org" | "i.ytimg.com" | "cf.geekdo-images.com" => (5, Duration::from_secs(1)),
            _ if host.ends_with(".steamstatic.com") || host.ends_with(".mzstatic.com") => (5, Duration::from_secs(1)),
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
    offline: bool,
}

impl Web {
    /// `offline` answers every call with `NoAnswer` and never opens a connection (the smoke check).
    pub fn new(version: &str, offline: bool) -> Self {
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
        Web { agent: config.into(), gate: Gate::new(), offline }
    }

    /// One paced call. `post` is the body of a POST, `None` for a GET. Each place a redirect leads to is looked at before it is asked.
    fn call(&self, url: &str, headers: &[(&str, &str)], post: Option<&str>) -> Result<Reply, NetError> {
        if self.offline {
            return Err(NetError::NoAnswer);
        }
        require_public(url)?;
        let follow = post.is_none() && may_follow_redirects(url, headers);
        let mut at = url.to_owned();
        for _ in 0..=5 {
            let once = || {
                self.gate.wait(host_of(&at));
                self.once(&at, headers, post, true)
            };
            let Answer { status, location, body, .. } = retry_on_429(once, &std::thread::sleep)?;
            match location.filter(|_| follow && matches!(status, 301 | 302 | 303 | 307 | 308)) {
                Some(next) => at = moved(&at, &next)?,
                None if (200..300).contains(&status) => return Ok(Reply { status, body }),
                None => return Err(NetError::Status(status)),
            }
        }
        Err(NetError::Refused)
    }

    fn once(&self, url: &str, headers: &[(&str, &str)], post: Option<&str>, secure: bool) -> Result<Answer, NetError> {
        // Every ureq error is dropped here on purpose: its text may hold the address.
        // A 3xx comes back as an answer, not as an error.
        let mut response = match post {
            None => {
                let mut request = self.agent.get(url).config().https_only(secure).max_redirects(0).max_redirects_will_error(false).build();
                for (name, value) in headers {
                    request = request.header(*name, *value);
                }
                request.call()
            }
            Some(body) => {
                let mut request = self.agent.post(url).config().https_only(secure).max_redirects(0).max_redirects_will_error(false).build();
                if !headers.iter().any(|(name, _)| name.eq_ignore_ascii_case("content-type")) {
                    request = request.header("Content-Type", "application/json");
                }
                for (name, value) in headers {
                    request = request.header(*name, *value);
                }
                request.send(body)
            }
        }
        .map_err(|_| NetError::NoAnswer)?;
        let status = response.status().as_u16();
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let (retry_after, location) = (header("retry-after"), header("location"));
        let body = if (200..300).contains(&status) {
            response
                .body_mut()
                .with_config()
                .limit(MAX_BYTES)
                .read_to_vec()
                .map_err(broken)?
        } else {
            Vec::new()
        };
        Ok(Answer { status, retry_after, location, body })
    }
}

/// The headers of a `stream` call. `Range` only goes with its `If-Range` tag: without one the whole file is asked for.
fn stream_headers(from: u64, tag: Option<&str>) -> Vec<(&'static str, String)> {
    let mut out = vec![("Accept-Encoding", "identity".to_string())];
    if let (true, Some(t)) = (from > 0, tag) {
        out.push(("Range", format!("bytes={from}-")));
        out.push(("If-Range", t.to_string()));
    }
    out
}

enum Verdict {
    Follow(String),
    Open { restart: bool, tag: Option<String>, total: Option<u64> },
}

/// What one answer means for `stream`, from its status and a header lookup.
fn judge(status: u16, from: u64, tag: Option<&str>, header: &dyn Fn(&str) -> Option<String>) -> Result<Verdict, NetError> {
    match status {
        301 | 302 | 303 | 307 | 308 => return header("location").map(Verdict::Follow).ok_or(NetError::Status(status)),
        429 => return Err(NetError::Busy),
        200 | 206 => {}
        other => return Err(NetError::Status(other)),
    }
    let validator = header("etag").or_else(|| header("last-modified"));
    let length = header("content-length").and_then(|v| v.trim().parse::<u64>().ok());
    if status == 206 {
        let (start, total) = header("content-range").and_then(|v| content_range(&v)).ok_or(NetError::Unreadable)?;
        // A 206 from another version of the file must not be glued to the part we have.
        if start != from || validator.as_deref().zip(tag).is_some_and(|(v, t)| v != t) {
            return Err(NetError::Unreadable);
        }
        return Ok(Verdict::Open { restart: false, tag: validator.or(tag.map(str::to_owned)), total });
    }
    // Without a length and `Accept-Ranges: bytes` a later resume could not be trusted.
    let ranges = header("accept-ranges").is_some_and(|v| v.to_ascii_lowercase().contains("bytes"));
    Ok(Verdict::Open { restart: true, tag: if ranges && length.is_some() { validator } else { None }, total: length })
}

impl Web {
    /// See `Fetch::stream`. `identity` keeps the bytes as the site stores them: ureq would unpack gzip and hide the real size.
    fn open(&self, url: &str, hosts: &[&str], from: u64, tag: Option<&str>) -> Result<Opened, NetError> {
        if self.offline {
            return Err(NetError::NoAnswer);
        }
        require_public(url)?;
        let mut url = url.to_string();
        for _ in 0..=5 {
            if !host_allowed(host_of(&url), hosts) {
                return Err(NetError::Refused);
            }
            self.gate.wait(host_of(&url));
            let mut request = self
                .agent
                .get(&url)
                .config()
                .max_redirects(0)
                .max_redirects_will_error(false)
                .timeout_global(Some(Duration::from_secs(600)))
                .build();
            for (name, value) in stream_headers(from, tag) {
                request = request.header(name, value);
            }
            // Every ureq error is dropped here on purpose: its text may hold the address.
            let response = request.call().map_err(|_| NetError::NoAnswer)?;
            let header = |n: &str| response.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_owned);
            match judge(response.status().as_u16(), from, tag, &header)? {
                Verdict::Follow(location) => url = next_hop(&url, &location, hosts)?,
                Verdict::Open { restart, tag, total } => {
                    return Ok(Opened { restart, tag, total, body: Box::new(response.into_body().into_reader()) });
                }
            }
        }
        Err(NetError::Refused)
    }
}

impl Fetch for Web {
    fn stream(&self, url: &str, hosts: &[&str], from: u64, tag: Option<&str>) -> Result<Opened, NetError> {
        self.open(url, hosts, from, tag)
    }

    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
        self.call(url, headers, None)
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError> {
        self.call(url, headers, Some(body))
    }

    fn own(&self, url: &str, key: &str, post: Option<&str>) -> Result<Reply, NetError> {
        require_own(url)?;
        // The smoke check has a server of its own on this computer.
        if self.offline && !url.starts_with("http://127.0.0.1:") {
            return Err(NetError::NoAnswer);
        }
        let Answer { status, body, .. } = self.once(url, &[("Authorization", &format!("Bearer {key}"))], post, false)?;
        if (200..300).contains(&status) { Ok(Reply { status, body }) } else { Err(NetError::Status(status)) }
    }
}

/// Test double: answers from files in `tests/fixtures/net`.
#[cfg(test)]
pub struct Recorded {
    answers: HashMap<String, (u16, Option<Vec<u8>>)>,
    served: HashMap<String, (Served, Vec<u8>)>,
    streamed: Mutex<Vec<(String, u64, Option<String>)>>,
    no_total: Vec<String>,
    bad_resume: Vec<String>,
}

/// A file `Recorded` serves to `stream`. `ranges` and `tag` work the way the real site's `Accept-Ranges` and ETag do.
#[cfg(test)]
#[derive(Clone)]
pub struct Served {
    /// Relative to `tests/fixtures`.
    pub file: &'static str,
    /// Serve the file compressed (made on the spot).
    pub gzip: bool,
    pub ranges: bool,
    pub tag: Option<&'static str>,
    /// Call number i breaks with a read error at this absolute byte.
    pub cuts: &'static [u64],
}

/// Gives `data` up to `cut`, then a read error.
#[cfg(test)]
struct Broken {
    data: std::io::Cursor<Vec<u8>>,
}

#[cfg(test)]
impl Read for Broken {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.data.read(buf)? {
            0 => Err(std::io::Error::other("cut")),
            n => Ok(n),
        }
    }
}

#[cfg(test)]
impl Recorded {
    /// A POST entry is written `"POST <address> <body>"`; the address is redacted like any other.
    fn key(entry: &str) -> String {
        match entry.strip_prefix("POST ").and_then(|r| r.split_once(' ')) {
            Some((url, body)) => format!("POST {} {body}", redact(url)),
            None => redact(entry),
        }
    }

    fn answer(&self, key: String) -> Result<Reply, NetError> {
        // Wikipedia fills gaps of most works: a test that says nothing of it means that it does not know the work.
        if key.starts_with("https://www.wikidata.org/") && !self.answers.keys().any(|k| k.starts_with("https://www.wikidata.org/")) {
            return Ok(Reply { status: 200, body: br#"{"query":{"search":[]}}"#.to_vec() });
        }
        // The same for the photos of the people it names, and for the people of Kitsu.
        if key.contains("&prop=pageimages&piprop=thumbnail&pithumbsize=300") && !self.answers.contains_key(&key) || key.starts_with("https://kitsu.app/") && (key.contains("/castings?") || key.contains("/staff?")) && !self.answers.contains_key(&key) {
            return Ok(Reply { status: 200, body: br#"{"data":[]}"#.to_vec() });
        }
        // The same for the scores of NeoDB, and for a code that MangaBaka may not know.
        if key.starts_with("https://neodb.social/api/catalog/search?") && !self.answers.contains_key(&key) {
            return Ok(Reply { status: 200, body: br#"{"data":[]}"#.to_vec() });
        }
        if key.starts_with("https://api.mangabaka.org/v1/source/") && !self.answers.contains_key(&key) {
            return Err(NetError::Status(404));
        }
        // The same for the editions of a book in Portuguese.
        if key.starts_with("https://openlibrary.org/query.json") && !self.answers.contains_key(&key) {
            return Ok(Reply { status: 200, body: b"[]".to_vec() });
        }
        let (status, body) = self.answers.get(&key).unwrap_or_else(|| panic!("no recorded reply for {key}"));
        let body = body.clone().ok_or(NetError::NoAnswer)?;
        match status {
            200..300 => Ok(Reply { status: *status, body }),
            429 => Err(NetError::Busy),
            _ => Err(NetError::Status(*status)),
        }
    }

    /// Entries are (address without key, status, fixture file). `None` means no answer.
    pub fn new(entries: &[(&str, u16, Option<&str>)]) -> Self {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/net");
        let answers = entries
            .iter()
            .map(|(url, status, file)| {
                let body = file.map(|f| std::fs::read(dir.join(f)).unwrap_or_else(|_| panic!("missing fixture {f}")));
                (Self::key(url), (*status, body))
            })
            .collect();
        Recorded { answers, served: HashMap::new(), streamed: Mutex::new(Vec::new()), no_total: Vec::new(), bad_resume: Vec::new() }
    }

    pub fn serving(mut self, url: &str, served: Served) -> Self {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(served.file);
        let mut bytes = std::fs::read(&path).unwrap_or_else(|_| panic!("missing fixture {}", served.file));
        if served.gzip {
            use std::io::Write;
            let mut z = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(&bytes).unwrap();
            bytes = z.finish().unwrap();
        }
        self.served.insert(url.to_string(), (served, bytes));
        self
    }

    /// The file at `url` comes with no size, like a 200 with no Content-Length.
    pub fn without_total(mut self, url: &str) -> Self {
        self.no_total.push(url.to_string());
        self
    }

    /// A resume of the file at `url` gets a 206 that `judge` cannot trust (another start or another validator).
    pub fn resume_unreadable(mut self, url: &str) -> Self {
        self.bad_resume.push(url.to_string());
        self
    }

    /// Address, `from` and tag of every `stream` call, in order.
    pub fn streamed(&self) -> Vec<(String, u64, Option<String>)> {
        self.streamed.lock().unwrap().clone()
    }
}

#[cfg(test)]
impl Fetch for Recorded {
    fn stream(&self, url: &str, hosts: &[&str], from: u64, tag: Option<&str>) -> Result<Opened, NetError> {
        require_public(url)?;
        if !host_allowed(host_of(url), hosts) {
            return Err(NetError::Refused);
        }
        let (served, bytes) = self.served.get(url).unwrap_or_else(|| panic!("nothing served at {}", redact(url)));
        let call = {
            let mut log = self.streamed.lock().unwrap();
            log.push((url.to_string(), from, tag.map(str::to_owned)));
            log.iter().filter(|(u, ..)| u == url).count() - 1
        };
        let resume = from > 0 && served.ranges && tag.is_some() && tag == served.tag;
        if resume && self.bad_resume.iter().any(|u| u == url) {
            return Err(NetError::Unreadable);
        }
        if resume && from >= bytes.len() as u64 {
            return Err(NetError::Status(416));
        }
        let start = if resume { from.min(bytes.len() as u64) } else { 0 } as usize;
        let end = served.cuts.get(call).map_or(bytes.len(), |c| (*c as usize).clamp(start, bytes.len()));
        let part = bytes[start..end].to_vec();
        let body: Box<dyn Read + Send> = if end < bytes.len() && served.cuts.get(call).is_some() {
            Box::new(Broken { data: std::io::Cursor::new(part) })
        } else {
            Box::new(std::io::Cursor::new(part))
        };
        let tag = if served.ranges { served.tag.map(str::to_owned) } else { None };
        Ok(Opened { restart: !resume, tag, total: (!self.no_total.iter().any(|u| u == url)).then_some(bytes.len() as u64), body })
    }

    fn get(&self, url: &str, _headers: &[(&str, &str)]) -> Result<Reply, NetError> {
        require_public(url)?;
        self.answer(redact(url))
    }

    fn post_json(&self, url: &str, _headers: &[(&str, &str)], body: &str) -> Result<Reply, NetError> {
        require_public(url)?;
        self.answer(format!("POST {} {body}", redact(url)))
    }

    fn own(&self, url: &str, _key: &str, post: Option<&str>) -> Result<Reply, NetError> {
        require_own(url)?;
        self.answer(post.map_or_else(|| url.to_owned(), |body| format!("POST {url} {body}")))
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
    fn a_server_of_the_person_may_be_at_home_and_only_there_without_https() {
        for good in ["http://192.168.0.10:13378/api/me", "http://10.0.0.2/", "http://100.100.1.2/", "http://nas/", "http://nas.local/", "http://[fd00::1]:80/", "http://127.0.0.1:1/", "https://books.example.com/api/me"] {
            assert!(require_own(good).is_ok(), "{good}");
        }
        for bad in ["http://books.example.com/", "http://8.8.8.8/", "http://100.200.1.2/", "ftp://nas/", "http://"] {
            assert!(require_own(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_key_of_a_server_goes_to_it_and_nowhere_else() {
        use std::io::Write;
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/me", server.local_addr().unwrap());
        let answers = ["HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}", "HTTP/1.1 302 Found\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"];
        let asked = std::thread::spawn(move || {
            answers.map(|answer| {
                let (mut to, _) = server.accept().unwrap();
                let (mut head, mut some) = (vec![], [0; 1024]);
                while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = to.read(&mut some).unwrap();
                    head.extend(&some[..n]);
                }
                to.write_all(answer.as_bytes()).unwrap();
                String::from_utf8(head).unwrap().to_lowercase()
            })
        });
        let web = Web::new("0", true);
        assert_eq!(web.own(&url, "abc", None).unwrap().body, b"{}");
        assert_eq!(web.own(&url, "abc", None).unwrap_err(), NetError::Status(302));
        assert!(asked.join().unwrap().iter().all(|head| head.starts_with("get /api/me ") && head.contains("authorization: bearer abc")));
        assert_eq!(web.own("https://books.example.com/api/me", "abc", None).unwrap_err(), NetError::NoAnswer, "offline is offline");
    }

    #[test]
    fn this_computer_and_the_network_of_the_house_are_never_asked() {
        for good in ["https://feeds.example.com/a", "https://user@feeds.example.com:8443/a?b=http://localhost"] {
            assert!(require_public(good).is_ok(), "{good}");
        }
        for bad in ["http://feeds.example.com/a", "https://localhost/a", "https://app.localhost", "https://127.0.0.1:8443/a", "https://192.168.0.1", "https://a:b@10.0.0.1/", "https://[::1]/a", "https://nas.local/a", "https://router.lan./", "https://nas/", "https://0x7f.0x1", "https:///a"] {
            assert_eq!(require_public(bad), Err(NetError::Refused), "{bad}");
        }
        let from = "https://feeds.example.com/a/b";
        assert_eq!(moved(from, "/c"), Ok("https://feeds.example.com/c".to_owned()));
        assert_eq!(moved(from, "http://other.example.org/c"), Ok("https://other.example.org/c".to_owned()));
        for bad in ["https://192.168.0.1/reboot", "http://localhost/", "//localhost/a", "file:///c:/a"] {
            assert_eq!(moved(from, bad), Err(NetError::Refused), "{bad}");
        }
    }

    #[test]
    fn a_body_cut_in_the_middle_is_a_site_that_did_not_answer() {
        for cut in [ureq::Error::Io(std::io::ErrorKind::UnexpectedEof.into()), ureq::Error::Timeout(ureq::Timeout::Global)] {
            assert!(broken(cut).passes());
        }
        assert_eq!(broken(ureq::Error::BodyExceedsLimit(1)), NetError::TooBig);
        assert!(!NetError::Unreadable.passes() && !NetError::Status(404).passes() && NetError::Status(503).passes());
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
        for e in [NetError::NoAnswer, NetError::Status(500), NetError::TooBig, NetError::Refused, NetError::Unreadable, NetError::Busy] {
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
    fn post_json_follows_the_same_rules_as_get() {
        let rec = Recorded::new(&[
            ("POST https://api.example.test/search?api_key= {\"q\":\"x\"}", 200, Some("tvmaze-search-example.json")),
            ("POST https://api.example.test/bad {}", 500, Some("tvmaze-search-example.json")),
            ("POST https://api.example.test/off {}", 200, None),
        ]);
        let body = "{\"q\":\"x\"}";
        let reply = rec.post_json("https://api.example.test/search?api_key=SEGREDO", &[("X-Key", "SEGREDO")], body).unwrap();
        assert_eq!(reply.status, 200);
        assert_eq!(rec.post_json("http://api.example.test/search", &[], body).unwrap_err(), NetError::Refused);
        assert_eq!(rec.post_json("https://api.example.test/bad", &[], "{}").unwrap_err(), NetError::Status(500));
        assert_eq!(rec.post_json("https://api.example.test/off", &[], "{}").unwrap_err(), NetError::NoAnswer);
        let unknown = std::panic::catch_unwind(|| {
            let _ = Recorded::new(&[]).post_json("https://api.example.test/x?token=SEGREDO", &[], "{}");
        });
        let msg = *unknown.unwrap_err().downcast::<String>().unwrap();
        assert!(msg.contains("token=") && !msg.contains("SEGREDO"));
    }

    fn answer(status: u16, retry_after: Option<&str>) -> Result<Answer, NetError> {
        Ok(Answer { status, retry_after: retry_after.map(str::to_owned), location: None, body: vec![] })
    }

    #[test]
    fn a_429_waits_and_tries_once_more_then_says_busy() {
        let run = |replies: Vec<Result<Answer, NetError>>| {
            let pauses = Mutex::new(Vec::new());
            let calls = Mutex::new(replies.into_iter());
            let mut n = 0;
            let out = retry_on_429(|| { n += 1; calls.lock().unwrap().next().unwrap() }, &|d| pauses.lock().unwrap().push(d));
            (out, n, pauses.into_inner().unwrap())
        };
        let (out, n, pauses) = run(vec![answer(429, Some("3")), answer(200, None)]);
        assert_eq!((out.unwrap().status, n, pauses), (200, 2, vec![Duration::from_secs(3)]));
        let (out, _, pauses) = run(vec![answer(429, None), answer(200, None)]);
        assert!(out.is_ok());
        assert_eq!(pauses, vec![Duration::from_secs(2)]);
        let (out, n, pauses) = run(vec![answer(429, Some("1")), answer(429, Some("1"))]);
        assert_eq!((out.unwrap_err(), n, pauses.len()), (NetError::Busy, 2, 1));
        // asked to wait longer than 10 s: no waiting, no second call
        let (out, n, pauses) = run(vec![answer(429, Some("60"))]);
        assert_eq!((out.unwrap_err(), n, pauses.len()), (NetError::Busy, 1, 0));
        let (out, n, _) = run(vec![answer(503, None)]);
        assert_eq!((out.unwrap().status, n), (503, 1));
        let (out, n, _) = run(vec![answer(503, Some("900"))]);
        assert_eq!((out.unwrap().status, n), (503, 1));
        let (out, n, _) = run(vec![answer(503, Some("1")), answer(200, None)]);
        assert_eq!((out.unwrap().status, n), (200, 2));
    }

    #[test]
    fn offline_web_answers_no_answer_without_a_call() {
        let web = Web::new("0.0.0", true);
        assert_eq!(web.get("https://api.tvmaze.com/x", &[]).unwrap_err(), NetError::NoAnswer);
        assert_eq!(web.post_json("https://api.tvmaze.com/x", &[], "{}").unwrap_err(), NetError::NoAnswer);
    }

    #[test]
    fn gate_lets_5_image_and_tmdb_calls_a_second() {
        for host in ["api.themoviedb.org", "image.tmdb.org", "static.tvmaze.com", "media.kitsu.app", "cdn.myanimelist.net", "api-cdn.myanimelist.net", "uploads.mangadex.org", "cdn.mangaupdates.com", "covers.openlibrary.org"] {
            let (gate, pauses) = fake_gate();
            for _ in 0..5 {
                gate.wait(host);
            }
            assert!(pauses.lock().unwrap().is_empty(), "{host}");
            gate.wait(host);
            assert_eq!(*pauses.lock().unwrap(), vec![Duration::from_secs(1)], "{host}");
        }
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";

    /// Answers every address with the same bytes.
    struct Same(Vec<u8>);
    impl Fetch for Same {
        fn get(&self, _: &str, headers: &[(&str, &str)]) -> Result<Reply, NetError> {
            assert!(headers.is_empty(), "an image call never sends a header");
            Ok(Reply { status: 200, body: self.0.clone() })
        }
        fn post_json(&self, _: &str, _: &[(&str, &str)], _: &str) -> Result<Reply, NetError> {
            unreachable!()
        }
    }

    #[test]
    fn an_image_from_a_site_the_source_does_not_use_is_refused() {
        let f = Same(PNG.to_vec());
        assert_eq!(fetch_image(&f, "tmdb", "https://image.tmdb.org/t/p/w92/a.png").unwrap(), (PNG.to_vec(), "png"));
        for (source, url) in [
            ("tmdb", "https://static.tvmaze.com/a.png"),
            ("tmdb", "https://image.tmdb.org.evil.test/a.png"),
            ("tmdb", "https://user@evil.test/image.tmdb.org/a.png"),
            ("tmdb", "http://image.tmdb.org/a.png"),
            ("imdb", "https://image.tmdb.org/a.png"),
            ("nope", "https://image.tmdb.org/a.png"),
        ] {
            assert_eq!(fetch_image(&f, source, url).unwrap_err(), NetError::Refused, "{source} {url}");
        }
    }

    #[test]
    fn an_image_that_is_not_png_jpeg_or_webp_is_refused() {
        let url = "https://image.tmdb.org/a";
        for bad in [&b"<html>no</html>"[..], b"GIF89a....", b"RIFF"] {
            assert_eq!(fetch_image(&Same(bad.to_vec()), "tmdb", url).unwrap_err(), NetError::Unreadable);
        }
        assert_eq!(fetch_image(&Same(b"\xFF\xD8\xFF\xE0x".to_vec()), "tmdb", url).unwrap().1, "jpg");
        let mut big = PNG.to_vec();
        big.resize(10 * 1024 * 1024 + 1, 0);
        assert_eq!(fetch_image(&Same(big), "tmdb", url).unwrap_err(), NetError::TooBig);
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

    const ARCHIVE: &[&str] = &[".archive.org", "datasets.imdbws.com"];

    #[test]
    fn hosts_match_exactly_or_by_a_dotted_suffix() {
        assert!(host_allowed("ia800.us.archive.org", &[".archive.org"]));
        assert!(!host_allowed("archive.org", &[".archive.org"]));
        assert!(!host_allowed("evilarchive.org", &[".archive.org"]));
        assert!(host_allowed("Datasets.IMDbWS.com", ARCHIVE));
        assert!(!host_allowed("x.datasets.imdbws.com", &["datasets.imdbws.com"]));
    }

    #[test]
    fn a_redirect_must_stay_https_and_on_an_allowed_host() {
        let from = "https://archive.org/download/x";
        assert_eq!(next_hop(from, "https://ia800.us.archive.org/f", ARCHIVE).unwrap(), "https://ia800.us.archive.org/f");
        for bad in ["http://ia800.us.archive.org/f", "https://evil.test/f", "https://x@evil.test/archive.org", "//evil.test/f", "ftp://archive.org/f", "f", "/\\evil.test"] {
            assert_eq!(next_hop(from, bad, ARCHIVE).unwrap_err(), NetError::Refused, "{bad}");
        }
    }

    #[test]
    fn a_relative_redirect_keeps_the_origin() {
        assert_eq!(next_hop("https://archive.org:8443/a/b?q=1", "/c/d", ARCHIVE), Ok("https://archive.org:8443/c/d".to_string()));
    }

    #[test]
    fn content_range_gives_the_start_and_the_total() {
        assert_eq!(content_range("bytes 100-199/1000"), Some((100, Some(1000))));
        assert_eq!(content_range("bytes 100-199/*"), Some((100, None)));
        assert_eq!(content_range("bytes */1000"), None);
        assert_eq!(content_range("items 1-2/3"), None);
    }

    #[test]
    fn offline_streams_nothing() {
        let web = Web::new("0.0.0", true);
        assert_eq!(web.stream("https://archive.org/x", ARCHIVE, 0, None).err(), Some(NetError::NoAnswer));
    }

    #[test]
    fn a_fetch_that_cannot_stream_refuses() {
        assert_eq!(Same(vec![]).stream("https://archive.org/x", ARCHIVE, 0, None).err(), Some(NetError::Refused));
    }

    #[test]
    fn recorded_serves_a_range_only_with_the_same_tag() {
        const URL: &str = "https://ia800.us.archive.org/file.txt";
        let rec = Recorded::new(&[]).serving(URL, Served { file: "net/stream-example.txt", gzip: false, ranges: true, tag: Some("\"v1\""), cuts: &[10] });
        let read = |o: Opened| {
            let mut out = Vec::new();
            let r = { let mut b = o.body; b.read_to_end(&mut out) };
            (o.restart, o.tag, o.total, out, r.is_err())
        };
        let (restart, tag, total, first, broke) = read(rec.stream(URL, ARCHIVE, 0, None).unwrap());
        assert_eq!((restart, tag.as_deref(), first.len(), broke), (true, Some("\"v1\""), 10, true));
        let (restart, _, _, rest, broke) = read(rec.stream(URL, ARCHIVE, 10, Some("\"v1\"")).unwrap());
        assert_eq!((restart, broke, 10 + rest.len() as u64), (false, false, total.unwrap()));
        let (restart, _, _, whole, _) = read(rec.stream(URL, ARCHIVE, 10, Some("\"v2\"")).unwrap());
        assert_eq!((restart, whole.len() as u64), (true, total.unwrap()));
        assert_eq!(rec.stream(URL, &["other.test"], 0, None).err(), Some(NetError::Refused));
        assert_eq!(rec.streamed()[1], (URL.to_string(), 10, Some("\"v1\"".to_string())));
        let plain = Recorded::new(&[]).serving(URL, Served { file: "net/stream-example.txt", gzip: true, ranges: false, tag: Some("\"v1\""), cuts: &[] });
        let (restart, tag, _, gz, _) = read(plain.stream(URL, ARCHIVE, 5, Some("\"v1\"")).unwrap());
        assert_eq!((restart, tag, &gz[..2]), (true, None, &[0x1f, 0x8b][..]));
    }

    fn lookup<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |n| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string())
    }

    fn open(status: u16, from: u64, tag: Option<&str>, h: &[(&str, &str)]) -> Result<(bool, Option<String>, Option<u64>), NetError> {
        match judge(status, from, tag, &lookup(h))? {
            Verdict::Open { restart, tag, total } => Ok((restart, tag, total)),
            Verdict::Follow(_) => panic!("followed"),
        }
    }

    #[test]
    fn a_range_goes_out_only_with_its_tag() {
        let names = |from, tag| stream_headers(from, tag).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!(names(0, Some("t")), ["Accept-Encoding"]);
        assert_eq!(names(5, None), ["Accept-Encoding"]);
        assert_eq!(names(5, Some("t")), ["Accept-Encoding", "Range", "If-Range"]);
        assert_eq!(stream_headers(5, Some("t"))[1].1, "bytes=5-");
    }

    #[test]
    fn judge_splits_redirects_busy_and_errors() {
        assert!(matches!(judge(302, 0, None, &lookup(&[("location", "/x")])), Ok(Verdict::Follow(l)) if l == "/x"));
        assert_eq!(judge(302, 0, None, &lookup(&[])).err(), Some(NetError::Status(302)));
        assert_eq!(judge(429, 0, None, &lookup(&[])).err(), Some(NetError::Busy));
        assert_eq!(judge(416, 5, Some("t"), &lookup(&[])).err(), Some(NetError::Status(416)));
        assert_eq!(judge(404, 0, None, &lookup(&[])).err(), Some(NetError::Status(404)));
    }

    #[test]
    fn a_200_gets_a_tag_only_when_it_can_be_resumed() {
        let full = [("etag", "\"a\""), ("last-modified", "Mon"), ("accept-ranges", "bytes"), ("content-length", "99")];
        assert_eq!(open(200, 0, None, &full).unwrap(), (true, Some("\"a\"".into()), Some(99)));
        assert_eq!(open(200, 7, Some("x"), &full).unwrap().0, true);
        assert_eq!(open(200, 0, None, &[("last-modified", "Mon"), ("accept-ranges", "Bytes"), ("content-length", "9")]).unwrap().1, Some("Mon".into()));
        assert_eq!(open(200, 0, None, &[("etag", "a"), ("content-length", "99")]).unwrap(), (true, None, Some(99)));
        assert_eq!(open(200, 0, None, &[("etag", "a"), ("accept-ranges", "bytes")]).unwrap(), (true, None, None));
    }

    #[test]
    fn a_206_must_start_where_asked_and_match_the_tag() {
        let r = [("content-range", "bytes 10-19/20"), ("etag", "t")];
        assert_eq!(open(206, 10, Some("t"), &r).unwrap(), (false, Some("t".into()), Some(20)));
        assert_eq!(open(206, 11, Some("t"), &r).err(), Some(NetError::Unreadable));
        assert_eq!(open(206, 10, Some("other"), &r).err(), Some(NetError::Unreadable));
        assert_eq!(open(206, 10, Some("t"), &[("etag", "t")]).err(), Some(NetError::Unreadable));
        // no validator on the 206: the tag sent stays
        assert_eq!(open(206, 10, Some("t"), &[("content-range", "bytes 10-19/*")]).unwrap(), (false, Some("t".into()), None));
    }

    #[test]
    fn recorded_says_416_past_the_end_and_can_hide_the_total() {
        const URL: &str = "https://ia800.us.archive.org/file.txt";
        let served = Served { file: "net/stream-example.txt", gzip: false, ranges: true, tag: Some("t"), cuts: &[] };
        let rec = Recorded::new(&[]).serving(URL, served).without_total(URL);
        assert_eq!(rec.stream(URL, ARCHIVE, 0, None).unwrap().total, None);
        assert_eq!(rec.stream(URL, ARCHIVE, 100000, Some("t")).err(), Some(NetError::Status(416)));
        assert_eq!(rec.stream(URL, ARCHIVE, 100000, Some("u")).unwrap().restart, true);
    }
}
