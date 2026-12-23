// SPDX-License-Identifier: GPL-3.0-or-later
//! Takes out of a text what could identify the player or give access to an account: the name
//! in a user folder's path, email addresses, Windows account ids, access tokens, API keys,
//! passwords and what gives access in an address (an id or a key in its path or its query, what
//! follows a hook in its path, a `user:password@` host, the values of its query). When unsure it
//! hides more, not less.

/// What may follow a user folder's name in a path or a text.
const ENDS: [char; 9] = ['\\', '/', '"', '\'', '<', '>', '|', '\n', '\r'];
/// A `name=value` or `name: value` whose name holds one of these hides the value.
const SECRET_NAMES: [&str; 9] = ["token", "secret", "password", "passwd", "apikey", "api_key", "api-key", "authorization", "cookie"];
const TOKEN_HEADS: [&str; 12] = ["ghp_", "gho_", "ghu_", "ghs_", "ghr_", concat!("git", "hub_pat_"), "sk-", "xoxb-", "xoxp-", "akia", "aiza", "glpat-"];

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

/// Values named as secrets, `Bearer x` and what gives access in an address ([`addresses`]), in one line.
fn secrets(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let ends = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '&' | ';' | ',' | '}' | ')');
    // Every value is looked for in the line as it came and all of them are hidden at the end, so a
    // value that takes the next name with it (`Bearer x-Bearer y`) does not leave that name's value.
    let mut values = Vec::new();
    for name in SECRET_NAMES.iter().chain(["bearer"].iter()) {
        for (found, _) in lower.match_indices(name) {
            let rest = &line[found + name.len()..];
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
            let from = line.len() - value.len();
            // `Authorization: Bearer x`: the round of `Bearer` takes x.
            if value.is_empty() || value.starts_with('<') || lower[from..].starts_with("bearer ") {
                continue;
            }
            let end = value.find(ends).map_or(line.len(), |e| from + e);
            if end > from {
                values.push((from, end));
            }
        }
    }
    values.sort_unstable();
    let mut out = String::with_capacity(line.len());
    let mut kept = 0;
    for (from, end) in values {
        // Values that overlap (`token: password=x`) make one `<key>`.
        if from >= kept {
            out.push_str(&line[kept..from]);
            out.push_str("<key>");
        }
        kept = kept.max(end);
    }
    out.push_str(&line[kept..]);
    // Addresses after the names: a `<key>` in an address could take a name (`token:`) whose value
    // comes after it.
    addresses(&out)
}

/// What ends an address in a text: only signs that also end a secret's value, so that what follows
/// a key in the same word (`]`, `>`, `` ` ``, `|`) goes with it.
fn ends_address(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ';' | '}' | ')')
}

/// A piece of an address shaped like an id or a key:
/// - a run of 20 or more letters, digits, `-` and `_` with both cases, whatever signs are around it
///   (a dot, `>`, `]`, `` ` ``...);
/// - or 4 digits or more. With a dot, 4 of them in a row, so versions such as `v2.14.16` or `566.36`
///   stay; and the last piece stays when it is a plain file name: letters, digits, `.`, `-` and `_`
///   only, a letter before the last dot, an extension that starts with a letter, no more than 8
///   digits in a row and no dot between two runs of 4 (`x-20261213.log` stays; `123456789.json` and
///   `1234.5678x.log` are ids).
fn key_like(part: &str, last: bool) -> bool {
    let long = |s: &str| s.len() >= 20 && s.contains(|c: char| c.is_ascii_uppercase()) && s.contains(|c: char| c.is_ascii_lowercase());
    if part.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).any(long) {
        return true;
    }
    if part.chars().filter(char::is_ascii_digit).count() < 4 {
        return false;
    }
    let Some((name, ext)) = part.rsplit_once('.') else { return true };
    let most_in_a_row = part.split(|c: char| !c.is_ascii_digit()).map(str::len).max().unwrap_or(0);
    let id_dot = part.match_indices('.').any(|(at, _)| {
        part[..at].chars().rev().take_while(char::is_ascii_digit).count() >= 4
            && part[at + 1..].chars().take_while(char::is_ascii_digit).count() >= 4
    });
    let file = last
        && !id_dot
        && most_in_a_row <= 8
        && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        && name.contains(|c: char| c.is_ascii_alphabetic())
        && ext.starts_with(|c: char| c.is_ascii_alphabetic())
        && ext.chars().all(|c| c.is_ascii_alphanumeric());
    most_in_a_row >= 4 && !file
}

/// Whether the text before `://` ends in a scheme: the run of letters, digits, `+`, `-` and `.` just
/// before it holds a letter, where the scheme starts (RFC 3986). `s3://` and `x1://` count.
fn scheme(before: &str) -> bool {
    let start = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')).len();
    before[start..].contains(|c: char| c.is_ascii_alphabetic())
}

/// Where a host starts if one ends at the `/` at `slash`: the letters, digits, `.` and `-` just
/// before it, with a name, a dot and a top-level name of two letters or more (`discord.com`, not
/// `v2.14.16` or `e.g.`). What is before the host (`[`, `**`, `url=`, `x/`) is not part of it.
fn host(word: &str, slash: usize) -> Option<usize> {
    let start = word[..slash].trim_end_matches(|c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-').len();
    let (name, tld) = word[start..slash].rsplit_once('.')?;
    let named = name.contains(|c: char| c.is_ascii_alphanumeric());
    (named && tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())).then_some(start)
}

/// Whether a piece of an address holds `user:password@`.
fn login(part: &str) -> bool {
    part.rfind('@').is_some_and(|at| part[..at].contains(':'))
}

/// Where what gives access starts in the path of an address: at the first piece between `/` shaped
/// like a key ([`key_like`]) or holding `user:password@`, or after a piece that names a hook
/// (`webhooks`, `hooks`...), since the id and the token of a hook come after it whatever their shape.
/// `file` lets the last piece be a plain file name. `None` when nothing in it gives access.
fn cut(path: &str, file: bool) -> Option<usize> {
    let mut at = 0;
    for part in path.split('/') {
        let end = at + part.len();
        if key_like(part, file && end == path.len()) || login(part) {
            return Some(at);
        }
        if end < path.len() && part.to_ascii_lowercase().contains("hook") {
            return Some(end + 1);
        }
        at = end + 1;
    }
    None
}

/// [`cut`] in the query of an address (from its `?` or `#`): in a name, also one with no value, or
/// in a value, read as a path (an address there, as in a redirect, goes the same way), or at a name
/// or a value shaped like a key as a whole. The values before it go in `values`, to be hidden.
fn query_cut(query: &str, values: &mut Vec<std::ops::Range<usize>>) -> Option<usize> {
    let part_cut = |s: &str| if key_like(s, false) || login(s) { Some(0) } else { cut(s, false) };
    let mut at = 0;
    for piece in query.split_inclusive(['?', '&', '#']) {
        let body = piece.strip_suffix(['?', '&', '#']).unwrap_or(piece);
        let (name, value) = body.split_once('=').unwrap_or((body, ""));
        if let Some(c) = part_cut(name) {
            return Some(at + c);
        }
        // What gives access in a value: the value and everything after it.
        let v = at + name.len() + 1;
        if part_cut(value).is_some() {
            return Some(v);
        }
        if !value.is_empty() {
            values.push(v..v + value.len());
        }
        at += piece.len();
    }
    None
}

/// One word, if it holds an address: from the first `/` that ends `scheme://` (the address starts
/// after it) or a host (the address starts at the host). An authority with `@` (the host as well, as
/// in an email address) and the values of its query become `<key>`, and so does everything from where
/// [`cut`] or [`query_cut`] finds what gives access. The rest stays, also what is before the address.
/// `None` when the word holds no address.
fn address(word: &str) -> Option<String> {
    let from = word.match_indices('/').find_map(|(n, _)| match word[..n].strip_suffix(':') {
        Some(before) if word[n + 1..].starts_with('/') && scheme(before) => Some(n + 2),
        _ => host(word, n),
    })?;
    let (head, rest) = word.split_at(from);
    let (authority, tail) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (path, query) = tail.split_at(tail.find(['?', '#']).unwrap_or(tail.len()));
    let mut values = Vec::new();
    let end = cut(path, true).or_else(|| query_cut(query, &mut values).map(|c| path.len() + c)).unwrap_or(tail.len());
    let mut out = head.to_string();
    out.push_str(if authority.contains('@') { "<key>" } else { authority });
    let mut kept = 0;
    for value in values {
        out.push_str(&tail[kept..path.len() + value.start]);
        out.push_str("<key>");
        kept = path.len() + value.end;
    }
    out.push_str(&tail[kept..end]);
    if end < tail.len() {
        out.push_str("<key>");
    }
    Some(out)
}

/// The words of a line through [`address`], the rest as it was.
fn addresses(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut word = String::new();
    for c in line.chars().map(Some).chain(std::iter::once(None)) {
        match c {
            Some(c) if !ends_address(c) => word.push(c),
            _ => {
                out.push_str(address(&word).as_deref().unwrap_or(&word));
                word.clear();
                out.extend(c);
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

/// Hexadecimal runs up to this many digits are kept by [`sanitize`]: pipeline keys (16) and shader hashes (32).
const MAX_KEPT_HEX: usize = 32;

/// Removes what could identify the player: the values of the folders and names
/// given (user profile, local app data, game folder, user and machine name),
/// any `C:\Users\<name>` left, and long hexadecimal identifiers (more than 32 digits: the 16 and 32 digit hashes of
/// pipelines and shaders are not personal and stay readable in a crash report).
pub fn sanitize(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    let mut secrets: Vec<&String> = secrets.iter().filter(|s| s.trim().len() >= 3).collect();
    // Longest first: a folder before the user name inside it.
    secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for s in secrets {
        out = replace_ignore_case(&out, s, "<hidden>");
    }
    // Any user folder left, emails, tokens and keys ([`personal`]).
    let result = personal(&out);
    // Long hexadecimal runs (machine or device identifiers, digests): hashes of 16 to 32 digits are kept.
    let mut clean = String::with_capacity(result.len());
    let mut run = String::new();
    for c in result.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_hexdigit() {
            run.push(c);
            continue;
        }
        if run.len() > MAX_KEPT_HEX && run.chars().any(|c| c.is_ascii_alphabetic()) {
            clean.push_str("<id>");
        } else {
            clean.push_str(&run);
        }
        run.clear();
        clean.push(c);
    }
    clean.pop();
    clean
}

/// A `scuba.toml` for [`sanitize`]: its writer spells the backslash a text starts with, and the colon of a drive
/// alone, as numbers, which would hide a folder from what looks for it.
pub fn plain_toml(text: &str) -> String {
    text.replace("\\u005C", "\\\\").replace("\\u003A", ":")
}

fn replace_ignore_case(text: &str, what: &str, with: &str) -> String {
    let (lt, lw) = (text.to_lowercase(), what.to_lowercase());
    if lt.len() != text.len() || lw.is_empty() {
        return text.replace(what, with);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(at) = lt[i..].find(&lw) {
        out.push_str(&text[i..i + at]);
        out.push_str(with);
        i += at + lw.len();
    }
    out.push_str(&text[i..]);
    out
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
        let log = "2026-12-13T17:00:05.000000Z  INFO scuba_gpu::host: 23.6 fps, 42.3 ms/frame; driver 32.0.21025.1000\n\
exit 0xC0000005 in amd-preload-v1\\logs\\20261213-170000-runtime.log SCUBA_DSTORAGE_STAGING_MB=256 token count 3\n";
        assert_eq!(personal(log), log);
    }

    #[test]
    fn should_hide_what_gives_access_in_any_address() {
        // "~" is removed at run time: the source holds no text that looks like a real secret.
        let un = |s: &str| s.replace('~', "");
        for (text, clean) in [
            ("https://discord~.com/api/webhooks/123456/AbCdEf-ghij", "https://discord.com/api/webhooks/<key>"),
            ("see https://hooks.example.com/services/T0123ABCD/B0123ABCD/AbCdEfGhIjKlMnOpQrStUvWx now", "see https://hooks.example.com/services/<key> now"),
            ("https://api.example.org/bot1234567890:AAH~dqTcvCH1vGWJxfSeofSAs0K5PALDsaw/send", "https://api.example.org/<key>"),
            ("https://user:pa55word@example.com/x", "https://<key>/x"),
            ("https://pepe@~example.com/x", "https://<key>/x"),
            ("https://example.com/a/user:pa55word@/x", "https://example.com/a/<key>"),
            ("https://example.com/file?sig=abc&expires=99", "https://example.com/file?sig=<key>&expires=<key>"),
            ("https://example.com/cb#access_token=AbCdEf&state=1", "https://example.com/cb#access_token=<key>&state=<key>"),
            ("url=example.com/api/webhooks/123456/AbCdEf", "url=example.com/api/webhooks/<key>"),
            ("HTTPS://EXAMPLE.COM/API/WEBHOOKS/123456/ABCDEF", "HTTPS://EXAMPLE.COM/API/WEBHOOKS/<key>"),
            // Signs before an address stay; what follows a key in the same word goes with it.
            ("[discord~.com/api/webhooks/123456/AbCdEf-ghij]", "[discord.com/api/webhooks/<key>"),
            ("@discord~.com/api/webhooks/123456/AbCdEf", "@discord.com/api/webhooks/<key>"),
            ("**discord~.com/api/webhooks/123456/AbCdEf**", "**discord.com/api/webhooks/<key>"),
            ("<https://discord~.com/api/webhooks/123456/AbCdEf>", "<https://discord.com/api/webhooks/<key>"),
            ("`https://discord~.com/api/webhooks/123456/AbCdEf`", "`https://discord.com/api/webhooks/<key>"),
            ("https://discord~.com/api/webhooks/123456/AbCdEf&x=1", "https://discord.com/api/webhooks/<key>"),
            ("a https://discord~.com/api/webhooks/123456/AbCdEf b https://discord~.com/api/webhooks/654321/ZyXwVu", "a https://discord.com/api/webhooks/<key> b https://discord.com/api/webhooks/<key>"),
            ("/discord~.com/api/webhooks/123456/AbCdEf", "/discord.com/api/webhooks/<key>"),
            // Any scheme (RFC 3986), none, `//`, a path before the host, or a host before a scheme.
            ("s3://bucket/123456/AbCdEf", "s3://bucket/<key>"),
            ("x1://host/123456/AbCdEf", "x1://host/<key>"),
            ("src=//discord~.com/api/webhooks/123456/AbCdEf", "src=//discord.com/api/webhooks/<key>"),
            ("a=_:///discord~.com/api/webhooks/123456/AbCdEf", "a=_:///discord.com/api/webhooks/<key>"),
            ("https:/discord~.com/api/webhooks/123456/AbCdEf", "https:/discord.com/api/webhooks/<key>"),
            ("x/discord~.com/api/webhooks/123456/AbCdEf", "x/discord.com/api/webhooks/<key>"),
            ("discord~.com/api/webhooks/123456/AbCdEf?u=https://example.com/x", "discord.com/api/webhooks/<key>"),
            ("https://example.com/?1234#AbCdEf", "https://example.com/?<key>"),
            ("https://example.com/x?123456789=1", "https://example.com/x?<key>"),
            // Ids with a dot, and a file name made of a key.
            ("https://discord~.com/api/webhooks/1234.5678/AbCdEf", "https://discord.com/api/webhooks/<key>"),
            ("https://example.com/t/abc.1234/x", "https://example.com/t/<key>"),
            ("https://example.com/f/123456789.json", "https://example.com/f/<key>"),
            ("https://example.com/f/AbCdEfGhIjKlMnOpQrStUv1234.zip", "https://example.com/f/<key>"),
            ("https://example.com/f/x.logAbCdEfGhIjKlMnOpQrStUv", "https://example.com/f/<key>"),
            // A named value right after an address is still hidden.
            ("see https://example.com/1234/token: AbCdEf", "see https://example.com/<key> <key>"),
            // After a piece that names a hook, all of the word goes, whatever its shape.
            ("https://discord~.com/api/webhooks/123/AbCdEf", "https://discord.com/api/webhooks/<key>"),
            ("https://discord~.com/api/webhooks/12.34/AbCdEf", "https://discord.com/api/webhooks/<key>"),
            ("https://discord~.com/api/webhooks/x/hunter2pass", "https://discord.com/api/webhooks/<key>"),
            ("<https://discord~.com/api/webhooks/AbCdEfGhIjKlMnOpQrStUvWxYz>", "<https://discord.com/api/webhooks/<key>"),
            ("https://example.com/hooks/abc/def?x=1#y", "https://example.com/hooks/<key>"),
            ("https://discord~.com/api/webhooks/?x#y", "https://discord.com/api/webhooks/<key>"),
            // A long key with a sign the word keeps after it.
            ("see <https://example.com/reset/AbCdEfGhIjKlMnOpQrStUvWx> now", "see <https://example.com/reset/<key> now"),
            ("[https://example.com/reset/AbCdEfGhIjKlMnOpQrStUvWx]", "[https://example.com/reset/<key>"),
            ("**https://example.com/reset/AbCdEfGhIjKlMnOpQrStUvWx**", "**https://example.com/reset/<key>"),
            // An address in the query, with or without `=`, as in the path; a name with a key goes whole.
            ("https://example.com/r?https://example.org/k/AbCdEfGhIjKlMnOpQrStUvWxYz", "https://example.com/r?<key>"),
            ("https://example.com/r?https://example.org/hooks/abc", "https://example.com/r?https://example.org/hooks/<key>"),
            ("https://example.com/#https://discord~.com/api/webhooks/AbCdEf", "https://example.com/#https://discord.com/api/webhooks/<key>"),
            ("https://example.com/?a=discord~.com/api/webhooks/123/AbCdEf?b#c", "https://example.com/?a=<key>"),
            // A value that takes the next name with it does not leave that name's value.
            ("Bearer x-Bearer AbCdEf", "Bearer <key> <key>"),
            ("discord~.com/api/webhooks/Bearer x-Bearer AbCdEf", "discord.com/api/webhooks/<key> <key> <key>"),
        ] {
            assert_eq!(personal(&un(text)), un(clean));
        }
        // The launcher's own addresses and what a log says stay as they are.
        let manifest = |channel: &str| format!("{}{channel}.json", crate::update::BASE);
        let own = [
            crate::update::RELEASES.to_string(),
            format!("{}v1.1.0/Scuba-Private-v1.1.0.zip", crate::update::RELEASES),
            format!("{}v1.10.12/Scuba-Private-v1.10.12.zip", crate::update::RELEASES),
            manifest("stable"),
            manifest("experimental") + ".sig",
            crate::nvfiles::SDK_PAGE.to_string(),
        ];
        for kept in own.iter().map(String::as_str).chain([
            "https://example.com/drivers/566.36/setup.exe",
            "https://example.com/files/report-2026.pdf",
            "https://example.com/docs/webhooks/",
            "shader-replace/191ecaed66eea3b1.compute.dxil",
            "movies:/studio_logo.bk2",
            "D:/games/x.log",
            "versions/v1.1Beta/scuba-engine.exe",
            "logs/20261213-runtime.log",
            "D3D12/D3D12Core.dll",
            "42.3 ms/frame;",
            "scuba_gpu::host: x",
        ]) {
            // An owner with letters and digits (`scuba0620`) reads like a key: hidden too, on the safe side.
            let owner_hidden = kept.starts_with("https://github.com/") && personal(kept) == "https://github.com/<key>";
            assert!(owner_hidden || personal(kept) == kept, "{kept}: {}", personal(kept));
        }
        // Component names include a long mixed-case segment. Keep treating it
        // as a potential secret, even on our own release URLs.
        let prefix = format!("{}v1.2.0/", crate::update::RELEASES);
        for name in ["Scuba-Private-Launcher.exe", "Scuba-Private-Engine-1.2.0.zip"] {
            assert!([format!("{prefix}<key>"), "https://github.com/<key>".to_string()].contains(&personal(&format!("{prefix}{name}"))));
        }
    }
}
