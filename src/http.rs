//! Small HTTPS download helper built on WinHTTP, used to fetch extension
//! packages from the Chrome Web Store and Microsoft Edge Add-ons.

use std::ffi::c_void;

use url::Url;
use windows::core::{PCWSTR, w};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

struct Handle(*mut c_void);

impl Drop for Handle {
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

/// Download an HTTPS URL. Follows redirects (WinHTTP default policy) and
/// refuses responses larger than `max_bytes`.
pub fn get(url: &str, max_bytes: usize) -> Result<Vec<u8>, String> {
    let parsed = Url::parse(url).map_err(|error| error.to_string())?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Only web links can be downloaded.".to_string());
    }
    let host = parsed.host_str().ok_or("The link has no host.")?;
    let port = parsed.port_or_known_default().unwrap_or(443);
    let secure = parsed.scheme() == "https";
    let mut target = parsed.path().to_string();
    if target.is_empty() {
        target.push('/');
    }
    if let Some(query) = parsed.query() {
        target.push('?');
        target.push_str(query);
    }

    unsafe {
        let session = Handle(WinHttpOpen(
            w!("Nucleo/0.5 (Windows)"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return Err("Could not start WinHTTP.".to_string());
        }
        let _ = WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000);
        let host_w = wide(host);
        let connect = Handle(WinHttpConnect(
            session.0,
            PCWSTR(host_w.as_ptr()),
            port,
            0,
        ));
        if connect.0.is_null() {
            return Err(format!("Could not connect to {host}."));
        }
        let target_w = wide(&target);
        let flags = WINHTTP_OPEN_REQUEST_FLAGS(if secure { WINHTTP_FLAG_SECURE.0 } else { 0 });
        let request = Handle(WinHttpOpenRequest(
            connect.0,
            w!("GET"),
            PCWSTR(target_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ));
        if request.0.is_null() {
            return Err("Could not create the download request.".to_string());
        }
        // Follow redirects (Edge Add-ons answers with a 302 to its CDN).
        let redirect = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS.to_le_bytes();
        let _ = WinHttpSetOption(
            Some(request.0),
            WINHTTP_OPTION_REDIRECT_POLICY,
            Some(&redirect),
        );
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)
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
        if !(200..300).contains(&status) {
            return Err(format!("The server answered with status {status}."));
        }

        let mut data = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut available)
                .map_err(|error| format!("Download interrupted: {}", error.message()))?;
            if available == 0 {
                break;
            }
            let take = available.min(64 * 1024);
            let start = data.len();
            if start + take as usize > max_bytes {
                return Err("The download is too large.".to_string());
            }
            data.resize(start + take as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                data[start..].as_mut_ptr() as *mut c_void,
                take,
                &mut read,
            )
            .map_err(|error| format!("Download interrupted: {}", error.message()))?;
            data.truncate(start + read as usize);
            if read == 0 {
                break;
            }
        }
        Ok(data)
    }
}
