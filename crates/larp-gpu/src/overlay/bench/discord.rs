//! The direct Discord send of a run (`docs/benchmark.md`, section 8): one
//! HTTPS `POST` through WinHTTP, which brings Windows' own TLS and proxy
//! settings. The webhook address is a secret: it is read from
//! `benchmarks/webhook.txt`, never logged, never part of an error.

use std::ffi::c_void;
use std::path::Path;

use larp_bench::send::PostError;
use windows_sys::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetTimeouts,
};

/// The file under `benchmarks/` that holds the address on the owner's PC.
const WEBHOOK_FILE: &str = "webhook.txt";
/// The only hosts a webhook may live on.
const HOSTS: [&str; 4] = ["discord.com", "discordapp.com", "ptb.discord.com", "canary.discord.com"];
const CONNECT_MS: i32 = 10_000;
const TRANSFER_MS: i32 = 30_000;

/// A webhook address, split; `Debug` is left out so it cannot reach a log.
#[derive(Clone, PartialEq)]
pub(super) struct Webhook {
    host: String,
    path: String,
}

impl Webhook {
    /// `https://<discord host>/api/webhooks/<id>/<token>`, nothing else.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let rest = text.trim().trim_start_matches('\u{feff}').strip_prefix("https://")?;
        let (host, path) = rest.split_at(rest.find('/')?);
        let clean = path.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_'));
        let ids = path.strip_prefix("/api/webhooks/")?;
        (HOSTS.contains(&host) && clean && ids.split('/').filter(|s| !s.is_empty()).count() == 2)
            .then(|| Self { host: host.to_owned(), path: path.to_owned() })
    }

    /// The address saved on this PC, if there is one.
    pub(super) fn of_install(root: &Path) -> Option<Self> {
        Self::parse(&std::fs::read_to_string(root.join("benchmarks").join(WEBHOOK_FILE)).ok()?)
    }
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self, PostError> {
        if raw.is_null() { Err(PostError::Unreachable) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: a live WinHTTP handle this value owns, closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Posts a multipart body to the webhook; `Ok` on any 2xx.
pub(super) fn post(webhook: &Webhook, boundary: &str, body: &[u8]) -> Result<(), PostError> {
    let check = |ok: i32| if ok != 0 { Ok(()) } else { Err(PostError::Unreachable) };
    let len = u32::try_from(body.len()).map_err(|_| PostError::Unreachable)?;
    let (agent, host, verb, path) = (wide("7th"), wide(&webhook.host), wide("POST"), wide(&webhook.path));
    let headers = wide(&format!("Content-Type: multipart/form-data; boundary={boundary}\r\n"));
    let null = std::ptr::null();
    // SAFETY: every string is a live NUL-terminated buffer, null where the
    // API allows it; each handle is checked before use and outlives its
    // children (locals drop in reverse order); the body outlives the call.
    unsafe {
        let session = Handle::new(WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null, null, 0))?;
        check(WinHttpSetTimeouts(session.0, CONNECT_MS, CONNECT_MS, TRANSFER_MS, TRANSFER_MS))?;
        let connection = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            verb.as_ptr(),
            path.as_ptr(),
            null,
            null,
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        check(WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, body.as_ptr().cast(), len, len, 0))?;
        check(WinHttpReceiveResponse(request.0, std::ptr::null_mut()))?;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        check(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null,
            (&raw mut status).cast(),
            &mut size,
            std::ptr::null_mut(),
        ))?;
        match status {
            200..=299 => Ok(()),
            other => Err(PostError::Status(other.min(u32::from(u16::MAX)) as u16)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_discord_webhook_address_is_taken() {
        let w = Webhook::parse(" https://discord.com/api/webhooks/123/ab-C_d\r\n").unwrap();
        assert_eq!((w.host.as_str(), w.path.as_str()), ("discord.com", "/api/webhooks/123/ab-C_d"));
        for bad in [
            "",
            "http://discord.com/api/webhooks/1/a",
            "https://discord.com.example.org/api/webhooks/1/a",
            "https://user@discord.com/api/webhooks/1/a",
            "https://discord.com/api/webhooks/1",
            "https://discord.com/api/webhooks/1/a?wait=true",
            "https://discord.com/api/webhooks/1/a\r\nX: y",
            "https://discord.com",
        ] {
            assert!(Webhook::parse(bad).is_none(), "{bad:?}");
        }
        assert!(Webhook::of_install(Path::new("Z:/nulle/part")).is_none());
    }
}
