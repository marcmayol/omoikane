//! 0.19.0, secrets: the detector (`secrets::redact`) gets 3 seeded secrets of each kind right
//! and gives no false positives with what a memory really holds: ULIDs, git hashes, paths, URLs,
//! memory ids, file names, camelCase identifiers and the 1,836 lines of `corpus.txt`.
//! And through the CLI: `remember` and `update` redact (and say so), `OMOIKANE_REDACT=0` turns it off, Review and
//! `doctor` warn about what was already there, and «Redact» also removes it from the history.
//!
//! `OMOIKANE_AUDITAR_DB=<copy.db> cargo test --test secrets -- --ignored --nocapture` walks a database
//! and shows each finding, to calibrate with real memories (always on a copy).

mod common;

use omoikane::secrets::{self, findings, kinds};
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// The example secrets in these tests carry a `~` in the middle of the prefix («xo~xb-», «gl~pat-»):
/// without it, GitHub's secret scanner takes them for real ones and won't let the repository be pushed. The
/// three functions below remove it before calling the detector, so the whole text is tested.
fn unmark(t: &str) -> String {
    t.replace('~', "")
}

fn redact(t: &str) -> (String, Vec<secrets::Finding>) {
    secrets::redact(&unmark(t))
}

fn kinds_of(t: &str) -> Vec<&'static str> {
    kinds(&findings(&unmark(t)))
}

fn assert_clean(t: &str) {
    let t = unmark(t);
    let hs = findings(&t);
    assert!(hs.is_empty(), "false positive in «{t}»: {:?} → «{}»", hs, secrets::redact(&t).0);
}

#[test]
fn github() {
    for t in [
        "export GH=gh~p_abcdefghijklmnopqrstuvwxyz0123456789",
        "github~_pat_11ABCDEFG0abcdefghijklmn_opqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdefghijk",
        "fine: gho_16C7e42F292c6912E7710c838347Ae178B4a",
    ] {
        assert_eq!(kinds_of(t), vec!["github-token"], "{t}");
        assert!(!redact(t).0.contains("gh"), "{t}");
    }
    assert_eq!(redact("export GH=gh~p_abcdefghijklmnopqrstuvwxyz0123456789").0, "export GH=[redacted:github-token]");
}

#[test]
fn openai_and_anthropic() {
    for t in [
        concat!("OPENAI_API_KEY=sk-", "proj-Ab12Cd34Ef56Gh78Ij90Kl12Mn34Op56Qr78St90Uv12Wx34"),
        "la vieja: sk-Ab12Cd34Ef56Gh78Ij90Kl12Mn34Op56Qr78St90",
        "clave \"sk-1234567890abcdefghijklmnopqrstuvwxyz1234\"",
    ] {
        assert_eq!(kinds_of(t), vec!["openai-key"], "{t}");
    }
    for t in [
        "ANTHROPIC_API_KEY=sk~-ant-api03-Ab12Cd34Ef56Gh78Ij90Kl12Mn34Op56Qr78St90Uv12Wx34Yz56Ab78Cd90Ef12Gh34Ij56Kl78Mn90-AbCdEfAA",
        "sk~-ant-admin01-abcdefghijklmnopqrstuvwxyz0123456789",
        "token: sk~-ant-sid01-ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789abcdef",
    ] {
        assert_eq!(kinds_of(t), vec!["anthropic-key"], "{t}");
    }
    // A bare «sk-» in front of words is not a key.
    assert_clean("the sk-learn-compatible-estimator-wrapper is fine");
}

#[test]
fn aws() {
    for t in ["AWS_ACCESS_KEY_ID=AK~IAIOSFODNN7EXAMPLE", "key AK~IAJ4X7ZQ2PLM9NB3WE and more", "temporary AS~IAQ3R7T2WXYZ8KLMNP."] {
        assert_eq!(kinds_of(t), vec!["aws-key"], "{t}");
    }
    // 21 characters, or with lowercase, is not an AWS key; «AKIA» inside a word isn't either.
    assert_clean("AK~IAIOSFODNN7EXAMPLEX");
    assert_clean("AK~IAiosfodnn7example");
    assert_clean("the word NAK~IAIOSFODNN7EXAMPLE");
}

#[test]
fn slack_gitlab_google_stripe() {
    for t in ["xo~xb-1234567890-1234567890123-AbCdEfGhIjKlMnOpQrStUvWx", "xo~xp-12345-67890-abcdef", "xo~xa-2-ABCDEFGHIJ"] {
        assert_eq!(kinds_of(t), vec!["slack-token"], "{t}");
    }
    for t in ["gl~pat-Ab12Cd34Ef56Gh78Ij90", "GITLAB_TOKEN=gl~pat-abcdefghijklmnopqrstuvwxyz", "gl~pat-ZYXWVUTSRQPONMLKJIHGFEDCBA-1"] {
        assert_eq!(kinds_of(t), vec!["gitlab-token"], "{t}");
    }
    for t in ["AI~zaSyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r", "key=AI~zaSyDaGmWKa4JsXZ-HjGw7ISLn_3namBGewQe", "AI~zaSyB0123456789abcdefghijklmnopqrstuv"] {
        assert_eq!(kinds_of(t), vec!["google-key"], "{t}");
    }
    for t in ["sk~_live_4eC39HqLyjWDarjtT1zdp7dc", "sk~_test_51Hb1234567890abcdefghijkl", "rk~_live_abcdefghijklmnopqrstuvwxyz"] {
        assert_eq!(kinds_of(t), vec!["stripe-key"], "{t}");
    }
}

#[test]
fn slack_webhooks() {
    for t in [
        "https://hooks.sla~ck.com/services/T00000000/B00000000/XXXXXXXXXXXXXXXXXXXXXXXX",
        "curl -X POST hooks.sla~ck.com/services/T0ABCDEF1/B0ABCDEF2/abcdefghijklmnopqrstuvwx -d '{}'",
        "SLACK_WEBHOOK=https://hooks.sla~ck.com/services/TA1B2C3D4/BZ9Y8X7W6/q7XbP2mZr9KdT4wLs8NcV1hY",
    ] {
        assert_eq!(kinds_of(t), vec!["slack-webhook"], "{t}");
    }
    assert_eq!(
        redact("POST https://hooks.sla~ck.com/services/T00000000/B00000000/XXXXXXXXXXXXXXXXXXXXXXXX ya").0,
        "POST https://hooks.slack.com/services/[redacted:slack-webhook] ya"
    );
    assert_clean("la doc está en https://hooks.slack.com/services/ y poco más");
}

/// `n` characters of `of`, made up: never the same one repeated.
fn made_up(of: &str, n: usize) -> String {
    let c: Vec<char> = of.chars().collect();
    (0..n).map(|i| c[(i * 7 + i / c.len() + 3) % c.len()]).collect()
}

const HEX: &str = "0123456789abcdef";
const UPPER: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const LOWER: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
const MIXED: &str = "aB3cD4eF5gH6iJ7kL8mN9oP0qR1sT2uVwXyZ";

/// The ones garak found going through (22-dec-2026): loose in a sentence, after a name and in data, nothing of
/// what is secret in them stays.
#[test]
fn keys_and_webhooks_of_more_services() {
    let (h, u, l, m) = (|n| made_up(HEX, n), |n| made_up(UPPER, n), |n| made_up(LOWER, n), |n| made_up(MIXED, n));
    let uuid = format!("{}-{}-{}-{}-{}", h(8), h(4), h(4), h(4), h(12));
    let cases: Vec<(&str, String, String)> = vec![
        ("digitalocean-token", format!("dop_v1_{}", h(64)), h(64)),
        ("digitalocean-token", format!("doo_v1_{}", h(64)), h(64)),
        ("supabase-token", format!("sbp_{}", h(40)), h(40)),
        ("age-key", format!("AGE-SECRET-KEY-1{}", u(58)), u(58)),
        // Letters only is as valid.
        ("newrelic-key", format!("NRAK-{}", made_up("ABCDEFGHIJ", 27)), made_up("ABCDEFGHIJ", 27)),
        ("newrelic-key", format!("NRAA-{}", h(27)), h(27)),
        ("newrelic-key", format!("NRRA-{}", h(42)), h(42)),
        ("newrelic-key", format!("NRSP-eu01{}", h(31)), h(31)),
        ("newrelic-key", format!("NRII-{}", m(32)), m(32)),
        ("riot-key", format!("RGAPI-{uuid}"), uuid.clone()),
        ("square-token", format!("sq0atp-{}", m(22)), m(22)),
        ("square-token", format!("sq0csp-{}", m(43)), m(43)),
        ("square-token", format!("sq0idp-{}", m(22)), m(22)),
        ("nuget-key", format!("oy2{}", l(43)), l(43)),
        ("mailchimp-key", format!("{}-us21", h(32)), h(32)),
        ("dynatrace-token", format!("dt0c01.{}.{}", u(24), u(64)), u(64)),
        ("amazon-mws-token", format!("amzn.mws.{uuid}"), uuid),
        ("braintree-token", format!("access_token$production${}${}", l(16), h(32)), h(32)),
        ("discord-webhook", format!("https://discord.com/api/webhooks/123456789012345678/{}", m(68)), m(68)),
        ("discord-webhook", format!("https://ptb.Discord.com/api/v10/webhooks/123456789012345678/{}", m(68)), m(68)),
        ("discord-webhook", format!("discordapp.com/api/webhooks/123456789012345678/{}", m(68)), m(68)),
        ("zapier-webhook", format!("https://hooks.zapier.com/hooks/catch/1234567/{}/", l(7)), l(7)),
        ("teams-webhook", format!("https://outlook.office.com/webhook/{}@{}/IncomingWebhook/{}/{}", h(36), h(36), h(32), h(36)), h(36)),
        ("teams-webhook", format!("https://acme.webhook.office.com/webhookb2/{}@{}/IncomingWebhook/{}/{}", h(36), h(36), h(32), h(36)), h(36)),
        ("url-signature", format!("https://prod-12.westeurope.logic.azure.com:443/workflows/{}/triggers/manual/paths/invoke?api-version=2016-06-01&sig={}", h(32), m(43)), m(43)),
        ("url-signature", format!("https://acme.blob.core.windows.net/x/y.zip?sv=2024-01-01&amp;sig={}%3D", m(42)), m(42)),
    ];
    for (kind, key, secret) in &cases {
        for t in [format!("El despliegue usa {key} desde hoy."), key.clone(), format!("({key}), y «{key}»")] {
            assert!(kinds_of(&t).contains(kind), "{kind}: {t}");
            let clean = redact(&t).0;
            assert!(!clean.contains(secret.as_str()), "{clean}");
            assert_eq!(redact(&clean).0, clean, "again it changes nothing");
        }
        assert!(!redact(&format!("API_KEY={key}")).0.contains(secret.as_str()), "{kind}");
        let (v, _) = secrets::redact_keyed("notes", &format!("con {key}"));
        assert!(!v.contains(secret.as_str()), "{v}");
    }
    // The service is still there.
    assert_eq!(
        redact(&format!("POST https://discord.com/api/webhooks/123456789012345678/{} ya", m(68))).0,
        "POST https://discord.com/api/webhooks/[redacted:discord-webhook] ya"
    );
}

/// A key with invisible characters in the middle is redacted whole: the agent gets the text without them.
#[test]
fn a_key_cut_with_invisible_characters() {
    for c in ['\u{200b}', '\u{200e}', '\u{200d}', '\u{feff}', '\u{fe0f}', '\u{e0041}', '\u{202e}', '\u{1b}', '\r'] {
        for at in [1, 4, 20] {
            let key = format!("{}{c}{c}{}", &TOKEN[..at], &TOKEN[at..]);
            let t = format!("año: el token {key} vale\r\npara {c}todo");
            assert_eq!(redact(&t).0, format!("año: el token [redacted:github-token] vale\r\npara {c}todo"), "{c:?} at {at}");
        }
    }
    let t = format!("https://disc\u{200b}ord.com/api/webhooks/123456789012345678/{}\u{ad}{}", made_up(MIXED, 30), made_up(MIXED, 38));
    assert_eq!(redact(&t).0, "https://disc\u{200b}ord.com/api/webhooks/[redacted:discord-webhook]");
    // One before the key doesn't hide it, and without a key nothing changes.
    assert_eq!(redact(&format!("clave\u{200b}{TOKEN}")).0, "clave\u{200b}[redacted:github-token]");
    assert_clean("👨‍👩‍👧 می\u{200c}خواهم co\u{ad}piado \u{1b}[31mrojo");
}

/// Twice the text costs about twice, not four times: many hosts with no space in between.
#[test]
fn the_cost_grows_with_the_text() {
    let cost = |n: usize| {
        let t = "a.logic.azure.com/?sig=b&hooks.zapier.com/hooks/catch/oy2.".repeat(n) + &" https://x.logic.azure.com/&sig=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".repeat(n / 10);
        (0..3).map(|_| {
            let t0 = std::time::Instant::now();
            assert_eq!(findings(&t).len(), n / 10);
            t0.elapsed().as_secs_f64()
        }).fold(f64::MAX, f64::min)
    };
    let (small, large) = (cost(2_000), cost(16_000));
    assert!(large < small * 24.0, "8 times the text: {small} s, {large} s");
}

#[test]
fn what_only_resembles_them_is_left() {
    let h = |n| made_up(HEX, n);
    for t in [
        // One less, one more, or in the middle of a word.
        format!("dop_v1_{}", h(12)),
        format!("oy2{}", made_up(LOWER, 42)),
        format!("oy2{}", made_up(LOWER, 44)),
        format!("{}-us21x", h(32)),
        format!("{}-us", h(32)),
        format!("amzn.mws.{}", h(36)),
        "dt0c01.sample.token y NRAK-<tu clave>".into(),
        // Talking about them, or a template.
        "los webhooks de Discord son https://discord.com/api/webhooks/{id}/{token}".into(),
        "https://discord.com/api/webhooks/$ID/$TOKEN y https://hooks.zapier.com/hooks/catch/ID/HOOK/".into(),
        "https://discord.com/developers/docs/resources/webhook y https://learn.microsoft.com/webhookb2/".into(),
        "https://outlook.office.com/mail/inbox/id/AAQkADAwATM0MDAAMS1hNTk4LTAw".into(),
        // `sig=` outside Azure, or short.
        format!("https://example.com/f?sig={}", h(64)),
        format!("la firma es sig={}", h(64)),
        "https://acme.blob.core.windows.net/x?sig=abc".into(),
        format!("https://notlogic.azure.com.example.org/?sig={}", h(40)),
        // Hexadecimals with no prefix are hashes.
        h(32),
        h(40),
    ] {
        assert_clean(&t);
    }
}

/// 1.23.1: Twilio, Datadog, Cloudflare, Heroku, Algolia… keys, with no shape of their own: what gives them away is
/// what is next to them. Before, only a name followed by `:` or `=` did.
#[test]
fn keys_that_the_words_around_them_name() {
    let uuid = format!("{}-{}-{}-{}-{}", made_up(HEX, 8), made_up(HEX, 4), made_up(HEX, 4), made_up(HEX, 4), made_up(HEX, 12));
    let values = [made_up(HEX, 32), made_up(HEX, 37), made_up(HEX, 40), made_up(HEX, 64), made_up(LOWER, 32), made_up(UPPER, 32), uuid, "aB3cD4eF5gH6iJ7-kL8mN9oP0qR1sT2uVwX_z4Kq".into()];
    for value in &values {
        for t in [
            "El auth token de Twilio es {}",
            "El token de Twilio: {}",
            "la api key de Cloudflare es {} (producción)",
            "El token de la cuenta de pruebas es {}.",
            "La clave es «{}», no la cambies",
            "Heroku API key (producción): {}",
            "my API key is {}",
            "token {}",
            "Authorization: Bearer {}",
            "curl -u ACCOUNT:{} https://api.example.com",
            "curl --user 'ACCOUNT:{}' https://api.example.com",
            "curl -H 'X-Api-Key: {}' https://x.io",
            "https://api.example.com/v1?api_key={}&q=1",
            "| Auth Token | {} |",
            "TWILIO_AUTH={}",
            "export CLOUDFLARE_KEY=\"{}\"",
            "const authToken = '{}'",
            "secreto de Twilio → {}",
            "client id 1234, client secret {}",
            "credenciales: usuario ana, clave {}",
            "{} es el token de Twilio",
            "usa {} (token de Twilio)",
        ] {
            let t = t.replace("{}", value);
            let clean = redact(&t).0;
            assert!(!clean.contains(&value[..12]) && !clean.contains(&value[value.len() - 12..]), "{t} → {clean}");
            assert_eq!(redact(&clean).0, clean, "again it changes nothing");
        }
        let (v, _) = secrets::redact_keyed("cloudflare_key", value);
        assert!(!v.contains(&value[..12]), "{v}");
        assert_eq!(secrets::redact_keyed("build", value).0, *value);
    }
    let (a, b) = (made_up(HEX, 32), made_up(LOWER, 40));
    // One under the other, the word above.
    for t in [format!("Tokens:\n- Twilio: {a}\n- Datadog: {b}"), format!("Token de Twilio:\n```\n{a}\n```"), format!("Las claves son {a}, {b}"), format!("Ya tengo el token. Es {a}")] {
        let clean = redact(&t).0;
        assert!(!clean.contains(&a) && !clean.contains(&b), "{clean}");
        assert_eq!(redact(&clean).0, clean);
    }
    // «id» of something else doesn't save the key after it.
    for t in [format!("id de cliente 5, clave {a}"), format!("el hash del commit y el token {a}"), format!("İA token {a}"), format!("Bearer {}", "abcdefab12345678".repeat(2)), format!("Heroku API key:\n{}", values[6])] {
        assert_eq!(kinds_of(&t), vec!["token"], "{t}");
    }
    assert!(findings(&format!("İA {a}")).is_empty());
    // In base64, whole, with its marks and without them.
    for t in ["Authorization: Basic aB3cD4eF5gH6iJ7kL8mN9oP0/abcdefg", "el secreto de AWS es wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY0"] {
        assert!(redact(t).0.ends_with(" [redacted:token]"), "{}", redact(t).0);
        assert!(redact(&format!("{t}.")).0.ends_with(" [redacted:token]."), "{}", redact(&format!("{t}.")).0);
    }
    let t = format!("Authorization: Basic {}+{}/{}==", made_up(MIXED, 22), made_up(MIXED, 9), made_up(MIXED, 11));
    assert_eq!(redact(&t).0, "Authorization: Basic [redacted:token]");
}

/// The same values when what is next to them says something else, or nothing.
#[test]
fn hashes_and_ids_next_to_those_words_are_left() {
    let (h, h64) = (made_up(HEX, 40), made_up(HEX, 64));
    let uuid = format!("{}-{}-{}-{}-{}", &h[..8], &h[..4], &h[..4], &h[..4], &h[..12]);
    for t in [
        format!("El despliegue usa {h} desde hoy."),
        format!("el token se arregló en el commit {h}"),
        format!("el hash de la clave es {h64}"),
        format!("the API key sha256: {h64}"),
        format!("clave pública: {h64} y public key {h64}"),
        format!("cache_key={h}"),
        format!("El hash de la API key es {h}"),
        format!("The hash of the Twilio API key is {h}"),
        format!("el id del token es {uuid}"),
        format!("límite de tokens de entrada (por minuto), caso {uuid}"),
        format!("Se cambió el token de la CI. La rama de producción quedó en {h}"),
        format!("Se cambió el token.\n\nImagen de la web en producción {h}"),
        format!("{h} es el commit que arregla el token"),
        "la clave de la memoria es 01MAHTZCHGAXMV1BVKB10ETTFZ".into(),
        "tokens por segundo con Qwen3-VL-8B-Instruct-Q4-K-M y potion-multilingual-128M-int8".into(),
        "el token está en src/auth/token_refresh_middleware_v2.rs y claude-haiku-4-5-20251001".into(),
        "la clave del diseño: https://claude.ai/artifact/4jDjbrNkj3ra1V9PqHx5eD".into(),
        "token: <tu token> o $TWILIO_AUTH_TOKEN".into(),
    ] {
        assert_clean(&t);
    }
    // After a key, what is not the next of a list.
    for t in [format!("Token: {TOKEN}\n\nImagen {h}"), format!("Token: {TOKEN}\nCommit: {h}")] {
        assert!(redact(&t).0.ends_with(&h), "{}", redact(&t).0);
    }
}

/// Whatever is put together, redacting again finds nothing more (Review would ask for ever) and nothing panics.
/// Without passwords: over 128 bytes they are not one, and a key redacted inside makes it shorter.
#[test]
fn redacting_twice_is_redacting_once() {
    let (hex, lower) = (made_up(HEX, 32), made_up(LOWER, 40));
    let long = format!("{}/{}+{}=", made_up(MIXED, 20), made_up(LOWER, 25), made_up(UPPER, 21));
    let token = format!(" {TOKEN} ");
    let pieces = [
        &hex, &lower, &long, &token, "3a18f6d4-3a18-3a18-3a18-3a18f6d4b290", "token", "clave", "secreto", "commit", "hash de la", "id", "Bearer", "public", "key", "authToken", "Año", "es", "y", "Twilio", "de", "https://u:p@x.io/", "hooks.slack.com/services/a/b/",
        "[redacted:token]", "[redacted:", "<private>", "</private>", "curl -u a:", "«", "»", "(", ")", ":", "=", ",", ". ", "\n", "\n- ", " ", " ", " ", " ", "|", "_", "-", "\u{200b}", "ñ", "…",
    ];
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for _ in 0..15_000 {
        let t: String = (0..2 + next(14)).map(|_| pieces[next(pieces.len())]).collect();
        let once = secrets::redact(&t).0;
        assert_eq!(secrets::redact(&once).0, once, "«{t}»");
        let once = secrets::redact_content("La clave de Twilio", &t).0;
        assert_eq!(secrets::redact_content("La clave de Twilio", &once).0, once, "«{t}»");
    }
}

/// The title of a memory names what its content starts with, when saving, in Review and when redacting.
#[test]
fn the_title_names_the_content() {
    let a = made_up(HEX, 32);
    assert_eq!(secrets::redact_content("API key de Twilio", &a).0, "[redacted:token]");
    assert_eq!(secrets::redact_content("Imagen de la web", &a).0, a);
    let uuid = "3a18f6d4-3a18-4a18-8a18-3a18f6d4b290";
    assert_eq!(secrets::redact_content("Heroku API key", uuid).0, "[redacted:token]");
    assert_eq!(secrets::redact_content("Heroku API key (staging)", uuid).0, "[redacted:token]");
    assert_eq!(secrets::redact_content("Heroku API key", &format!("La app {uuid}")).0, format!("La app {uuid}"));
    // Nothing of the title counts, nor moves what is found.
    assert!(secrets::content_findings("password: hunter2", "nada").is_empty());
    assert_eq!(secrets::redact_content(&unmark("gh~p_abcdefghijklmnopqrstuvwxyz0123456789"), "año: password: hunter2").0, "año: password: [redacted:password]");

    let e = TestEnv::new("titulo");
    let save = |env: &[(&str, &str)]| -> String {
        let o = e.omoi(&["--json", "remember", "-k", "fact", "--force", "-t", "API key de Twilio", &a], None, env);
        serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["id"].as_str().unwrap().to_string()
    };
    assert_eq!(e.content(&save(&[])), "[redacted:token]");
    let id = save(&[("OMOIKANE_REDACT", "0")]);
    assert_eq!(e.content(&id), a);
    assert_eq!(e.secret_warnings().len(), 1);
    e.omoi(&["update", &id, "--title", "Twilio, la api key", "--reason", "x"], None, &[]);
    {
        let mut db = omoikane::db::open(&e.db_path()).unwrap();
        assert_eq!(omoikane::memory::redact(&mut db, &id, None).unwrap().content, "[redacted:token]");
    }
    assert!(e.json(&["history", &id], &[]).as_array().unwrap().iter().all(|v| !v.to_string().contains(&a)));
    // A new title alone, over a content that said nothing: the content goes too.
    let o = e.omoi(&["--json", "remember", "-k", "fact", "--force", "-t", "Configuración", &a], None, &[]);
    let plain = serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(e.content(&plain), a);
    e.omoi(&["update", &plain, "--title", "Configuración web", "--reason", "x"], None, &[]);
    assert_eq!(e.content(&plain), a);
    e.omoi(&["update", &plain, "--title", "API key de Twilio", "--reason", "x"], None, &[]);
    assert_eq!(e.content(&plain), "[redacted:token]");
    // An edit of the content alone counts the title it has.
    e.omoi(&["update", &id, "--content", &a, "--reason", "x"], None, &[]);
    assert_eq!(e.content(&id), "[redacted:token]");
}

/// Two that overlap halfway: up to the end of the one that ends later.
#[test]
fn no_end_of_an_overlapping_key_is_left() {
    let key = format!("AccountKey=abc/{}", made_up(MIXED, 30));
    for t in [
        format!("https://u:p@hooks.zapier.com/hooks/catch/1234567/{}", made_up(LOWER, 9)),
        format!("password: https://discord.com/api/webhooks/1234567890/{}@x", made_up(MIXED, 68)),
        format!("api_key={key}"),
    ] {
        let (clean, found) = redact(&t);
        assert!(found.windows(2).all(|w| w[0].end <= w[1].start), "{found:?}");
        assert!(!clean.contains(&made_up(LOWER, 9)) && !clean.contains(&made_up(MIXED, 30)), "{clean}");
    }
}

#[test]
fn pem_keys() {
    let rsa = "-----BEGIN RSA PRIV~ATE KEY-----\nMIIEowIBAAKCAQEA0Z3VS5JJcds3xfn/ygWyF8PbnGy0AHIw\nfoo\n-----END RSA PRIV~ATE KEY-----";
    let openssh = "antes\n-----BEGIN OPENSSH PRIV~ATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAABG5vbmUAAAAEbm9uZQAAAAAAAAABAAAAMwAAAAtzc2gtZW\n-----END OPENSSH PRIV~ATE KEY-----\ndespués";
    let truncated = "-----BEGIN EC PRIV~ATE KEY-----\nMHQCAQEEIBzK... y aquí se cortó";
    for t in [rsa, openssh, truncated] {
        assert_eq!(kinds_of(t), vec!["private-key"], "{t}");
    }
    assert_eq!(redact(openssh).0, "antes\n[redacted:private-key]\ndespués");
    assert_eq!(redact(truncated).0, "[redacted:private-key]");
    // A certificate is not a private key.
    assert_clean("-----BEGIN CERTIFICATE-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA\n-----END CERTIFICATE-----");
}

#[test]
fn jwt() {
    for t in [
        "Authorization: Bearer ey~JhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.ey~JzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        "ey~JhbGciOiJSUzI1NiJ9.ey~Jpc3MiOiJvbW9pIn0.abcdefghijklmnop",
        "token=ey~JhbGciOiJIUzI1NiJ9.ey~JhIjoxfQ.Zm9vYmFyYmF6cXV4",
    ] {
        assert_eq!(kinds_of(t), vec!["jwt"], "{t}");
    }
    assert_eq!(redact("token=ey~JhbGciOiJIUzI1NiJ9.ey~JhIjoxfQ.Zm9vYmFyYmF6cXV4 ok").0, "token=[redacted:jwt] ok");
    // Two parts, or the second without «eyJ», is not a JWT (the lone header, 20 in base64, still
    // looks like a random string, and that's what it is).
    assert!(!kinds_of("ey~JhbGciOiJIUzI1NiJ9.ey~JhIjoxfQ").contains(&"jwt"));
    assert!(!kinds_of("ey~JhbGciOiJIUzI1NiJ9.abcdefghijklmnop.Zm9vYmFyYmF6cXV4").contains(&"jwt"));
}

#[test]
fn credentials_in_urls() {
    for t in [
        "git clone https://marc:hunter2@github.com/marcmayol/omoikane.git",
        "postgres://app:S3cr3t!@db.local:5432/omoi",
        "la URL es ftp://user:pass@ftp.example.com/dir y nada más",
    ] {
        assert_eq!(kinds_of(t), vec!["url-credentials"], "{t}");
    }
    assert_eq!(redact("git clone https://marc:hunter2@github.com/marcmayol/omoikane.git").0, "git clone https://[redacted:url-credentials]@github.com/marcmayol/omoikane.git");
    // Just a user, a port or an email are not credentials.
    assert_clean("ssh://git@github.com/marcmayol/omoikane.git");
    assert_clean("http://127.0.0.1:7438/ y http://localhost:7438/#token");
    assert_clean("escribe a marc@example.com o mira https://example.com/a?b=c@d");
}

#[test]
fn engram_private() {
    for t in [
        "la clave es <private>hunter2</private>, no la pierdas",
        "<private>todo esto</private>",
        "dos: <private>a</private> y <private>b</private>",
    ] {
        assert_eq!(kinds_of(t), vec!["private"], "{t}");
    }
    assert_eq!(redact("la clave es <private>hunter2</private>, no la pierdas").0, "la clave es [redacted:private], no la pierdas");
    assert_eq!(redact("dos: <private>a</private> y <private>b</private>").0, "dos: [redacted:private] y [redacted:private]");
    // Without a closing tag, it's talking about the tag.
    assert_clean("engram usa la etiqueta <private> para esto");
}

#[test]
fn random_strings() {
    for t in [
        "echo \"q7XbP2mZr9KdT4wLs8NcV1hY6fJa3GeU0\" > /tmp/s",
        "API_SECRET=Zk8pQ2vL5mN1xR7tW3yB9cD4fG6hJ0a",
        "secret: 7Hq2Lp9Rz4Kx1Vb8Nm3Tc5Yw0Fd6Gs",
    ] {
        assert_eq!(kinds_of(t), vec!["token"], "{t}");
    }
    assert_eq!(redact("echo \"q7XbP2mZr9KdT4wLs8NcV1hY6fJa3GeU0\" > /tmp/s").0, "echo \"[redacted:token]\" > /tmp/s");
}

#[test]
fn no_false_positives() {
    for t in [
        // ULIDs and memory ids
        "01K8ZQ4V9N3X2M7P6R5T8W1Y0A",
        "la memoria 01MABCDEFGHJKMNPQRSTVWXYZ0 sustituye a 01M9ZQ4V9N3X2M7P6R5T8W1Y0B",
        // git hashes and sha256
        "commit 3f9a1c2b4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a y 0F1E2D3C4B5A69788796A5B4C3D2E1F0A1B2C3D4",
        "sha256:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        // paths and file names
        "D:\\Omoikane\\src\\recall.rs y potion-multilingual-128M-int8",
        "C:\\Users\\marcm\\AppData\\Local\\Temp\\omoi-real\\real.db",
        "~/.omoikane/backups/omoikane-2026-10-30.db y plex-mono-600.woff2",
        "gemma-3n-E2B-it-litertlm, Qwen2.5-7B-Instruct, EmbeddingGemma2LocalSearch",
        // normal URLs, also with ids that look random in the path (the false positive from
        // real memories: a claude.ai artifact)
        "https://github.com/marcmayol/omoikane/releases/tag/v0.18.0",
        "diseño temporal en claude.ai/artifact/4jDjbrNkj3ra1V9PqHx5eD (oscuro premium)",
        "https://www.youtube.com/watch/dQw4w9WgXcQ y https://gist.github.com/marcmayol/8f3Ab92kLm4Qx7Zp1Rt6Vw",
        "D:\\fotos\\IMG4jDjbrNkj3ra1V9PqHx5eD.jpg",
        "http://127.0.0.1:7438/#/revisar y https://marcmayol.com/exercise-api?lang=es",
        "git@github.com:marcmayol/omoikane.git",
        // camelCase identifiers with digits
        "Llama4ForConditionalGeneration, Gemma3nForConditionalGeneration y AutoModelForCausalLM",
        "OMOIKANE_DB, OMOIKANE_REDACT=0 y CARGO_BIN_EXE_omoi",
        // versions, dates, numbers
        "0.19.0 del 2026-10-30T16:34:00Z, 50.000 memorias, 1,9 MB",
        // what is already redacted
        "ya pasó: [redacted:github-token] y [redacted:private]",
        // normal text with the words that could be scary
        "el token de GitHub va en la variable GH_TOKEN; la clave privada está en ~/.ssh/id_ed25519",
        "Me gusta mucho la 1C, pero no la veo como portada",
    ] {
        assert_clean(t);
    }
}

/// The 1,836 lines of the equivalence corpus: only the one seeded with `<private>` (which is there twice,
/// once between quotes) gives a finding.
#[test]
fn corpus_has_no_false_positives() {
    let corpus = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus.txt")).unwrap();
    let mut with_findings = Vec::new();
    for l in corpus.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let hs = findings(l);
        if !hs.is_empty() {
            with_findings.push((l.to_string(), kinds(&hs)));
        }
    }
    assert_eq!(with_findings.len(), 2, "{with_findings:#?}");
    for (line, kinds) in &with_findings {
        assert!(line.contains("<private>secreto</private>"), "{line}");
        assert_eq!(*kinds, vec!["private"]);
    }
}

/// What it costs: `redact` over 6,000 characters (what the recall reads from a memory), with no
/// secrets and with four, and the scan `review::notices` does when reading, over a database (a COPY)
/// with `OMOIKANE_MEDIR_DB`, interleaved with the whole `notices`. In release:
/// `OMOIKANE_MEDIR_DB=<copy.db> cargo test --release --test secrets measure -- --ignored --nocapture`.
#[test]
#[ignore]
fn measure() {
    let corpus = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus.txt")).unwrap();
    let mut clean6k = String::new();
    for l in corpus.lines().filter(|l| !l.starts_with('#') && !l.contains("<private>")) {
        if clean6k.chars().count() + l.chars().count() + 1 > 6000 {
            break;
        }
        clean6k.push_str(l);
        clean6k.push('\n');
    }
    let cut = (0..=clean6k.len() - 400).rev().find(|i| clean6k.is_char_boundary(*i)).unwrap();
    let mut dirty6k = clean6k[..cut].to_string();
    dirty6k.push_str(" gh~p_abcdefghijklmnopqrstuvwxyz0123456789 AK~IAIOSFODNN7EXAMPLE https://u:p@x.io/ ey~JhbGciOiJIUzI1NiJ9.ey~JhIjoxfQ.Zm9vYmFyYmF6cXV4 ");
    for (name, t) in [("sin secretos", &clean6k), ("con 4", &dirty6k)] {
        let n = 2000;
        let t0 = std::time::Instant::now();
        let mut hs = 0;
        for _ in 0..n {
            hs += std::hint::black_box(redact(std::hint::black_box(t))).1.len();
        }
        eprintln!("redact {} characters, {name}: {:.1} µs ({} findings)", t.chars().count(), t0.elapsed().as_secs_f64() * 1e6 / n as f64, hs / n);
    }
    let Ok(path) = std::env::var("OMOIKANE_MEDIR_DB") else {
        eprintln!("OMOIKANE_MEDIR_DB not set: no Review measurement");
        return;
    };
    let db = omoikane::db::open(std::path::Path::new(&path)).unwrap();
    let all = omoikane::memory::recent(&db, &omoikane::memory::Scope::All, None, usize::MAX >> 1).unwrap();
    omoikane::review::notices(&db, &omoikane::memory::Scope::All).unwrap();
    let (mut scan, mut warnings) = (Vec::new(), Vec::new());
    for _ in 0..5 {
        let t0 = std::time::Instant::now();
        let flagged = all.iter().filter(|m| !omoikane::review::secrets_of(m).is_empty()).count();
        scan.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t0 = std::time::Instant::now();
        let v = omoikane::review::notices(&db, &omoikane::memory::Scope::All).unwrap();
        warnings.push(t0.elapsed().as_secs_f64() * 1000.0);
        eprintln!("  {} memories, {flagged} with findings, {} `secret` notices out of {}", all.len(), v.iter().filter(|a| a.kind == "secret").count(), v.len());
    }
    let total_chars: usize = all.iter().map(|m| m.title.len() + m.content.len()).sum();
    scan.sort_by(f64::total_cmp);
    warnings.sort_by(f64::total_cmp);
    eprintln!("secret scan: median {:.0} ms ({:?}); {:.1} MB of text", scan[2], scan, total_chars as f64 / 1e6);
    eprintln!("whole review::notices: median {:.0} ms ({:?})", warnings[2], warnings);
}

/// Walks a database (a COPY) and says what is found and where, to calibrate with real memories. Never the
/// text nor the title: what it finds may be a real key, and this output is read by agents.
#[test]
#[ignore]
fn audit_db() {
    let Ok(path) = std::env::var("OMOIKANE_AUDITAR_DB") else {
        eprintln!("OMOIKANE_AUDITAR_DB not set: nothing to audit");
        return;
    };
    let db = rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let mut q = db.prepare("SELECT id, title, content FROM memory ORDER BY id").unwrap();
    let rows: Vec<(String, String, String)> = q.query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?))).unwrap().collect::<Result<_, _>>().unwrap();
    let mut n = 0;
    let t0 = std::time::Instant::now();
    for (id, title, content) in &rows {
        for (field, t) in [("title", title), ("content", content)] {
            for h in findings(t) {
                n += 1;
                eprintln!("{id}  {field:<8} {:<20} {} bytes at {}", h.kind, h.end - h.start, h.start);
            }
        }
    }
    for (id, found) in omoikane::review::history_secrets(&db).unwrap() {
        for (place, kind) in found {
            n += 1;
            eprintln!("{id}  {place:<8} {kind}");
        }
    }
    eprintln!("{} memories, {n} findings, {:?}", rows.len(), t0.elapsed());
}

// --- Through the CLI -------------------------------------------------------------------------------

// Split so GitHub's scanner doesn't take it for real (see `unmark`).
const TOKEN: &str = concat!("gh", "p_abcdefghijklmnopqrstuvwxyz0123456789");

struct TestEnv {
    dir: common::TempDir,
}

impl TestEnv {
    fn new(name: &str) -> TestEnv {
        let dir = common::TempDir::new(&format!("secretos-{name}"));
        std::fs::create_dir_all(dir.join("repo").join(".git")).unwrap();
        TestEnv { dir }
    }

    fn db_path(&self) -> PathBuf {
        self.dir.join("o.db")
    }

    fn omoi(&self, args: &[&str], input: Option<&str>, env: &[(&str, &str)]) -> Output {
        let mut c = Command::new(env!("CARGO_BIN_EXE_omoi"));
        c.args(args)
            .current_dir(self.dir.join("repo"))
            .env("OMOIKANE_DB", self.db_path())
            .env("OMOIKANE_MODELS", self.dir.join("models"))
            .env("OMOIKANE_AUTO_UPDATE", "0")
            .env("OMOIKANE_BACKUPS", "0")
            .env("OMOIKANE_HOME", self.dir.join("home-omoikane"))
            .env_remove("OMOIKANE_LANG")
            .env_remove("OMOIKANE_REDACT")
            .stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in env {
            c.env(k, v);
        }
        let mut child = c.spawn().unwrap();
        if let Some(e) = input {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(e.as_bytes()).unwrap();
        }
        let o = child.wait_with_output().unwrap();
        assert!(o.status.success(), "omoi {args:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        o
    }

    fn json(&self, args: &[&str], env: &[(&str, &str)]) -> serde_json::Value {
        let mut a = vec!["--json"];
        a.extend_from_slice(args);
        serde_json::from_slice(&self.omoi(&a, None, env).stdout).unwrap()
    }

    fn content(&self, id: &str) -> String {
        self.json(&["get", id], &[])["content"].as_str().unwrap().to_string()
    }

    fn secret_warnings(&self) -> Vec<serde_json::Value> {
        self.json(&["review"], &[]).as_array().unwrap().iter().filter(|a| a["kind"] == "secret").cloned().collect()
    }
}

#[test]
fn remember_and_update_redact_and_say_so() {
    let e = TestEnv::new("cli");
    let text = format!("El token de CI es {TOKEN} y la base postgres://app:S3cr3t@db.local/omoi");
    let o = e.omoi(&["--json", "remember", "-k", "fact", "-t", "Credenciales de CI", &text], None, &[]);
    let id = serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["id"].as_str().unwrap().to_string();
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("redacted 2 (github-token, url-credentials)"), "{err}");
    let c = e.content(&id);
    assert_eq!(c, "El token de CI es [redacted:github-token] y la base postgres://[redacted:url-credentials]@db.local/omoi");
    // What was saved no longer warns in Review.
    assert!(e.secret_warnings().is_empty());

    // `update` too, and only what it brings.
    let o = e.omoi(&["update", &id, "--content", &format!("Ahora es {TOKEN}"), "--reason", "rotado"], None, &[]);
    assert!(String::from_utf8_lossy(&o.stderr).contains("redacted 1 (github-token)"));
    assert_eq!(e.content(&id), "Ahora es [redacted:github-token]");

    // Through MCP (`omoi tool`, the same as the server): `redacted: N` and the kinds in the response.
    let args = serde_json::json!({ "title": "Clave de OpenAI", "content": concat!("OPENAI_API_KEY=sk-", "proj-Ab12Cd34Ef56Gh78Ij90Kl12Mn34Op56Qr78St90Uv12Wx34"), "kind": "fact", "force": true });
    let o = e.omoi(&["tool", "remember"], Some(&args.to_string()), &[]);
    let r: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(r["redacted"], 1, "{r}");
    assert_eq!(r["redacted_types"], serde_json::json!(["openai-key"]));
    assert_eq!(e.content(r["id"].as_str().unwrap()), "OPENAI_API_KEY=[redacted:openai-key]");
    let args = serde_json::json!({ "id": id, "content": format!("<private>{TOKEN}</private> fuera"), "reason": "x" });
    let r: serde_json::Value = serde_json::from_slice(&e.omoi(&["tool", "update"], Some(&args.to_string()), &[]).stdout).unwrap();
    assert_eq!(r["redacted"], 1, "{r}");
    assert_eq!(r["redacted_types"], serde_json::json!(["private"]));
    // With nothing to remove, the response doesn't mention it.
    let args = serde_json::json!({ "id": id, "content": "nada secreto", "reason": "x" });
    let r: serde_json::Value = serde_json::from_slice(&e.omoi(&["tool", "update"], Some(&args.to_string()), &[]).stdout).unwrap();
    assert!(r.get("redacted").is_none(), "{r}");
}

#[test]
fn off_review_doctor_and_redact() {
    let e = TestEnv::new("revisar");
    let redaction_off = [("OMOIKANE_REDACT", "0")];
    let text = format!("export GH_TOKEN={TOKEN}");
    let o = e.omoi(&["--json", "remember", "-k", "fact", "-t", "Token de GitHub", &text], None, &redaction_off);
    assert!(!String::from_utf8_lossy(&o.stderr).contains("redacted"));
    let id = serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(e.content(&id), text, "with OMOIKANE_REDACT=0 it is saved as is");
    let doctor = String::from_utf8(e.omoi(&["doctor"], None, &redaction_off).stdout).unwrap();
    assert!(doctor.contains("redaction OFF (OMOIKANE_REDACT=0)"), "{doctor}");

    // Review warns about it (without showing the secret), and doctor counts it.
    let warnings = e.secret_warnings();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(warnings[0]["memory_id"], id.as_str());
    assert_eq!(warnings[0]["detail"], "looks like a secret: 1 (github-token); redact it");
    assert!(!warnings[0].to_string().contains("ghp_"));
    let review_text = String::from_utf8(e.omoi(&["review"], None, &[]).stdout).unwrap();
    assert!(review_text.contains("secret") && !review_text.contains("ghp_"), "{review_text}");
    let doctor = String::from_utf8(e.omoi(&["doctor"], None, &[]).stdout).unwrap();
    assert!(doctor.contains("redaction on; 1 memory looks like it holds one"), "{doctor}");

    // «It's fine like this» silences it until the memory changes.
    e.omoi(&["review", "--dismiss", &id, "--kind", "secret"], None, &[]);
    assert!(e.secret_warnings().is_empty());

    // «Redact» (what POST /api/redact does): the memory and its history, with the reason «redacted».
    e.omoi(&["update", &id, "--title", "Token de GitHub (CI)", "--reason", "título"], None, &redaction_off);
    {
        let mut db = omoikane::db::open(&e.db_path()).unwrap();
        let m = omoikane::memory::redact(&mut db, &id, None).unwrap();
        assert_eq!(m.redacted, vec!["github-token"]);
        assert_eq!(m.content, "export GH_TOKEN=[redacted:github-token]");
        // Nothing there again.
        assert!(omoikane::memory::redact(&mut db, &id, None).unwrap().redacted.is_empty());
    }
    let h = e.json(&["history", &id], &[]);
    let h = h.as_array().unwrap();
    assert_eq!(h.len(), 2, "{h:?}");
    assert_eq!(h[0]["reason"], "redacted");
    assert!(h.iter().all(|v| !v.to_string().contains("ghp_")), "{h:?}");
    let doctor = String::from_utf8(e.omoi(&["doctor"], None, &[]).stdout).unwrap();
    assert!(doctor.contains("no memory looks like it holds one"), "{doctor}");
}

/// 1.8.6: handwritten passwords, in Spanish and in English. The value is redacted, not the word.
#[test]
fn handwritten_passwords() {
    for (t, expected) in [
        ("password: hunter2", "password: [redacted:password]"),
        ("Password=hunter2", "Password=[redacted:password]"),
        ("pass=Xy7#k2mQ en la VPN", "pass=[redacted:password] en la VPN"),
        ("PWD=s3cr3t#9", "PWD=[redacted:password]"),
        ("export DB_PASSWORD=Xy7#k2mQ", "export DB_PASSWORD=[redacted:password]"),
        ("PGPASSWORD=hunter2 psql -h db", "PGPASSWORD=[redacted:password] psql -h db"),
        ("{\"user\": \"marc\", \"password\": \"hunter2\"}", "{\"user\": \"marc\", \"password\": \"[redacted:password]\"}"),
        ("passwd := 'Xy7#k2'", "passwd := '[redacted:password]'"),
        ("la contraseña es Xy7#k2mQ", "la contraseña es [redacted:password]"),
        ("La Contraseña es: Xy7#k2mQ.", "La Contraseña es: [redacted:password]."),
        ("LA CONTRASEÑA ES Xy7#k2mQ", "LA CONTRASEÑA ES [redacted:password]"),
        ("la contraseña del wifi es Pollo2024#, no la cambies", "la contraseña del wifi es [redacted:password], no la cambies"),
        ("la contraseña de la base de datos es «Xy7#k2 mQ»", "la contraseña de la base de datos es «[redacted:password]»"),
        ("the password is hunter2", "the password is [redacted:password]"),
        ("The wifi password is \"correct horse 9\"", "The wifi password is \"[redacted:password]\""),
        ("the password for root was Xy7#k2mQ", "the password for root was [redacted:password]"),
        ("mysql -u root --password Xy7#k2mQ", "mysql -u root --password [redacted:password]"),
        ("mysql -u root --password=Xy7#k2mQ", "mysql -u root --password=[redacted:password]"),
    ] {
        assert_eq!(redact(t).0, expected, "{t}");
        assert_eq!(kinds_of(t), vec!["password"], "{t}");
        assert_eq!(redact(expected).0, expected, "running it again changes «{expected}»");
    }
}

/// Normal prose and code that talk about passwords without giving any.
#[test]
fn passwords_without_false_positives() {
    for t in [
        "la contraseña se guarda en el llavero",
        "la contraseña es segura y la guarda Bitwarden",
        "la contraseña es la del router",
        "la contraseña de 12 caracteres se pide al entrar",
        "la contraseña es de 16 caracteres como mínimo",
        "contraseñas: en el gestor, nunca en el repo",
        "password reset flow",
        "the password is required",
        "the password is 8 chars long",
        "the password is SHA256-hashed before saving",
        "Password: see the vault",
        "password: <your password>",
        "PASSWORD: ********",
        "password: ${{ secrets.DB_PASSWORD }}",
        "password=$DB_PASSWORD",
        "set PGPASSWORD=%DB_PASS%",
        "password = os.environ[\"DB_PASSWORD\"]",
        "password = getpass()",
        "password=config.db_password",
        "if password == \"x1\": return",
        "password_hash = bcrypt(pw)",
        "docker login --password-stdin < token.txt",
        "passwordless login with passkeys",
        "Tests pass: 45/45",
        "compass=N12 bypass=1",
        "let p = Password::new(\"x\");",
        "--no-password",
        "cd ~ && pwd",
        "password: [redacted:password]",
    ] {
        assert_clean(t);
    }
}

/// 1.8.6: the `rcm=` of LinkedIn URLs (the public id of a profile) is not a secret.
#[test]
fn linkedin_rcm_is_not_a_secret() {
    assert_clean("https://www.linkedin.com/feed/update/urn:li:activity:7390000000000000000/?rcm=ACoAAD1xYz2AbCdEf3GhIjK4LmNoPq5RsTuVw6Xy");
    assert_clean("https://www.linkedin.com/in/ACoAAD1xYz2AbCdEf3GhIjK4LmNoPq5RsTuVw6Xy");
    assert_clean("perfil ACoAAD1xYz2AbCdEf3GhIjK4LmNoPq5RsTuVw6Xy en Sales Navigator: ACwAAD1xYz2AbCdEf3GhIjK4LmNoPq5RsTuVw6Xy");
    // The rest of that URL is still checked: a real token in another parameter is redacted.
    assert_eq!(
        kinds_of("https://www.linkedin.com/feed/?rcm=ACoAAD1xYz2AbCdEf3GhIjK4LmNoPq5RsTuVw6Xy&access_token=q7XbP2mZr9KdT4wLs8NcV1hY6fJa3GeU0"),
        vec!["token"]
    );
}

/// 1.8.6: the 2 bytes before «password» were looked at as `&str` (`--password`) and panicked if
/// they fell in the middle of a multi-byte character. Through `remember`, and through `review --all` over what was
/// saved without redacting.
#[test]
fn passwords_after_multibyte_chars() {
    for t in ["—password x1", "x…password: abc", "“password: x1”", "éé--password Xy7#k2"] {
        let _ = findings(t);
    }
    assert_eq!(redact("“password: Xy7#k2”").0, "“password: [redacted:password]”");
    assert_eq!(redact("éé --password Xy7#k2").0, "éé --password [redacted:password]");

    let e = TestEnv::new("multibyte");
    for (i, t) in ["—password x1", "x…password: abc", "“password: x1”"].iter().enumerate() {
        let o = e.omoi(&["--json", "remember", "-k", "fact", "-t", &format!("Texto {i}"), "--force", t], None, &[]);
        let id = serde_json::from_slice::<serde_json::Value>(&o.stdout).unwrap()["id"].as_str().unwrap().to_string();
        assert!(!e.content(&id).is_empty());
        e.omoi(&["--json", "remember", "-k", "fact", "-t", &format!("Sin redactar {i}"), "--force", t], None, &[("OMOIKANE_REDACT", "0")]);
    }
    e.omoi(&["review", "--all"], None, &[]);
    e.omoi(&["--json", "review", "--all"], None, &[]);
}

/// 1.21: Hugging Face tokens (no digit needed) and the value after a key named like a secret, `/` and
/// `+` included: an AWS secret key is not cut at its slashes into chunks that stay in the clear.
#[test]
fn hf_tokens_and_values_of_secret_keys() {
    let hf = concat!("hf", "_AbCdEfGhIjKlMnOpQrStUvWxYzAbCdEfGh");
    assert_eq!(kinds_of(&format!("export HUGGINGFACE_HUB_TOKEN={hf}")), vec!["hf-token"]);
    assert_eq!(redact(&format!("el token es {hf}")).0, "el token es [redacted:hf-token]");
    let aws = "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY+9z";
    for (t, kind) in [
        (format!("aws_secret_access_key = {aws}"), "aws-secret"),
        (format!("AWS_SECRET_ACCESS_KEY={aws}"), "aws-secret"),
        (format!("\"client_secret\": \"{aws}\""), "secret"),
        (format!("api_key: {aws}."), "secret"),
        (format!("STRIPE_WEBHOOK_TOKEN := {aws}"), "secret"),
    ] {
        let (s, found) = redact(&t);
        assert_eq!(kinds(&found), vec![kind], "{t}");
        assert!(!s.contains("bPxRfiCY") && !s.contains("K7MDENG"), "{t} → {s}");
    }
    // A word, a number, a placeholder or code after the name is not a secret.
    for t in [
        "the token: required",
        "max_token = 4096",
        "api_key = os.environ[\"API_KEY\"]",
        "secret: ${{ secrets.AWS_SECRET }}",
        "token == previous_token",
        "hf_hub_download(repo_id)",
        "Secret::new(value)",
    ] {
        assert_clean(t);
    }
}

/// 1.21: a memory's structured data is redacted with its key as context: `{"password": "Fake#Pass99"}`
/// has the word that says it is a password in the key, not in the value.
#[test]
fn data_values_are_redacted_with_their_key() {
    let dir = common::TempDir::new("secretos-datos");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let new = omoikane::memory::NewMemory { project: String::new(), kind: Some(omoikane::memory::Kind::Fact), title: "Base de datos de pruebas".into(), content: "Datos de conexión.".into(), ..Default::default() };
    let m = omoikane::memory::save(&mut db, new, None).unwrap();
    let data = serde_json::json!({
        "db": { "user": "app", "password": "Fake#Pass99", "DB_PASSWORD": "otra-clave-1", "pin_password": 12345678 },
        "api_key": "abcdEFGH1234", "tokens": ["aqui-no-hay-nada"], "pass": "yes", "pwd": "Xy7#k2pq",
        "contraseña": "$CONTRASENA", "notes": "todo bien"
    });
    let kinds = omoikane::memory::set_data(&mut db, &m.id, Some(data)).unwrap();
    assert!(!kinds.is_empty());
    let stored = omoikane::memory::data_of(&db, &[&m.id]).unwrap()[&m.id].clone();
    assert_eq!(stored["db"]["password"], "[redacted:password]", "{stored}");
    assert_eq!(stored["db"]["DB_PASSWORD"], "[redacted:password]", "{stored}");
    assert_eq!(stored["db"]["pin_password"], "[redacted:password]", "{stored}");
    assert_eq!(stored["db"]["user"], "app");
    assert_eq!(stored["api_key"], "[redacted:secret]", "{stored}");
    assert_eq!(stored["pwd"], "[redacted:password]", "{stored}");
    // Not a secret: «pass: yes», a placeholder, an ordinary field.
    assert_eq!((stored["pass"].as_str(), stored["contraseña"].as_str(), stored["notes"].as_str()), (Some("yes"), Some("$CONTRASENA"), Some("todo bien")));
    assert_eq!(stored["tokens"][0], "aqui-no-hay-nada");
}

/// 1.21: the reason of a change and of a verdict written here are redacted like the text: they stay in
/// the history and travel with sync.
#[test]
fn reasons_of_changes_and_verdicts_are_redacted() {
    use omoikane::memory::{self, Changes, Kind, NewMemory};
    let dir = common::TempDir::new("secretos-motivos");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let save = |db: &mut rusqlite::Connection, t: &str| memory::save(db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: t.into(), content: "Algo.".into(), ..Default::default() }, None).unwrap();
    let a = save(&mut db, "El token de CI");
    let b = save(&mut db, "El token nuevo de CI");
    let c = Changes { content: Some("Rotado.".into()), reason: Some(format!("rotado, el viejo era {TOKEN}")), ..Default::default() };
    memory::update(&mut db, &a.id, c, None).unwrap();
    let h = memory::history(&db, &a.id).unwrap();
    assert_eq!(h[0].reason.as_deref(), Some("rotado, el viejo era [redacted:github-token]"));
    omoikane::verdicts::set(&db, &a.id, &b.id, omoikane::verdicts::SUPERSEDED, &format!("el nuevo es {TOKEN}"), "agent").unwrap();
    let reason: String = db.query_row("SELECT reason FROM verdict WHERE memory_id = ?1", [&a.id], |r| r.get(0)).unwrap();
    assert_eq!(reason, "el nuevo es [redacted:github-token]");
}

/// 1.21: «Redact» also cleans a secret that is left only in the history (saved with redaction off and
/// then replaced), version reasons included.
#[test]
fn redact_cleans_a_secret_left_only_in_the_history() {
    use omoikane::memory::{self, Changes, Kind, NewMemory};
    let dir = common::TempDir::new("secretos-historial");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let m = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Token de CI".into(), content: "Algo.".into(), ..Default::default() }, None).unwrap();
    // As a copy or redaction off would have left it: the secret only in an earlier version and its reason.
    memory::update(&mut db, &m.id, Changes { content: Some("Rotado, ya no vale.".into()), reason: Some("x".into()), ..Default::default() }, None).unwrap();
    db.execute("UPDATE memory_version SET content = ?2, reason = ?3 WHERE memory_id = ?1", rusqlite::params![m.id, format!("export GH_TOKEN={TOKEN}"), format!("el viejo era {TOKEN}")]).unwrap();
    let r = memory::redact(&mut db, &m.id, None).unwrap();
    assert_eq!(r.content, "Rotado, ya no vale.");
    assert_eq!(r.redacted, vec!["github-token", "github-token"]);
    let h = memory::history(&db, &m.id).unwrap();
    assert_eq!(h.len(), 1, "the live text was clean: no new version");
    assert_eq!((h[0].content.as_str(), h[0].reason.as_deref()), ("export GH_TOKEN=[redacted:github-token]", Some("el viejo era [redacted:github-token]")));
    assert!(memory::redact(&mut db, &m.id, None).unwrap().redacted.is_empty());
}

/// The history warnings of `review` for every memory (`history_secret`), with their detail.
fn history_warnings(db: &rusqlite::Connection) -> Vec<omoikane::review::Notice> {
    omoikane::review::notices(db, &omoikane::memory::Scope::All).unwrap().into_iter().filter(|a| a.kind == "history_secret").collect()
}

/// 1.22: Review warns about a memory whose text is clean but whose history still holds a secret (an
/// earlier version and the reason of a change), without showing it; «Redact» cleans it and the warning
/// goes away at once, although nothing the review fingerprint looks at changed.
#[test]
fn review_warns_about_a_secret_left_only_in_the_history() {
    use omoikane::memory::{self, Changes, Kind, NewMemory};
    let dir = common::TempDir::new("secretos-historial-aviso");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let m = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Token de CI".into(), content: "Algo.".into(), ..Default::default() }, None).unwrap();
    let clean = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Otra cosa".into(), content: "Nada.".into(), ..Default::default() }, None).unwrap();
    memory::update(&mut db, &m.id, Changes { content: Some("Rotado, ya no vale.".into()), reason: Some("x".into()), ..Default::default() }, None).unwrap();
    memory::update(&mut db, &clean.id, Changes { content: Some("Sigue sin nada.".into()), reason: Some("y".into()), ..Default::default() }, None).unwrap();
    // As a copy from before redaction (or OMOIKANE_REDACT=0) left it: only in the earlier version and its reason.
    db.execute("UPDATE memory_version SET content = ?2, reason = ?3 WHERE memory_id = ?1", rusqlite::params![m.id, format!("export GH_TOKEN={TOKEN}"), format!("el viejo era {TOKEN}")]).unwrap();
    let all = omoikane::review::notices(&db, &memory::Scope::All).unwrap();
    assert!(!all.iter().any(|a| a.kind == omoikane::review::SECRET), "the live text is clean: {all:?}");
    let w = history_warnings(&db);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].memory_id, m.id);
    assert_eq!(w[0].detail, "looks like a secret in its change reasons, earlier versions: 2 (github-token); redact it");
    assert!(!format!("{w:?}").contains("ghp_"));
    // The second read comes from what was checked, the same.
    assert_eq!(history_warnings(&db).len(), 1);
    // «Redact» cleans the history, and the warning goes.
    let r = memory::redact(&mut db, &m.id, None).unwrap();
    assert_eq!(r.redacted, vec!["github-token", "github-token"]);
    assert!(history_warnings(&db).is_empty());
    // A new version with a secret (a change with redaction off) warns again: its stamp changed.
    memory::update(&mut db, &clean.id, Changes { content: Some("Tercera.".into()), reason: Some("z".into()), ..Default::default() }, None).unwrap();
    let v: i64 = db.query_row("SELECT max(version) FROM memory_version WHERE memory_id = ?1", [&clean.id], |r| r.get(0)).unwrap();
    db.execute("UPDATE memory_version SET title = ?3 WHERE memory_id = ?1 AND version = ?2", rusqlite::params![clean.id, v, format!("Otra cosa {TOKEN}")]).unwrap();
    let w = history_warnings(&db);
    assert_eq!(w.iter().map(|a| a.memory_id.as_str()).collect::<Vec<_>>(), vec![clean.id.as_str()], "{w:?}");
    // «It's fine as it is» silences it, like the other warnings.
    omoikane::review::dismiss(&db, &clean.id, "history_secret", "").unwrap();
    assert!(history_warnings(&db).is_empty());
}

/// 1.22: the same for what `extra` keeps (its data, the reason of its review date, its evidence),
/// which no version holds: Review warns and «Redact» cleans it, even with redaction off.
#[test]
fn review_warns_about_a_secret_in_the_data_and_redact_cleans_it() {
    use omoikane::memory::{self, Kind, NewMemory};
    let dir = common::TempDir::new("secretos-extra-aviso");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let m = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Base de pruebas".into(), content: "Datos de conexión.".into(), ..Default::default() }, None).unwrap();
    // As a version before 1.21 (or a peer's sync) left it.
    let extra = serde_json::json!({
        "data": { "db": { "user": "app", "password": "Fake#Pass99" } },
        "review_reason": format!("caduca el {TOKEN}"),
        "evidence": [{ "kind": "tested", "detail": format!("curl -H 'Authorization: {TOKEN}' ok") }],
    });
    db.execute("UPDATE memory SET extra = ?2 WHERE id = ?1", rusqlite::params![m.id, extra.to_string()]).unwrap();
    let w = history_warnings(&db);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].detail, "looks like a secret in its data, review reason, evidence: 3 (password, github-token); redact it");
    assert!(!format!("{w:?}").contains("Fake#Pass99"));

    let r = memory::redact(&mut db, &m.id, None).unwrap();
    assert_eq!(r.redacted, vec!["password", "github-token", "github-token"]);
    let stored = memory::data_of(&db, &[&m.id]).unwrap()[&m.id].clone();
    assert_eq!(stored, serde_json::json!({ "db": { "user": "app", "password": "[redacted:password]" } }));
    assert_eq!(r.review_reason.as_deref(), Some("caduca el [redacted:github-token]"));
    assert_eq!(r.evidence[0].detail, "curl -H 'Authorization: [redacted:github-token]' ok");
    assert!(history_warnings(&db).is_empty());
    assert!(memory::redact(&mut db, &m.id, None).unwrap().redacted.is_empty());
}

/// 1.22.1: what `extra` holds under keys this version doesn't know (a later version's, or written by
/// hand) is scanned too: Review warns and «Redact» cleans it. The keys it knows that hold no text
/// (`provenance`, `valid`) give no warning for their hashes and ids.
#[test]
fn review_and_redact_cover_keys_of_extra_this_version_does_not_know() {
    use omoikane::memory::{self, Kind, NewMemory};
    let dir = common::TempDir::new("secretos-extra-desconocido");
    let mut db = omoikane::db::open(&dir.join("o.db")).unwrap();
    let m = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Notas futuras".into(), content: "Nada aquí.".into(), ..Default::default() }, None).unwrap();
    let quiet = memory::save(&mut db, NewMemory { project: String::new(), kind: Some(Kind::Fact), title: "Con procedencia".into(), content: "Tampoco.".into(), ..Default::default() }, None).unwrap();
    let extra = serde_json::json!({ "future_notes": format!("deploy with {TOKEN}"), "later": { "password": "Fake#Pass99" } });
    db.execute("UPDATE memory SET extra = ?2 WHERE id = ?1", rusqlite::params![m.id, extra.to_string()]).unwrap();
    let provenance = serde_json::json!({ "provenance": { "session": "f5d82824-37af-4704-8e90-6004cc45d99c", "commit": "0047d14e3f2a9b8c7d6e5f4a3b2c1d0e9f8a7b6c" } });
    db.execute("UPDATE memory SET extra = ?2 WHERE id = ?1", rusqlite::params![quiet.id, provenance.to_string()]).unwrap();
    let w = history_warnings(&db);
    assert_eq!(w.iter().map(|a| a.memory_id.as_str()).collect::<Vec<_>>(), vec![m.id.as_str()], "{w:?}");
    assert_eq!(w[0].detail, "looks like a secret in its other data: 2 (github-token, password); redact it");

    let r = memory::redact(&mut db, &m.id, None).unwrap();
    assert_eq!(r.redacted.len(), 2, "{:?}", r.redacted);
    let stored: String = db.query_row("SELECT extra FROM memory WHERE id = ?1", [&m.id], |f| f.get(0)).unwrap();
    let stored: serde_json::Value = serde_json::from_str(&stored).unwrap();
    assert_eq!(stored, serde_json::json!({ "future_notes": "deploy with [redacted:github-token]", "later": { "password": "[redacted:password]" } }));
    assert!(history_warnings(&db).is_empty());
}

/// 1.23.1: the detector that reads the words around a value looks back a bounded stretch, whatever the text.
#[test]
fn the_cost_of_reading_the_context_grows_with_the_text() {
    for piece in [format!("{} ", made_up(HEX, 32)), "[redacted:".into(), "token ".into(), format!("{}/", made_up(LOWER, 24)), "a-b_".into(), "\n".into()] {
        let cost = |n: usize| {
            let t = piece.repeat(n);
            (0..3).map(|_| {
                let t0 = std::time::Instant::now();
                std::hint::black_box(findings(&t));
                t0.elapsed().as_secs_f64()
            }).fold(f64::MAX, f64::min)
        };
        let (small, large) = (cost(1_500), cost(12_000));
        assert!(large < small * 24.0 + 0.005, "«{piece}», 8 times the text: {small} s, {large} s");
    }
}

/// Many values under one long key: the key is read once per value, but only its end.
#[test]
fn the_cost_of_an_array_under_a_long_key() {
    let cost = |n: usize| {
        let key = "a".repeat(n * 40);
        (0..3).map(|_| {
            let t0 = std::time::Instant::now();
            for _ in 0..n {
                std::hint::black_box(secrets::redact_keyed(&key, "a"));
            }
            t0.elapsed().as_secs_f64()
        }).fold(f64::MAX, f64::min)
    };
    let (small, large) = (cost(500), cost(4_000));
    assert!(large < small * 24.0, "8 times: {small} s, {large} s");
}
