//! The page's files: what a request of the page is answered with.

use std::path::{Path, PathBuf};

/// The page's address. Nothing on the network answers it: each request is answered here.
pub const ROOT: &str = "https://phone.7th.invalid/";

/// The most a file of the page weighs.
const MOST: u64 = 32 << 20;

fn kind(path: &str) -> Option<&'static str> {
    Some(match path.rsplit_once('.')?.1 {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "woff2" => "font/woff2",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        _ => return None,
    })
}

/// The file an address asks for, inside the page's folder; `None`: refused.
pub fn asked(address: &str) -> Option<(PathBuf, &'static str)> {
    let path = address.strip_prefix(ROOT)?;
    let path = path.split(['?', '#']).next()?;
    let path = if path.is_empty() { "index.html" } else { path };
    let plain = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    if !path.split('/').all(plain) {
        return None;
    }
    Some((path.split('/').collect(), kind(path)?))
}

/// The bytes and the type of what is asked for.
pub fn read(folder: &Path, method: &str, address: &str) -> Option<(Vec<u8>, &'static str)> {
    let (file, kind) = asked(address).filter(|_| method == "GET")?;
    let file = folder.join(file);
    let meta = std::fs::metadata(&file).ok()?;
    if !meta.is_file() || meta.len() > MOST {
        return None;
    }
    Some((std::fs::read(file).ok()?, kind))
}

/// The page runs its own scripts only, and connects to nothing.
pub fn headers(kind: &str) -> String {
    format!(
        "Content-Type: {kind}\r\nContent-Security-Policy: default-src 'none'; script-src 'self'; \
         style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; media-src 'self' data: blob:; \
         connect-src 'self'; base-uri 'none'; object-src 'none'; frame-src 'none'; form-action 'none'\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pages_own_files_are_given() {
        let of = |a: &str| asked(&format!("{ROOT}{a}")).map(|(p, k)| (p.to_string_lossy().replace('\\', "/"), k));
        assert_eq!(of("").unwrap().0, "index.html");
        assert_eq!(of("index.html?x=1#/apps/messages").unwrap().0, "index.html");
        assert_eq!(of("assets/sky-main-B1_x.js").unwrap(), ("assets/sky-main-B1_x.js".into(), "text/javascript; charset=utf-8"));
        for no in ["../secret.json", "assets/../../a.js", "a//b.js", "/a.js", "C:/a.js", "a\\b.js", "%2e%2e/a.js", ".hidden.js", "a.exe", "a", "é.js"] {
            assert_eq!(of(no), None, "{no}");
        }
        for no in ["https://example.org/index.html", "file:///C:/index.html", "https://phone.7th.invalid.example.org/a.js"] {
            assert_eq!(asked(no), None, "{no}");
        }
        assert_eq!(read(Path::new("."), "POST", ROOT), None);
        assert_eq!(read(Path::new("no-such-folder"), "GET", ROOT), None);
    }
}
