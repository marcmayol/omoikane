//! Secrets: what must not get into memory (Phase 8.2, item 4). Tokens with a known prefix
//! (GitHub, OpenAI, Anthropic, AWS, Slack, GitLab, Google, Stripe, Hugging Face, DigitalOcean, Supabase,
//! New Relic…), keys with a shape of their own (NuGet, Mailchimp, Dynatrace, Amazon MWS, Braintree), webhooks
//! (Slack, Discord, Teams, Zapier), the signature of an Azure URL, PEM private keys, JWT,
//! the value after a key that names a secret (`aws_secret_access_key = …`, `api_key: …`), URLs with
//! `user:password@`, anything marked `<private>…</private>` (like engram, for those coming from there),
//! passwords typed by hand («password: hunter2», «la contraseña del wifi es Xy7#k2») and long
//! strings that look random, or that the words around them name as a secret. Each finding is replaced by `[redacted:<type>]`.
//!
//! No regular expressions and no model: hand-written shapes, like `candidates`. What matters most is
//! no false positives: a ULID (26 uppercase letters and digits, no lowercase), a git hash (hex, no
//! uppercase), a path, a normal URL, a file name or a camelCase identifier with a digit
//! (`Llama4ForConditionalGeneration`) are not secrets. The «random» string has to be 20 or more long
//! without separators, mix lowercase, uppercase and digits, and switch character class every few
//! characters (an identifier is words: it switches every 4 or more). Calibrated with the 144 real
//! memories and the 1,836 lines of `tests/corpus.txt`: 0 false positives (see `tests/secrets.rs`).
//! The only one the real ones produced, an artifact id in a URL (`claude.ai/artifact/4jDj…`), was
//! removed by the rule that a path segment (what follows `/` or `\`) is a name and not a key.
//!
//! Applied when saving and changing (`memory`), when exporting in sync (`sync`, for what slipped
//! through before 0.19.0) and as a `secret` warning in Review over what is already there.
//! `OMOIKANE_REDACT=0` turns it off, and only that: an agent can't skip it via a parameter. Recall
//! doesn't touch it.

use serde::Serialize;

/// A piece of the text that looks like a secret: what it looks like and where it is (bytes of the original text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// `github-token`, `openai-key`, `anthropic-key`, `aws-key`, `slack-token`, `gitlab-token`,
    /// `google-key`, `stripe-key`, `hf-token`, `digitalocean-token`, `supabase-token`, `age-key`, `newrelic-key`,
    /// `riot-key`, `square-token`, `nuget-key`, `mailchimp-key`, `dynatrace-token`, `amazon-mws-token`,
    /// `braintree-token`, `slack-webhook`, `discord-webhook`, `teams-webhook`, `zapier-webhook`, `url-signature`, `private-key`, `jwt`, `omoikane-sync-code`, `url-credentials`, `private`,
    /// `aws-secret` / `secret` (the value of a key named like a secret: `aws_secret_access_key = …`, `api_key: …`),
    /// `password` (a password typed by hand: «password: hunter2», «la contraseña es Xy7#…») or
    /// `token` (a long string that looks random).
    #[serde(rename = "type")]
    pub kind: &'static str,
    #[serde(rename = "inicio")]
    pub start: usize,
    #[serde(rename = "fin")]
    pub end: usize,
}

/// Turned off only with `OMOIKANE_REDACT=0`.
pub fn enabled() -> bool {
    std::env::var("OMOIKANE_REDACT").ok().is_none_or(|v| v.trim() != "0")
}

/// The text with each finding replaced by `[redacted:<type>]`, and the findings (positions in the
/// original text). Without findings it returns the same text. Running it again changes nothing.
pub fn redact(text: &str) -> (String, Vec<Finding>) {
    replace(text, findings(text))
}

fn replace(text: &str, found: Vec<Finding>) -> (String, Vec<Finding>) {
    if found.is_empty() {
        return (text.to_string(), found);
    }
    let mut s = String::with_capacity(text.len());
    let mut i = 0;
    for h in &found {
        s.push_str(&text[i..h.start]);
        s.push_str("[redacted:");
        s.push_str(h.kind);
        s.push(']');
        i = h.end;
    }
    s.push_str(&text[i..]);
    (s, found)
}

/// What looks like a secret in `text` knowing what comes right before it (`before`, whose own findings don't count).
fn findings_after(before: &str, text: &str) -> Vec<Finding> {
    let n = before.len();
    findings(&format!("{before}{text}")).into_iter().filter(|h| h.end > n).map(|h| finding(h.kind, h.start.max(n) - n, h.end - n)).collect()
}

/// Whether a new title names as a secret something of the content that the one it had didn't.
pub fn title_uncovers(before: &str, after: &str, content: &str) -> bool {
    before != after && content_findings(before, content) != content_findings(after, content)
}

/// The findings in a memory's content, which its title may name («API key de Twilio» and, below, the key).
pub fn content_findings(title: &str, content: &str) -> Vec<Finding> {
    findings_after(&format!("{}\n", title.replace(['\r', '\n'], " ")), content)
}

/// [`redact`] for a memory's content, with its title in view.
pub fn redact_content(title: &str, content: &str) -> (String, Vec<Finding>) {
    replace(content, content_findings(title, content))
}

/// The distinct types of a list of findings, in the order they appear.
pub fn kinds(found: &[Finding]) -> Vec<&'static str> {
    distinct_kinds(&found.iter().map(|h| h.kind).collect::<Vec<_>>())
}

/// The same from the loose types (`Memory::redacted`, one per finding).
pub fn distinct_kinds(ts: &[&'static str]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for t in ts {
        if !v.contains(t) {
            v.push(t);
        }
    }
    v
}

/// «2 (github-token, token)»: for the CLI and the warnings.
pub fn summary(ts: &[&'static str]) -> String {
    format!("{} ({})", ts.len(), distinct_kinds(ts).join(", "))
}

/// What looks like a secret, sorted and without overlaps: the one that starts first wins (so `<private>…`
/// and a PEM block take what they contain), and with the same start, the longest. If another one starts
/// inside and ends later, it goes up to there: no end of a key is left in the clear.
///
/// Also with invisible characters in the middle (`hidden`): the agent gets the text without them, and the key
/// would be whole again. The finding covers them.
pub fn findings(text: &str) -> Vec<Finding> {
    let mut v = Vec::new();
    detect(text, &mut v);
    if let Some((bare, at)) = crate::hidden::bare(text) {
        let mut inside = Vec::new();
        detect(&bare, &mut inside);
        // To the last byte of the last character, not to where the next one starts.
        v.extend(inside.into_iter().filter(|h| h.end > h.start).map(|h| finding(h.kind, at[h.start], at[h.end - 1] + 1)));
    }
    v.sort_by(|a, b| a.start.cmp(&b.start).then(b.end.cmp(&a.end)));
    let mut r: Vec<Finding> = Vec::with_capacity(v.len());
    for h in v {
        match r.last_mut() {
            Some(u) if h.start < u.end => u.end = u.end.max(h.end),
            _ => r.push(h),
        }
    }
    r
}

/// What each detector finds in `text`, overlaps included.
fn detect(text: &str, v: &mut Vec<Finding>) {
    private_tags(text, v);
    pem(text, v);
    jwt(text, v);
    sync_code(text, v);
    url_credentials(text, v);
    webhooks(text, v);
    url_signature(text, v);
    shaped_keys(text, v);
    passwords(text, v);
    words(text, v);
    // After `words`: with the same span, the known prefix (`ghp_…` after `GITHUB_TOKEN=`) gives the kind.
    key_values(text, v);
    named_values(text, v);
}

fn finding(kind: &'static str, start: usize, end: usize) -> Finding {
    Finding { kind, start, end }
}

// --- Detectors -------------------------------------------------------------------------------------
//
// Every position computed falls on an ASCII byte or right after one, so they are character
// boundaries and the `&str` can be sliced at them.

/// `<private>…</private>`, tags included. Without a closing tag it isn't touched: someone may be
/// talking about the tag.
fn private_tags(t: &str, v: &mut Vec<Finding>) {
    const OPEN: &str = "<private>";
    const CLOSE: &str = "</private>";
    let mut i = 0;
    while let Some(k) = t[i..].find(OPEN) {
        let a = i + k;
        let Some(c) = t[a + OPEN.len()..].find(CLOSE) else { break };
        let end = a + OPEN.len() + c + CLOSE.len();
        v.push(finding("private", a, end));
        i = end;
    }
}

/// `-----BEGIN … PRIVATE KEY-----` up to its `-----END … PRIVATE KEY-----` (or the end of the text if
/// there isn't one: half a key is still a key).
fn pem(t: &str, v: &mut Vec<Finding>) {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    let mut i = 0;
    while let Some(k) = t[i..].find(BEGIN) {
        let a = i + k;
        let line_end = t[a..].find('\n').map_or(t.len(), |x| a + x);
        if !t[a..line_end].contains("PRIVATE KEY-----") {
            i = a + BEGIN.len();
            continue;
        }
        let end = match t[line_end..].find(END) {
            Some(e) => {
                let e = line_end + e + END.len();
                t[e..].find("-----").map_or(t.len(), |x| e + x + 5)
            }
            None => t.len(),
        };
        v.push(finding("private-key", a, end));
        i = end;
    }
}

fn is_b64url(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-' || c == b'_'
}

/// How far, from `from`, the run of bytes matching `class` goes.
fn run_end(b: &[u8], from: usize, class: fn(u8) -> bool) -> usize {
    let mut j = from;
    while j < b.len() && class(b[j]) {
        j += 1;
    }
    j
}

/// A JWT: `eyJ…`, dot, `eyJ…`, dot, signature; all three parts 10 or more long. Header and payload are
/// base64url JSON, and JSON starts with `{"`, which encoded is `eyJ`.
fn jwt(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    let mut i = 0;
    while let Some(k) = t[i..].find("eyJ") {
        let a = i + k;
        if a > 0 && is_b64url(b[a - 1]) {
            i = a + 3;
            continue;
        }
        let p1 = run_end(b, a, is_b64url);
        if p1 - a >= 10 && b.get(p1) == Some(&b'.') && t[p1 + 1..].starts_with("eyJ") {
            let p2 = run_end(b, p1 + 1, is_b64url);
            if p2 - (p1 + 1) >= 10 && b.get(p2) == Some(&b'.') {
                let p3 = run_end(b, p2 + 1, is_b64url);
                if p3 - (p2 + 1) >= 10 {
                    v.push(finding("jwt", a, p3));
                    i = p3;
                    continue;
                }
            }
        }
        i = a + 3;
    }
}

/// A code from `omoi sync code` (`omoi1.` and base64url): it carries the key of a memory repository.
/// An agent with no person in front has it in `OMOIKANE_SYNC_CODE` and might want to note it down.
fn sync_code(t: &str, v: &mut Vec<Finding>) {
    const PREFIX: &str = "omoi1.";
    let b = t.as_bytes();
    let mut i = 0;
    while let Some(k) = t[i..].find(PREFIX) {
        let a = i + k;
        let end = run_end(b, a + PREFIX.len(), is_b64url);
        if (a == 0 || !is_b64url(b[a - 1])) && end - (a + PREFIX.len()) >= 40 {
            v.push(finding("omoikane-sync-code", a, end));
            i = end;
        } else {
            i = a + PREFIX.len();
        }
    }
}

/// `scheme://user:password@host`: `user:password` is redacted. User only (`ssh://git@…`) is not
/// a secret, and neither is `host:port` without `@`.
fn url_credentials(t: &str, v: &mut Vec<Finding>) {
    let mut i = 0;
    while let Some(k) = t[i..].find("://") {
        let start = i + k + 3;
        let end = t[start..].find(|c: char| c.is_whitespace() || "/?#\"'<>()[]`,;".contains(c)).map_or(t.len(), |x| start + x);
        let authority = &t[start..end];
        if let Some(at) = authority.rfind('@')
            && let Some((user, password)) = authority[..at].split_once(':')
            && !user.is_empty()
            && !password.is_empty()
        {
            v.push(finding("url-credentials", start, start + at));
        }
        i = end.max(start);
    }
}

/// The webhooks where whoever has the URL writes to the channel or starts the flow: (host, path up to what is
/// secret, kind, how many `/` it has at least, how long it is at least). What comes after is redacted, so it
/// still shows which service it was.
const WEBHOOKS: &[(&str, &str, &str, usize, usize)] = &[
    ("hooks.slack.com", "/services/", "slack-webhook", 2, 20),
    ("discord.com", "/api/webhooks/", "discord-webhook", 1, 40),
    ("discordapp.com", "/api/webhooks/", "discord-webhook", 1, 40),
    ("hooks.zapier.com", "/hooks/catch/", "zapier-webhook", 1, 12),
    ("outlook.office.com", "/webhook/", "teams-webhook", 1, 40),
    ("webhook.office.com", "/webhookb2/", "teams-webhook", 1, 40),
];

/// The position after `prefix`, if `t` has it there in any case.
fn after_prefix(t: &str, at: usize, prefix: &str) -> Option<usize> {
    let end = at + prefix.len();
    t.as_bytes().get(at..end).is_some_and(|p| p.eq_ignore_ascii_case(prefix.as_bytes())).then_some(end)
}

/// Where each `.com` or `.net` of the text ends, to look at the host before it and the path after it
/// without going over the text once per service.
fn host_ends(t: &str) -> impl Iterator<Item = usize> + '_ {
    let b = t.as_bytes();
    (4..=b.len()).filter(move |&e| (b[e - 4..e].eq_ignore_ascii_case(b".com") || b[e - 4..e].eq_ignore_ascii_case(b".net")) && b.get(e).is_none_or(|c| !is_word_byte(*c) && *c != b'.'))
}

/// Whether the host ending at `end` is `host` or a subdomain of it.
fn host_is(t: &str, end: usize, host: &str) -> bool {
    let Some(start) = end.checked_sub(host.len()) else { return false };
    let b = t.as_bytes();
    b[start..end].eq_ignore_ascii_case(host.as_bytes()) && (start == 0 || b[start - 1] == b'.' || !is_word_byte(b[start - 1]))
}

/// Past `:443`, if there is a port.
fn skip_port(b: &[u8], at: usize) -> usize {
    if b.get(at) == Some(&b':') { run_end(b, at + 1, |c| c.is_ascii_digit()) } else { at }
}

fn webhooks(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    for host_end in host_ends(t) {
        let path = skip_port(b, host_end);
        for &(host, base, kind, slashes, min) in WEBHOOKS {
            if !host_is(t, host_end, host) {
                continue;
            }
            // Discord with the version of its API: `/api/v10/webhooks/`.
            let start = after_prefix(t, path, base).or_else(|| {
                let version = after_prefix(t, path, "/api/v").filter(|_| kind == "discord-webhook")?;
                after_prefix(t, run_end(b, version, |c| c.is_ascii_digit()), "/webhooks/")
            });
            let Some(start) = start else { continue };
            let end = run_end(b, start, |c| is_b64url(c) || matches!(c, b'/' | b'@' | b'%'));
            if end - start >= min && b[start..end].iter().filter(|c| **c == b'/').count() >= slashes {
                v.push(finding(kind, start, end));
            }
            break;
        }
    }
}

/// `sig=…` in a URL of Azure (a Teams or Logic Apps flow, a storage SAS): with it, whoever has the URL gets
/// in. Only in those hosts: `sig=` in any other text is something else.
fn url_signature(t: &str, v: &mut Vec<Finding>) {
    const HOSTS: [&str; 3] = ["logic.azure.com", "api.powerplatform.com", "core.windows.net"];
    let b = t.as_bytes();
    // Up to where it was looked at: a text with many hosts and no spaces is gone over once.
    let mut done = 0;
    for host_end in host_ends(t) {
        if host_end < done || !HOSTS.iter().any(|h| host_is(t, host_end, h)) {
            continue;
        }
        let url_end = t[host_end..].find(|c: char| c.is_whitespace() || "\"'<>`".contains(c)).map_or(t.len(), |x| host_end + x);
        done = url_end;
        let mut i = host_end;
        while let Some(k) = t[i..url_end].find("sig=") {
            let start = i + k + 4;
            let end = run_end(b, start, |c| is_b64url(c) || matches!(c, b'%' | b'+' | b'/' | b'=' | b'.' | b'~')).min(url_end);
            i = end;
            // `&sig=`, `?sig=`, and as JSON or HTML write the `&`.
            let before = &t[host_end..start - 4];
            if end - start >= 30 && ["?", "&", "&amp;", "\\u0026"].iter().any(|p| before.ends_with(p)) {
                v.push(finding("url-signature", start, end));
            }
        }
    }
}

/// Whether `b` is this shape: `h` a hexadecimal digit in lowercase, `U` an uppercase letter or a digit, `l` a
/// lowercase letter or a digit; the rest, itself.
fn has_shape(b: &[u8], shape: &[u8]) -> bool {
    b.len() == shape.len()
        && b.iter().zip(shape).all(|(&c, &s)| match s {
            b'h' => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
            b'U' => is_upper_or_digit(c),
            b'l' => is_lower_or_digit(c),
            s => c == s,
        })
}

const UUID: &str = "hhhhhhhh-hhhh-hhhh-hhhh-hhhhhhhhhhhh";

/// The keys with no prefix that is enough by itself, or in several parts: the whole shape has to match, and
/// what comes before and after can't be part of a word.
fn shaped_keys(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    let whole = |start: usize, len: usize, shape: &str| {
        let end = start + len;
        end <= b.len() && has_shape(&b[start..end], shape.as_bytes()) && (start == 0 || !is_word_byte(b[start - 1])) && b.get(end).is_none_or(|c| !is_word_byte(*c))
    };
    let mut i = 0;
    while i < b.len() {
        if !is_word_byte(b[i]) {
            i += 1;
            continue;
        }
        let end = run_end(b, i, is_word_byte);
        let word = &t[i..end];
        let mut found = |kind: &'static str, len: usize| v.push(finding(kind, i, i + len));
        if word.starts_with("oy2") && word.len() == 46 && word.bytes().all(is_lower_or_digit) {
            found("nuget-key", 46);
        } else if word.starts_with("RGAPI-") && word.len() == 42 && has_shape(&word.as_bytes().to_ascii_lowercase()[6..], UUID.as_bytes()) {
            found("riot-key", 42);
        } else if word.len() >= 29 && word.starts_with("sq0") && word.as_bytes()[3..6].iter().all(u8::is_ascii_lowercase) && b[i + 6] == b'-' {
            // `sq0atp-` (access), `sq0csp-` (application) and the others.
            found("square-token", word.len());
        } else if matches!(word.len(), 36 | 37) && has_shape(&b[i..i + 32], &[b'h'; 32]) && word[32..].starts_with("-us") && word[35..].bytes().all(|c| c.is_ascii_digit()) {
            found("mailchimp-key", word.len());
        } else if word == "amzn" && whole(i, 9 + UUID.len(), &format!("amzn.mws.{UUID}")) {
            found("amazon-mws-token", 9 + UUID.len());
        } else if word.len() == 6 && word.starts_with("dt0") && b[i + 3].is_ascii_alphabetic() && word[4..].bytes().all(|c| c.is_ascii_digit()) {
            if whole(i, 96, &format!("{word}.{}.{}", "U".repeat(24), "U".repeat(64))) {
                found("dynatrace-token", 96);
            }
        } else if word == "access_token" {
            for place in ["production", "sandbox"] {
                let shape = format!("access_token${place}${}${}", "l".repeat(16), "h".repeat(32));
                if whole(i, shape.len(), &shape) {
                    found("braintree-token", shape.len());
                }
            }
        }
        i = end;
    }
}

/// Words that name a password, in ASCII lowercase (uppercase `Ñ` isn't lowered by
/// `to_ascii_lowercase`, that's why it is separate), and whether they count in prose («la contraseña es …»).
/// `pass` and `pwd` only with `=` (`pass=…`, `PWD=…`): with `:` or in prose they are something else («Tests pass: 45/45»).
const PASSWORD_NAMES: &[(&str, bool)] = &[
    ("password", true),
    ("passwd", true),
    ("passphrase", true),
    ("contraseña", true),
    ("contraseÑa", true),
    ("contrasena", true),
    ("pass", false),
    ("pwd", false),
];

/// What may go between the word and the verb in prose («la contraseña del wifi es …», «the password
/// for root is …»): only if the first word is one of these, and up to 5 words.
const PASSWORD_LINKS: &[&str] = &["de", "del", "of", "for", "para"];
/// The prose verb: «la contraseña es …», «the password is …».
const PASSWORD_VERBS: &[&str] = &["es", "is", "era", "was"];

/// Letter or digit, counting as a letter any byte of a non-ASCII character («ñ», «é»).
fn is_letter_or_digit(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c >= 0x80
}

/// Passwords typed by hand: a word that names one followed by `:` or `=` (`password: hunter2`,
/// `DB_PASSWORD=Xy7#k2`, `"password": "…"`, `pass=…`) or, in prose, by «es»/«is» («la contraseña es
/// Xy7#k2», «the wifi password is hunter2», «la contraseña del router es …»). Only the value is
/// redacted. To avoid taking normal prose for a password («la contraseña se guarda en el llavero»,
/// «password reset flow», «the password is required») the value has to look like one: see
/// `looks_like_password`.
fn passwords(t: &str, v: &mut Vec<Finding>) {
    let l = t.to_ascii_lowercase(); // the same bytes at the same positions
    let b = l.as_bytes();
    for &(name, in_prose) in PASSWORD_NAMES {
        let mut i = 0;
        while let Some(k) = l[i..].find(name) {
            let a = i + k;
            let mut j = a + name.len();
            i = j;
            // Whole word after it («passwords», «passing», «contraseñas», `password_hash`, `--password-stdin` no).
            // Before it, whole or after `_` (`DB_PASSWORD`); `password` and `passwd` also glued to
            // another word (`PGPASSWORD=`), but then only with `=` or `:`.
            if j < b.len() && (is_letter_or_digit(b[j]) || matches!(b[j], b'_' | b'-')) {
                continue;
            }
            let glued = a > 0 && is_letter_or_digit(b[a - 1]);
            if glued && !matches!(name, "password" | "passwd") {
                continue;
            }
            // `--password` of a command: with `=` or with the value after it (`--password Xy7#k2`); after a
            // single dash it's something else (`no-password`).
            let option = a >= 2 && b[a - 2..a] == *b"--"; // by bytes: what's before may be a multi-byte character (`—password`)
            if a > 0 && b[a - 1] == b'-' && !option {
                continue;
            }
            if option && b.get(j) == Some(&b' ') {
                let start = run_end(b, j, |c| c == b' ');
                if let Some((start, end)) = password_value(t, start)
                    && looks_like_password(&t[start..end], false)
                {
                    v.push(finding("password", start, end));
                    i = end;
                }
                continue;
            }
            // The quote that closes a key (`"password": …`) and spaces.
            if j < b.len() && matches!(b[j], b'"' | b'\'') {
                j += 1;
            }
            while j < b.len() && matches!(b[j], b' ' | b'\t') {
                j += 1;
            }
            let prose = match b.get(j) {
                Some(b':') if !matches!(name, "pass" | "pwd") => {
                    match b.get(j + 1) {
                        Some(b':') => continue, // `Password::new`
                        Some(b'=') => j += 1,   // `:=`
                        _ => {}
                    }
                    j += 1;
                    false
                }
                Some(b'=') => {
                    if b.get(j + 1) == Some(&b'=') || matches!(b[j - 1], b'!' | b'<' | b'>') {
                        continue; // a comparison
                    }
                    if b.get(j + 1) == Some(&b'>') {
                        j += 1; // `"password" => "…"`
                    }
                    j += 1;
                    false
                }
                _ if in_prose && !glued => {
                    let Some(verb_end) = password_verb(&l, j) else { continue };
                    j = verb_end;
                    if b.get(j) == Some(&b':') {
                        j += 1;
                    }
                    true
                }
                _ => continue,
            };
            while j < b.len() && matches!(b[j], b' ' | b'\t') {
                j += 1;
            }
            if let Some((start, end)) = password_value(t, j)
                && looks_like_password(&t[start..end], prose)
            {
                v.push(finding("password", start, end));
                i = end;
            }
        }
    }
}

/// From `j` (after the word and its spaces), where «es»/«is» ends, first skipping a «del wifi» or
/// a «for root» (up to 5 words, the first from `PASSWORD_LINKS`: «de la base de datos»). `l` is lowercase.
fn password_verb(l: &str, mut j: usize) -> Option<usize> {
    let b = l.as_bytes();
    let mut linked = false;
    for _ in 0..=5 {
        let f = run_end(b, j, |c| is_letter_or_digit(c) || c == b'_' || c == b'-');
        let w = &l[j..f];
        if w.is_empty() {
            return None;
        }
        if PASSWORD_VERBS.contains(&w) && b.get(f).is_none_or(|c| matches!(c, b' ' | b'\t' | b':')) {
            return Some(f);
        }
        if !linked && !PASSWORD_LINKS.contains(&w) {
            return None;
        }
        linked = true;
        if b.get(f) != Some(&b' ') {
            return None;
        }
        j = f + 1;
    }
    None
}

/// The value starting at `j`: in quotes (on the same line), or up to the first space and without
/// the sign that ends the sentence («… es hunter2.»).
fn password_value(t: &str, j: usize) -> Option<(usize, usize)> {
    let b = t.as_bytes();
    let c = *b.get(j)?;
    if matches!(c, b'"' | b'\'' | b'`') {
        let end = t[j + 1..].find([c as char, '\n']).map(|x| j + 1 + x)?;
        return (b[end] == c).then_some((j + 1, end));
    }
    if t[j..].starts_with('«') {
        let start = j + '«'.len_utf8();
        let end = t[start..].find(['»', '\n']).map(|x| start + x)?;
        return t[end..].starts_with('»').then_some((start, end));
    }
    let mut end = t[j..].find(char::is_whitespace).map_or(t.len(), |x| j + x);
    // Closing typographic quotes («“password: x1”») and the final punctuation are not part
    // of the value, in any order («“password: x1”.»).
    while let Some(c) = t[j..end].chars().next_back().filter(|c| matches!(c, '»' | '”' | '’' | '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '}' | '"' | '\'')) {
        end -= c.len_utf8();
    }
    (end > j).then_some((j, end))
}

/// Whether what follows «password:» or «la contraseña es» looks like a password, and not a word of the
/// sentence, a blank to fill in or code: 4 to 128 bytes, with some digit or some symbol (a lone word
/// like «required» or «segura» doesn't count; «swordfish» is missed, in exchange for no false
/// positives), and not being `$VAR`, `%VAR%`, `<yours>`, `${{ secrets.X }}`, `****`, a path,
/// `os.environ["X"]`, `getpass()` or `config.db_password`. In prose, also, not ending in a
/// compound word («SHA256-hashed», «bcrypt-based»).
fn looks_like_password(w: &str, prose: bool) -> bool {
    let b = w.as_bytes();
    if b.len() < 4 || b.len() > 128 || w.contains('\n') {
        return false;
    }
    if matches!(b[0], b'$' | b'%' | b'<' | b'{' | b'[' | b'(' | b'*' | b'/' | b'~' | b'.' | b'#' | b'-' | b'\\') || w.starts_with('•') || w.starts_with('…') {
        return false;
    }
    if w.contains("${") || w.contains("{{") || w.contains('(') || w.contains("[\"") || w.contains("['") {
        return false;
    }
    if b.iter().all(|&c| c == b[0]) {
        return false;
    }
    // `config.db_password`, `settings.PASSWORD`: a dotted name, without digits.
    if w.contains('.') && b.iter().all(|&c| c.is_ascii_alphabetic() || c == b'_' || c == b'.') {
        return false;
    }
    let digit = b.iter().any(u8::is_ascii_digit);
    let symbol = b.iter().any(|&c| c.is_ascii_punctuation() && !matches!(c, b'_' | b'-' | b'.' | b'\'' | b'"' | b','));
    if !digit && !symbol {
        return false;
    }
    if prose
        && let Some((_, tail)) = w.rsplit_once('-')
        && tail.len() >= 4
        && tail.bytes().all(|c| c.is_ascii_lowercase())
    {
        return false;
    }
    true
}

fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
}

fn is_alnum_or_underscore(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn is_alnum_or_dash(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'-'
}

fn is_lower_or_digit(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn is_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

fn is_upper_or_digit(c: u8) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// A known prefix at the start of a word: (prefix, type, what may follow it, how much must follow
/// it at least). Real lengths are well above the minimum.
type Prefix = (&'static str, &'static str, fn(u8) -> bool, usize);

const PREFIXES: &[Prefix] = &[
    ("github_pat_", "github-token", is_alnum_or_underscore, 20),
    ("ghp_", "github-token", is_alnum_or_underscore, 20),
    ("gho_", "github-token", is_alnum_or_underscore, 20),
    ("ghu_", "github-token", is_alnum_or_underscore, 20),
    ("ghs_", "github-token", is_alnum_or_underscore, 20),
    ("ghr_", "github-token", is_alnum_or_underscore, 20),
    ("sk-ant-", "anthropic-key", is_b64url, 20),
    ("sk-", "openai-key", is_b64url, 20),
    ("sk_live_", "stripe-key", is_alnum_or_underscore, 20),
    ("sk_test_", "stripe-key", is_alnum_or_underscore, 20),
    ("rk_live_", "stripe-key", is_alnum_or_underscore, 20),
    ("rk_test_", "stripe-key", is_alnum_or_underscore, 20),
    ("xoxa-", "slack-token", is_alnum_or_dash, 10),
    ("xoxb-", "slack-token", is_alnum_or_dash, 10),
    ("xoxp-", "slack-token", is_alnum_or_dash, 10),
    ("xoxs-", "slack-token", is_alnum_or_dash, 10),
    ("xoxr-", "slack-token", is_alnum_or_dash, 10),
    ("glpat-", "gitlab-token", is_b64url, 20),
    ("AIza", "google-key", is_b64url, 30),
    ("dop_v1_", "digitalocean-token", is_hex, 40),
    ("doo_v1_", "digitalocean-token", is_hex, 40),
    ("dor_v1_", "digitalocean-token", is_hex, 40),
    ("sbp_", "supabase-token", is_hex, 40),
    ("AGE-SECRET-KEY-1", "age-key", is_upper_or_digit, 50),
    ("NRAK-", "newrelic-key", is_upper_or_digit, 27),
    ("NRAA-", "newrelic-key", is_hex, 27),
    ("NRRA-", "newrelic-key", is_hex, 42),
    ("NRSP-", "newrelic-key", is_lower_or_digit, 33),
    ("NRII-", "newrelic-key", is_b64url, 32),
    ("NRIQ-", "newrelic-key", is_b64url, 32),
    // Hugging Face: `hf_` and 34 letters (often no digit, so the random rule misses it).
    ("hf_", "hf-token", is_alnum, 30),
];

fn is_alnum(c: u8) -> bool {
    c.is_ascii_alphanumeric()
}

/// Key names whose value is a secret whatever it looks like (lowercase, the whole name or its end after
/// `_`, `-` or `.`): `token`, `GITHUB_TOKEN`, `client_secret`, `aws_secret_access_key`.
const SECRET_KEYS: &[&str] = &["secret", "token", "api_key", "apikey", "api-key", "secret_key", "secret-key", "secret_access_key", "access_token", "auth_token", "private_key"];

/// What a key name says its value is: `password` for the names of [`PASSWORD_NAMES`] (`DB_PASSWORD`,
/// `contraseña`, `pass`), `aws-secret` / `secret` for those of [`SECRET_KEYS`], or nothing.
pub fn key_kind(key: &str) -> Option<&'static str> {
    let k = key.trim().trim_matches(['"', '\'', '`']).to_lowercase();
    let ends_with_name = |name: &str| k == name || k.strip_suffix(name).is_some_and(|before| before.ends_with(['_', '-', '.']));
    if PASSWORD_NAMES.iter().any(|(n, _)| ends_with_name(&n.to_lowercase())) || k.ends_with("password") || k.ends_with("passwd") {
        return Some("password");
    }
    if SECRET_KEYS.iter().any(|n| ends_with_name(n)) {
        return Some(if k.contains("aws") { "aws-secret" } else { "secret" });
    }
    None
}

/// What may be in a key's value: base64 (with `+`, `/` and `=`), base64url, hex, and `.` and `~`.
fn is_key_value_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b'_' | b'-' | b'.' | b'~')
}

/// Whether the value after a secret's name looks like a key and not a word, a number or a
/// placeholder: 16 to 512 bytes, with letters and digits.
fn looks_like_key_value(w: &str) -> bool {
    let b = w.as_bytes();
    (16..=512).contains(&b.len()) && b.iter().any(u8::is_ascii_alphabetic) && b.iter().any(u8::is_ascii_digit) && !b.iter().all(|&c| c == b[0])
}

/// The value of a key named like a secret ([`key_kind`] other than a password, which `passwords` does):
/// `aws_secret_access_key = wJalr…/K7MDENG/bPxR…`, `"api_key": "…"`, `HF_TOKEN: …`. The value is
/// taken whole, `/` and `+` included: inside it, what follows a `/` is not a path segment, and no
/// chunk of it is left in the clear.
fn key_values(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !is_word_byte(b[i]) && b[i] != b'.' {
            i += 1;
            continue;
        }
        let end = run_end(b, i, |c| is_word_byte(c) || c == b'.');
        let name = &t[i..end];
        i = end;
        let Some(kind) = key_kind(name).filter(|k| *k != "password") else { continue };
        let mut j = end;
        if matches!(b.get(j), Some(b'"' | b'\'')) {
            j += 1;
        }
        j = run_end(b, j, |c| c == b' ' || c == b'\t');
        match (b.get(j), b.get(j + 1)) {
            (Some(b':'), Some(b':')) | (Some(b'='), Some(b'=')) => continue,
            (Some(b':'), Some(b'=')) | (Some(b'='), Some(b'>')) => j += 2,
            (Some(b':' | b'='), _) => j += 1,
            _ => continue,
        }
        j = run_end(b, j, |c| c == b' ' || c == b'\t');
        if matches!(b.get(j), Some(b'"' | b'\'' | b'`')) {
            j += 1;
        }
        let mut value_end = run_end(b, j, is_key_value_byte);
        // The full stop of a sentence is not part of the value.
        while value_end > j && b[value_end - 1] == b'.' {
            value_end -= 1;
        }
        if looks_like_key_value(&t[j..value_end]) {
            v.push(finding(kind, j, value_end));
            i = value_end;
        }
    }
}

/// The end of a key, which is what says what it names: read whole, an array of N values under a key of N
/// characters would cost N².
pub fn key_end(key: &str) -> &str {
    &key[char_floor(key, key.len().saturating_sub(BYTES_BACK))..]
}

/// A value stored under a key (`data` of a memory: `{"db": {"password": "…"}}`): redacted like any
/// text and, when the key names a password or a secret ([`key_kind`]), masked whole, since the name
/// that says what it is was in the key and not in the text. A placeholder (`$DB_PASSWORD`, `<yours>`,
/// `****`) or an empty value is left as it is; under `pass` or `pwd` (which are other things too:
/// «tests pass») only a value that looks like a password.
pub fn redact_keyed(key: &str, value: &str) -> (String, Vec<Finding>) {
    let key = key_end(key);
    let (s, found) = redact(value);
    let Some(kind) = key_kind(key) else {
        // `{"cloudflare_key": "…"}`: the word that names it is in the key.
        let before = format!("{key}: ");
        if key.contains('\n') || !named_before(&before, false) {
            return (s, found);
        }
        return replace(value, findings_after(&before, value));
    };
    let w = value.trim();
    let b = w.as_bytes();
    let placeholder = b.is_empty() || matches!(b[0], b'$' | b'%' | b'<' | b'{') || w.starts_with("[redacted:") || b.iter().all(|&c| c == b'*') || w.chars().all(|c| c == '•');
    let short_name = matches!(key.trim().to_lowercase().as_str(), "pass" | "pwd");
    if placeholder || (short_name && !looks_like_password(w, false)) {
        return (s, found);
    }
    (format!("[redacted:{kind}]"), vec![finding(kind, 0, value.len())])
}

/// Word by word (runs of letters, digits, `_` and `-`): known prefixes at the start of the
/// word, AWS keys, and the general rule of the string that looks random.
fn words(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if !is_word_byte(b[i]) {
            i += 1;
            continue;
        }
        let end = run_end(b, i, is_word_byte);
        let word = &t[i..end];
        if let Some((prefix, kind, class, min)) = PREFIXES.iter().find(|(p, ..)| word.starts_with(p)) {
            let rest_end = run_end(b, i + prefix.len(), *class);
            let rest = &t[i + prefix.len()..rest_end];
            // An OpenAI or Google key always has digits; a bare «sk-» before words, no.
            let has_digit = !matches!(*kind, "openai-key" | "google-key") || rest.bytes().any(|c| c.is_ascii_digit());
            if rest.len() >= *min && has_digit {
                v.push(finding(kind, i, rest_end));
                i = end;
                continue;
            }
        }
        // AWS access key: AKIA (or ASIA, temporary) and 16 uppercase letters or digits, exactly 20.
        if (word.starts_with("AKIA") || word.starts_with("ASIA")) && word.len() >= 20 {
            let key_end = run_end(b, i, is_upper_or_digit);
            if key_end - i == 20 && (key_end == end || matches!(b[key_end], b'-' | b'_')) {
                v.push(finding("aws-key", i, key_end));
                i = end;
                continue;
            }
        }
        // A path segment (`claude.ai/artifact/4jDjbrNkj3ra1V9PqHx5eD`, `C:\x\…`) is a name, not
        // a key: artifact, video or gist ids look random and are shown on purpose. What is
        // secret in a path has a known shape (the Slack webhook, separately).
        if i > 0 && matches!(b[i - 1], b'/' | b'\\') {
            i = end;
            continue;
        }
        // LinkedIn member ids (`ACoAA…`, and `ACwAA…` in Sales Navigator) look random but
        // are a profile's public id: they appear in its URLs (`/in/ACoAA…`, `?rcm=ACoAA…`, the parameter
        // LinkedIn uses to mark who a recommendation comes from). Same for the value of any `rcm=`.
        if word.starts_with("ACoAA") || word.starts_with("ACwAA") || t[..i].ends_with("rcm=") {
            i = end;
            continue;
        }
        // General rule, by chunks without `_` or `-` («potion-multilingual-128M-int8» are words).
        let mut chunk_start = i;
        for (k, c) in b[i..end].iter().enumerate() {
            let pos = i + k;
            if *c == b'_' || *c == b'-' {
                if looks_random(&t[chunk_start..pos]) {
                    v.push(finding("token", chunk_start, pos));
                }
                chunk_start = pos + 1;
            }
        }
        if looks_random(&t[chunk_start..end]) {
            v.push(finding("token", chunk_start, end));
        }
        i = end;
    }
}

// --- Keys that only the words around them give away (1.23.1) ----------------------------------------
//
// A Twilio, Datadog, Heroku or Algolia key is lowercase letters and digits: on its own, the same as a hash
// or an id, and those stay. With «token», «clave», `Bearer`… right before it, it is a key.

/// Words that name a secret, in lowercase; also what an identifier ends in (`TWILIO_AUTH`, `authToken`).
const SECRET_WORDS: &[&str] = &[
    "token", "tokens", "key", "keys", "apikey", "apikeys", "secret", "secrets", "bearer", "auth", "authorization", "credential", "credentials", "creds", "password", "passwords", "passwd", "pwd", "passphrase", "pat", "clave",
    "claves", "llave", "llaves", "secreto", "secretos", "secreta", "credencial", "credenciales", "contraseña", "contraseñas", "contrasena",
];
/// Words that say that what follows is something else. The closest one to the value decides.
const OTHER_WORDS: &[&str] = &[
    "commit", "commits", "hash", "hashes", "sha", "sha1", "sha256", "sha384", "sha512", "md5", "blake3", "checksum", "digest", "integrity", "etag", "rev", "revision", "revisión", "blob", "id", "ids", "uuid", "guid", "ulid", "sid", "fingerprint", "huella",
    "public", "pubkey", "pública", "publica", "públicas", "publicas", "primaria", "foránea", "caché", "cache",
];
/// Before the word, they make it something else: «public key», `cache_key`.
const NOT_SECRET_KEYS: &[&str] = &["public", "pub", "primary", "foreign", "cache", "partition", "sort", "idempotency", "hash"];
/// After a word, what it is of: «el hash de la clave», «the id of the API key».
const OF: &[&str] = &["de", "del", "of", "for", "from", "para"];
/// How far back the word may be: a phrase («el token de la cuenta de pruebas de Twilio es …»).
const WORDS_BACK: usize = 10;
const BYTES_BACK: usize = 120;

#[derive(PartialEq)]
enum Names {
    Secret,
    Other,
    Nothing,
}

/// What a word names, whole or by its last part when it is camelCase (`authToken`).
fn names(word: &str) -> Names {
    let lower = word.to_lowercase();
    // Only in ASCII: in lowercase, other letters may take more bytes («İ»).
    let last = word.rfind(|c: char| c.is_ascii_uppercase()).filter(|_| word.is_ascii()).map_or(lower.as_str(), |i| &lower[i..]);
    let is = |l: &[&str]| l.contains(&lower.as_str()) || l.contains(&last);
    if is(OTHER_WORDS) {
        Names::Other
    } else if is(SECRET_WORDS) || ["token", "apikey", "secret"].iter().any(|e| lower.ends_with(e)) {
        Names::Secret
    } else {
        Names::Nothing
    }
}

/// The words of `t` (letters and digits; `_` and `-` separate), with where each one starts and ends.
fn words_of(t: &str) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    let mut start = None;
    for (i, c) in t.char_indices() {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                v.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    v.extend(start.map(|s| (s, t.len())));
    v
}

fn is_uuid(w: &str) -> bool {
    has_shape(w.to_ascii_lowercase().as_bytes(), UUID.as_bytes())
}

/// Whether `w` could be a key made of anything, knowing that something names it: 20 or more with letters and digits
/// that alternate more than in a name. With `-` or `_` inside, only a few of them and the three classes.
/// A ULID (the id of a memory) is not.
fn looks_opaque(w: &str) -> bool {
    let b = w.as_bytes();
    let separators = b.iter().filter(|c| matches!(c, b'-' | b'_')).count();
    if b.len() < 20 || (b.len() == 26 && b[0] <= b'7' && b.iter().all(|c| is_upper_or_digit(*c))) {
        return false;
    }
    let (mut lower, mut upper, mut digits, mut chunks, mut previous) = (false, false, false, 0, 0);
    for &c in b {
        let class = match c {
            b'a'..=b'z' => 1,
            b'A'..=b'Z' => 2,
            b'0'..=b'9' => 3,
            _ => continue,
        };
        lower |= class == 1;
        upper |= class == 2;
        digits |= class == 3;
        if class != previous && !(previous == 2 && class == 1) {
            chunks += 1;
        }
        previous = class;
    }
    if !digits || !(lower || upper) || (separators > 0 && !(lower && upper && b.len() >= 30 && separators * 10 <= b.len())) {
        return false;
    }
    if b.iter().all(u8::is_ascii_hexdigit) {
        return chunks >= 3; // no name is that long with only those letters
    }
    let longest_word = b.split(|c| !c.is_ascii_alphabetic()).map(<[u8]>::len).max().unwrap_or(0);
    chunks * 4 >= b.len() || (chunks * 6 >= b.len() && longest_word <= 8)
}

/// Where the sentence or the line above ends in `t`, if it does: what is before is another matter.
fn last_break(t: &str) -> usize {
    let b = t.as_bytes();
    (0..b.len()).rev().find(|&i| b[i] == b'\n' || (matches!(b[i], b'.' | b'?' | b'!') && b.get(i + 1).is_some_and(u8::is_ascii_whitespace))).map_or(0, |i| i + 1)
}

/// Whether what comes right before a value (`before`) names it as a secret. `strict`, for a UUID, which is nearly
/// always an id: in the same phrase, without a comma or a parenthesis in between.
fn named_before(before: &str, strict: bool) -> bool {
    // `curl -u ACCOUNT:value`.
    if let Some(user) = before.strip_suffix(':') {
        let user = user.trim_end_matches(|c: char| !c.is_whitespace() && c != '=');
        if [" -u ", " --user ", " --user="].iter().any(|o| user.ends_with(o)) {
            return true;
        }
    }
    let ws = words_of(before);
    // A line above, or a sentence, only for what is alone or with one word («Tokens:\n- Twilio: …»).
    let own = last_break(before);
    let from = if ws.iter().filter(|w| w.0 >= own).count() <= 1 { last_break(before[..own].trim_end_matches(|c: char| !c.is_alphanumeric())) } else { own };
    for (n, &(start, end)) in ws.iter().enumerate().rev().take(WORDS_BACK) {
        if start < from {
            return false;
        }
        match names(&before[start..end]) {
            Names::Nothing => {}
            Names::Other => return false,
            Names::Secret => {
                let word = |i: usize| before[ws[i].0..ws[i].1].to_lowercase();
                // «public key», and «el hash de la clave», «the id of the token».
                let kind = n > 0 && NOT_SECRET_KEYS.contains(&word(n - 1).as_str());
                let of = (n.saturating_sub(6)..n.saturating_sub(1)).any(|i| {
                    names(&before[ws[i].0..ws[i].1]) == Names::Other
                        && OF.contains(&word(i + 1).as_str())
                        && before[ws[i].1..start].chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '_'))
                        && !(i + 1..n).any(|j| ["y", "e", "and", "con", "with"].contains(&word(j).as_str()))
                });
                // «API key (producción): …»: what a parenthesis adds doesn't separate them.
                let mut gap = before[end..].to_string();
                while let Some((open, close)) = gap.find('(').and_then(|o| gap[o..].find(')').map(|c| (o, o + c))) {
                    gap.replace_range(open..=close, "");
                }
                return !kind && !of && !(strict && (gap.contains([',', ';', '(', ')']) || (gap.contains('\n') && ws.last().is_some_and(|w| w.0 >= own)) || ws.len() - n > 8));
            }
        }
    }
    false
}

/// Whether what comes right after a value says it is a secret: «… es el token de Twilio», «… (token de Twilio)».
fn named_after(after: &str) -> bool {
    let after = after.trim_start_matches(['"', '\'', '`', '»', '”', ' ']);
    let ws = words_of(&after[..after.find('\n').unwrap_or(after.len())]);
    let word = |n: usize| ws.get(n).map(|&(s, e)| &after[s..e]);
    let (from, to) = if after.starts_with('(') {
        (0, 2)
    } else if word(0).is_some_and(|w| ws[0].0 == 0 && PASSWORD_VERBS.contains(&w.to_lowercase().as_str())) {
        (1, 5)
    } else {
        return false;
    };
    (from..to).filter_map(word).map(names).find(|n| *n != Names::Nothing) == Some(Names::Secret)
}

/// `at`, or the start of the character it falls in.
fn char_floor(t: &str, mut at: usize) -> usize {
    while !t.is_char_boundary(at) {
        at -= 1;
    }
    at
}

/// The values with no shape of their own that the text around them names as a secret. It goes last: what the
/// others found, or what is already redacted, cuts the phrase, and the next value of a list («…, … y …»)
/// is as secret as the one before.
fn named_values(t: &str, v: &mut Vec<Finding>) {
    let b = t.as_bytes();
    let mut all: Vec<(usize, usize)> = v.iter().map(|h| (h.start, h.end)).collect();
    all.extend(t.match_indices("[redacted:").filter_map(|(i, _)| b[i..].iter().take(60).position(|c| *c == b']').map(|e| (i, i + e + 1))));
    all.sort_unstable();
    let mut found: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (s, e) in all {
        match found.last_mut() {
            Some(u) if s < u.1 => u.1 = u.1.max(e),
            _ => found.push((s, e)),
        }
    }
    let mut next = 0;
    let mut cut = 0; // where the last secret before the value ends
    let in_run = |c: u8| is_word_byte(c) || matches!(c, b'+' | b'/');
    let mut i = 0;
    while i < b.len() {
        if !in_run(b[i]) {
            i += 1;
            continue;
        }
        let run = (i, run_end(b, i, in_run));
        i = run.1;
        if run.1 - run.0 < 20 {
            continue;
        }
        // In base64 with its marks (`+`, a final `=`) the `/` are part of it; otherwise they separate a path.
        let padded = run_end(b, run.1, |c| c == b'=');
        let text = &t[run.0..run.1];
        // Without them, a path of names doesn't look like a key, and one of a URL or a file has something else around.
        let slashes = text.matches('/').count();
        let whole = slashes > 0 && slashes * 10 <= text.len() && !text.contains(['-', '_']) && !text.starts_with('/') && !text.ends_with('/')
            && (run.0 == 0 || !matches!(b[run.0 - 1], b'.' | b':' | b'~' | b'\\' | b'@')) && !(b.get(run.1) == Some(&b'.') && b.get(run.1 + 1).is_some_and(|c| is_word_byte(*c)))
            && [u8::is_ascii_lowercase, u8::is_ascii_uppercase, u8::is_ascii_digit].iter().all(|class| text.bytes().any(|c| class(&c)));
        let base64 = whole || text.contains('+') || (padded > run.1 && b.get(padded).is_none_or(|c| !in_run(*c) && *c != b'['));
        let mut parts: Vec<(usize, usize)> = Vec::new();
        if base64 && looks_opaque(&text.replace(['+', '/'], "")) {
            parts.push((run.0, padded));
        } else {
            let mut start = run.0;
            for piece in t[run.0..run.1].split(['/', '+']) {
                let (s, e) = (start, start + piece.len());
                start = e + 1;
                if s > 0 && matches!(b[s - 1], b'/' | b'\\') {
                    continue; // a path segment is a name
                }
                if is_uuid(piece) || looks_opaque(piece) {
                    parts.push((s, e));
                } else {
                    let mut start = s;
                    for w in piece.split(['-', '_']) {
                        if looks_opaque(w) {
                            parts.push((start, start + w.len()));
                        }
                        start += w.len() + 1;
                    }
                }
            }
        }
        for (start, end) in parts {
            while next < found.len() && found[next].1 <= start {
                cut = cut.max(found[next].1);
                next += 1;
            }
            let value = &t[start..end];
            let covered = found.get(next).is_some_and(|f| f.0 <= start && f.1 >= end);
            // Half of it was found by another detector: the rest is of the same key.
            let half = found.get(next).is_some_and(|f| f.0 < end);
            if covered || value.starts_with("ACoAA") || value.starts_with("ACwAA") || t[..start].ends_with("rcm=") {
                continue;
            }
            let before = &t[char_floor(t, start.saturating_sub(BYTES_BACK)).max(cut)..start];
            let uuid = is_uuid(value);
            let of_a_list = cut > 0 && !uuid && before.len() < BYTES_BACK / 2 && {
                let ws = words_of(before);
                ws.len() <= 1 && !before.contains(". ") && before.matches('\n').count() <= 1 && ws.iter().all(|&(s, e)| names(&before[s..e]) != Names::Other)
            };
            let after = found.get(next).map_or(t.len(), |f| f.0.max(end)).min(end + BYTES_BACK);
            if half || of_a_list || named_before(before, uuid) || named_after(&t[end..char_floor(t, after)]) {
                v.push(finding("token", start, end));
                cut = end;
            }
        }
    }
}

/// A string of 20 or more letters and digits without separators that mixes lowercase, uppercase and
/// digits and switches character class every less than 3.5 characters on average. A camelCase
/// identifier (`Llama4ForConditionalGeneration`: Llama·4·For·Conditional·Generation, 6 per chunk)
/// doesn't switch that much; a token (`q7XbP2mZr9KdT4wLs8NcV1hY6fJa3GeU0`, 26 chunks in 33) does. An
/// uppercase letter followed by lowercase counts as a single word. Without lowercase (a ULID) or without uppercase (a hash) it doesn't count.
pub fn looks_random(w: &str) -> bool {
    let b = w.as_bytes();
    if b.len() < 20 || !b.iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    let (mut lower, mut upper, mut digits) = (false, false, false);
    let mut chunks = 0usize;
    let mut previous = 0u8; // 1 lowercase, 2 uppercase, 3 digit
    for &c in b {
        let class = if c.is_ascii_lowercase() {
            lower = true;
            1
        } else if c.is_ascii_uppercase() {
            upper = true;
            2
        } else {
            digits = true;
            3
        };
        if class != previous && !(previous == 2 && class == 1) {
            chunks += 1;
        }
        previous = class;
    }
    lower && upper && digits && chunks * 7 >= b.len() * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_and_positions() {
        let (s, found) = redact("token ghp_abcdefghijklmnopqrstuvwxyz0123456789 y ya");
        assert_eq!(s, "token [redacted:github-token] y ya");
        assert_eq!(found.len(), 1);
        assert_eq!(&"token ghp_abcdefghijklmnopqrstuvwxyz0123456789 y ya"[found[0].start..found[0].end], "ghp_abcdefghijklmnopqrstuvwxyz0123456789");
        assert_eq!(redact(&s).0, s);
    }

    #[test]
    fn sync_code_is_redacted() {
        // A whole `omoi sync code` code: `omoi1.` and the JSON in base64url (starts with `eyJ`).
        let code = "omoi1.eyJ1cmwiOiJnaXRAeDp5L3ouZ2l0Iiwia2V5IjoiMDAxMTIyMzM0NDU1NjY3Nzg4OTlhYWJiY2NkZGVlZmYifQ";
        let (s, found) = redact(&format!("OMOIKANE_SYNC_CODE={code} en la CI"));
        assert_eq!(s, "OMOIKANE_SYNC_CODE=[redacted:omoikane-sync-code] en la CI");
        assert_eq!(kinds(&found), vec!["omoikane-sync-code"]);
        // Talking about the format is not a secret.
        assert!(findings("los códigos empiezan por omoi1. y llevan la clave").is_empty());
    }

    #[test]
    fn the_one_that_starts_first_wins() {
        let (s, found) = redact("<private>clave ghp_abcdefghijklmnopqrstuvwxyz0123456789</private> fin");
        assert_eq!(s, "[redacted:private] fin");
        assert_eq!(kinds(&found), vec!["private"]);
    }

    #[test]
    fn random_versus_identifier() {
        assert!(looks_random("q7XbP2mZr9KdT4wLs8NcV1hY6fJa3GeU0"));
        assert!(!looks_random("Llama4ForConditionalGeneration"));
        assert!(!looks_random("01K8ZQ4V9N3X2M7P6R5T8W1Y0A")); // ULID
        assert!(!looks_random("3f9a1c2b4d5e6f7a8b9c0d1e2f3a4b5c")); // hash
        assert!(!looks_random("corto1A"));
    }

    /// 1.8.6: what comes before «password» may be a multi-byte character; checking whether it is `--`
    /// must not cut it in half.
    #[test]
    fn password_after_multibyte_character() {
        assert!(findings("—password x1").is_empty());
        assert!(findings("x…password: abc").is_empty());
        assert_eq!(redact("“password: x1”").0, "“password: x1”");
        assert_eq!(redact("“password: Xy7#k2”").0, "“password: [redacted:password]”");
        assert_eq!(redact("“password: Xy7#k2”.").0, "“password: [redacted:password]”.");
        assert_eq!(redact("(password: Xy7#k2”),").0, "(password: [redacted:password]”),");
        assert_eq!(redact("—password=Xy7#k2").0, "—password=[redacted:password]");
    }
}
