//! Small HTTPS helper built on WinHTTP, used to fetch extension packages and
//! to talk to the Assistant's AI endpoint.
//!
//! WinHTTP sessions are reused instead of opening a new client per request.
//! WinHTTP keeps its own pool of open TCP/TLS connections per session (and
//! the pool is tied to the thread that uses it), so the Assistant uses one
//! dedicated session from its persistent worker thread, while downloads and
//! suggestions use a separate general session.

use std::ffi::c_void;
use std::sync::OnceLock;

use url::Url;
use windows::core::{PCWSTR, w};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

/// Owns a WinHTTP handle and closes it when dropped.
struct WinHandle(*mut c_void);

// Session handles are stored in process-wide OnceLocks; the Assistant only
// uses its session from its dedicated worker thread.
unsafe impl Send for WinHandle {}
unsafe impl Sync for WinHandle {}

impl Drop for WinHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Raw HTTP response returned by [`post_stream`].
pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

/// Return the reusable WinHTTP session. The Assistant has its own session so
/// its persistent worker thread always reuses the same TCP/TLS connection,
/// even if suggestions or downloads use the general session on other threads.
fn session(assistant: bool) -> Result<*mut c_void, String> {
    static AI_SESSION: OnceLock<WinHandle> = OnceLock::new();
    static GENERAL_SESSION: OnceLock<WinHandle> = OnceLock::new();
    let slot = if assistant { &AI_SESSION } else { &GENERAL_SESSION };
    if let Some(handle) = slot.get() {
        return Ok(handle.0);
    }
    let raw = unsafe {
        WinHttpOpen(
            w!("Nucleo/0.7 (Windows)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        )
    };
    if raw.is_null() {
        return Err("Could not start WinHTTP.".to_string());
    }
    let _ = unsafe { WinHttpSetTimeouts(raw, 10_000, 10_000, 20_000, 60_000) };
    // If another thread created this session first, the rejected WinHandle is
    // dropped and closes our duplicate handle.
    let _ = slot.set(WinHandle(raw));
    slot.get()
        .map(|handle| handle.0)
        .ok_or_else(|| "Could not start WinHTTP.".to_string())
}

fn execute(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&[u8]>,
    max_bytes: usize,
    require_success: bool,
    assistant_session: bool,
    mut on_chunk: Option<&mut dyn FnMut(&[u8]) -> Result<(), String>>,
) -> Result<Response, String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Only web links can be downloaded.".to_string());
    }
    let host = parsed.host_str().ok_or("The link has no host.")?;
    let port = parsed
        .port_or_known_default()
        .unwrap_or(if parsed.scheme() == "https" { 443 } else { 80 });
    let secure = parsed.scheme() == "https";
    let mut target = parsed.path().to_string();
    if target.is_empty() {
        target.push('/');
    }
    if let Some(query) = parsed.query() {
        target.push('?');
        target.push_str(query);
    }

    let mut header_text = String::new();
    for (name, value) in headers {
        if name.contains(['\r', '\n', ':']) || value.contains(['\r', '\n']) {
            return Err("Invalid request header.".to_string());
        }
        header_text.push_str(name);
        header_text.push_str(": ");
        header_text.push_str(value);
        header_text.push_str("\r\n");
    }
    let header_wide: Vec<u16> = header_text.encode_utf16().collect();

    let method_wide = wide(method);
    let session = session(assistant_session)?;
    let host_w = wide(host);
    unsafe {
        // WinHTTP docs recommend a fresh connection handle per request; the
        // session handle owns the pool of reusable TCP/TLS connections.
        let connect = WinHandle(WinHttpConnect(
            session,
            PCWSTR(host_w.as_ptr()),
            port,
            0,
        ));
        if connect.0.is_null() {
            return Err(format!("Could not connect to {host}."));
        }
        let target_w = wide(&target);
        let flags = WINHTTP_OPEN_REQUEST_FLAGS(if secure { WINHTTP_FLAG_SECURE.0 } else { 0 });
        let request = WinHandle(WinHttpOpenRequest(
            connect.0,
            PCWSTR(method_wide.as_ptr()),
            PCWSTR(target_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return Err("Could not create the request.".to_string());
        }
        // Follow redirects (Edge Add-ons answers with a 302 to its CDN).
        let redirect = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect),
        );
        let header_slice = if header_wide.is_empty() {
            None
        } else {
            Some(header_wide.as_slice())
        };
        let (body_ptr, body_len) = match body {
            Some(bytes) => (Some(bytes.as_ptr() as *const c_void), bytes.len() as u32),
            None => (None, 0),
        };
        WinHttpSendRequest(request.0, header_slice, body_ptr, body_len, body_len, 0)
            .map_err(|error| format!("Download failed: {}", error.message()))?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())
            .map_err(|error| format!("Download failed: {}", error.message()))?;

        let mut status = 0u32;
        let mut status_len = std::mem::size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut c_void),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|error| format!("Could not read the download status: {}", error.message()))?;

        let success = (200..300).contains(&status);
        let streaming = success && on_chunk.is_some();
        let mut data = Vec::new();
        let mut total = 0usize;
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut available)
                .map_err(|error| format!("Download interrupted: {}", error.message()))?;
            if available == 0 {
                break;
            }
            let take = available.min(64 * 1024);
            if total + take as usize > max_bytes {
                return Err("The download is too large.".to_string());
            }
            let mut buffer = vec![0u8; take as usize];
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr() as *mut c_void,
                take,
                &mut read,
            )
            .map_err(|error| format!("Download interrupted: {}", error.message()))?;
            if read == 0 {
                break;
            }
            buffer.truncate(read as usize);
            total += read as usize;
            if streaming {
                if let Some(callback) = on_chunk.as_mut() {
                    callback(&buffer)?;
                }
            } else {
                data.extend_from_slice(&buffer);
            }
        }
        if require_success && !success {
            return Err(format!("The server answered with status {status}."));
        }
        Ok(Response {
            status: status as u16,
            body: data,
        })
    }
}

/// Download an HTTPS URL. Follows redirects (WinHTTP default policy) and
/// refuses responses larger than `max_bytes`.
pub fn get(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    execute("GET", url, &[], None, max_bytes, true, false, None).map(|response| response.body)
}

fn validate_ai_url(url: &str) -> Result<(), String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    if parsed.scheme() == "http" {
        let host = parsed.host_str().unwrap_or_default();
        if !matches!(host, "127.0.0.1" | "localhost" | "::1" | "[::1]") {
            return Err("The AI endpoint must use HTTPS.".to_string());
        }
    } else if parsed.scheme() != "https" {
        return Err("The AI endpoint must use HTTPS.".to_string());
    }
    Ok(())
}

/// POST a JSON body and deliver the response bytes to `on_chunk` as they
/// arrive (used for Server-Sent Events streaming). Non-2xx responses are read
/// in full and returned so the caller can parse the API error message.
pub fn post_stream<F>(
    url: &str,
    headers: &[(&str, &str)],
    body: &str,
    max_bytes: usize,
    mut on_chunk: F,
) -> Result<Response, String>
where
    F: FnMut(&[u8]) -> Result<(), String>,
{
    validate_ai_url(url)?;
    execute(
        "POST",
        url,
        headers,
        Some(body.as_bytes()),
        max_bytes,
        false,
        true,
        Some(&mut on_chunk),
    )
}


