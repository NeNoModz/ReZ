// SPDX-License-Identifier: GPL-3.0-or-later
//! Takes out of a text what could identify the player or give access to an account: the name
//! in a user folder's path, email addresses, Windows account ids, access tokens, API keys,
//! passwords and webhook addresses. When unsure it hides more, not less.

/// What may follow a user folder's name in a path or a text.
const ENDS: [char; 9] = ['\\', '/', '"', '\'', '<', '>', '|', '\n', '\r'];
/// A `name=value` or `name: value` whose name holds one of these hides the value.
const SECRET_NAMES: [&str; 9] = ["token", "secret", "password", "passwd", "apikey", "api_key", "api-key", "authorization", "cookie"];
const TOKEN_HEADS: [&str; 12] = ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", concat!("git", "hub_pat_"), "sk-", "xoxb-", "xoxp-", "akia", "aiza", "glpat-"];
const WEBHOOK: &str = "discord.com/api/webhooks/";

pub fn personal(text: &str) -> String {
    let text = user_folders(text);
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        out.push_str(&words(&secrets(line)));
    }
    out
}

/// `...\Users\<name>` (also with `/`, doubled separators as in JSON, and `/home/<name>`).
fn user_folders(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut at = 0;
    loop {
        let found = ["users", "home"].iter().filter_map(|w| lower[at..].find(w).map(|i| (at + i, w.len()))).min();
        let Some((start, len)) = found else { break };
        at = start + len;
        let before = text[..start].chars().next_back();
        let rest = &text[at..];
        let name_at = rest.len() - rest.trim_start_matches(['\\', '/']).len();
        if !matches!(before, Some('\\' | '/')) || name_at == 0 {
            continue;
        }
        let from = at + name_at;
        let end = text[from..].find(ENDS).map_or(text.len(), |e| from + e);
        if end == from || text[from..end].starts_with("<hidden>") {
            continue;
        }
        out.push_str(&text[copied..from]);
        out.push_str("<user>");
        copied = end;
        at = end;
    }
    out.push_str(&text[copied..]);
    out
}

/// Values named as secrets, `Bearer x` and webhook addresses, in one line.
fn secrets(line: &str) -> String {
    let mut out = line.to_string();
    let lower = |s: &str| s.to_ascii_lowercase();
    let ends = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '&' | ';' | ',' | '}' | ')');
    if let Some(at) = lower(&out).find(WEBHOOK) {
        let from = at + WEBHOOK.len();
        let end = out[from..].find(ends).map_or(out.len(), |e| from + e);
        out.replace_range(from..end, "<key>");
    }
    for name in SECRET_NAMES.iter().chain(["bearer"].iter()) {
        let mut at = 0;
        while let Some(found) = lower(&out)[at..].find(name) {
            at += found + name.len();
            let rest = &out[at..];
            // The rest of the name (`token_id`), its closing quote, then `=`, `:` or, for
            // `Bearer`, a space; then an opening quote.
            let tail = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let tail = tail.trim_start_matches(['"', '\'']);
            let spaced = tail.trim_start_matches(' ');
            let value = if *name == "bearer" && tail.starts_with(' ') {
                spaced
            } else if let Some(v) = spaced.strip_prefix(['=', ':']) {
                v.trim_start_matches([' ', '"', '\''])
            } else {
                continue;
            };
            // `Authorization: Bearer x`: the next round takes x.
            if value.is_empty() || value.starts_with('<') || lower(value).starts_with("bearer ") {
                continue;
            }
            let from = out.len() - value.len();
            let end = value.find(ends).map_or(out.len(), |e| from + e);
            if end > from {
                out.replace_range(from..end, "<key>");
            }
        }
    }
    out
}

/// Email addresses, Windows account ids and words shaped like a token.
fn words(line: &str) -> String {
    let part = |c: char| c.is_ascii_alphanumeric() || "._%+-@".contains(c);
    let mut out = String::with_capacity(line.len());
    let mut word = String::new();
    for c in line.chars().map(Some).chain(std::iter::once(None)) {
        match c {
            Some(c) if part(c) => word.push(c),
            _ => {
                out.push_str(&judged(&word));
                word.clear();
                out.extend(c);
            }
        }
    }
    out
}

fn judged(word: &str) -> String {
    let core = word.trim_matches(['.', '-', '+']);
    let hidden = |with: &str| word.replacen(core, with, 1);
    if let Some((user, domain)) = core.split_once('@') {
        let tld = domain.rsplit_once('.').map_or("", |(_, t)| t);
        if !user.is_empty() && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()) {
            return hidden("<email>");
        }
    }
    let lower = core.to_ascii_lowercase();
    if lower.starts_with("s-1-5-21-") {
        return hidden("<account>");
    }
    let token_head = TOKEN_HEADS.iter().any(|h| lower.starts_with(h) && core.len() >= h.len() + 12);
    // A JSON web token: three parts, the first one a JSON object in base64.
    let jwt = core.starts_with("eyJ") && core.len() > 30 && core.matches('.').count() == 2;
    // A long random-looking run: both cases and digits, no separator a name would have.
    let random = core.len() >= 32
        && !core.contains(['.', '_', '-', '%', '+', '@'])
        && core.chars().any(|c| c.is_ascii_uppercase())
        && core.chars().any(|c| c.is_ascii_lowercase())
        && core.chars().filter(char::is_ascii_digit).count() >= 3;
    if token_head || jwt || random {
        return hidden("<key>");
    }
    word.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_hide_the_user_name_in_any_kind_of_path() {
        // "~" is removed at run time: the source holds no text that looks like a real path.
        let un = |s: &str| s.replace('~', "");
        for (text, clean) in [
            (r"C~:\Users\Pepe Perez\AppData\x.log", r"C:\Users\<user>\AppData\x.log"),
            (r#"{"dir":"C~:\\Users\\pepe\\Games"}"#, r#"{"dir":"C:\\Users\\<user>\\Games"}"#),
            ("D~:/users/pepe/x and /home/pepe/y", "D:/users/<user>/x and /home/<user>/y"),
            (r"at C~:\Users\pepe", r"at C:\Users\<user>"),
        ] {
            assert_eq!(personal(&un(text)), un(clean));
        }
        assert_eq!(personal("3 users online, go home"), "3 users online, go home");
    }

    #[test]
    fn should_hide_emails_tokens_and_keys() {
        // "~" is removed at run time: the source holds no text that looks like a real secret.
        let un = |s: &str| s.replace('~', "");
        for bad in [
            "mail pepe.perez+x@~example.co.uk.",
            "ghp~_0123456789abcdefABCDEF0123456789abcd",
            "git~hub_pat_11ABCDEFG0123456789_abcdefgh",
            "sk-proj-abcdefgh12345678ijklmnop",
            "Authorization: Bearer abc.def-ghi123",
            "GTAHUB_TOKEN=abcd1234 next",
            r#""password": "hunter22""#,
            "api_key: XyZ987",
            "https://discord~.com/api/webhooks/123456/AbCdEf-ghij",
            "jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.sig-nature_123",
            "sid S-1-5-21-1111111111-2222222222-3333333333-1001",
            "key aB3dE5gH7jK9mN1pQ3rS5tU7vW9xY1zA2cD4",
        ] {
            let bad = un(bad);
            let clean = personal(&bad);
            for leak in ["pepe", "example", "0123456789abcdef", "abcdefgh", "abc.def", "abcd1234", "hunter22", "XyZ987", "AbCdEf", "eyJ", "1111111111", "aB3dE5"] {
                assert!(!clean.contains(leak), "{bad} -> {clean}");
            }
        }
    }

    #[test]
    fn should_leave_what_a_log_says_about_the_game() {
        let log = "2026-12-13T17:00:05.000000Z  INFO rez_gpu::host: 23.6 fps, 42.3 ms/frame; driver 32.0.21025.1000\n\
exit 0xC0000005 in amd-preload-v1\\logs\\20261213-170000-runtime.log REZ_DSTORAGE_STAGING_MB=256 token count 3\n";
        assert_eq!(personal(log), log);
    }
}
