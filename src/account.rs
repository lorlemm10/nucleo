//! Google account linking: the browser shares its WebView2 profile with
//! Google sign-in, so the Google session lives in Núcleo's own profile.

use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2, ICoreWebView2_2};
use webview2_com::{GetCookiesCompletedHandler, take_pwstr};
use windows::core::{HSTRING, Interface, PWSTR};

/// Cookie names Google uses for a signed-in session.
const AUTH_COOKIES: [&str; 9] = [
    "SID",
    "HSID",
    "SSID",
    "APISID",
    "SAPISID",
    "__Secure-1PSID",
    "__Secure-3PSID",
    "__Secure-1PAPISID",
    "__Secure-3PAPISID",
];

fn cookie_manager(raw: &ICoreWebView2) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2CookieManager> {
    unsafe {
        raw.cast::<ICoreWebView2_2>()
            .and_then(|webview| webview.CookieManager())
            .ok()
    }
}

fn cookies_for(raw: &ICoreWebView2, uri: &str) -> Vec<(String, String, String)> {
    let Some(manager) = cookie_manager(raw) else {
        return Vec::new();
    };
    let list_out = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let list_in = list_out.clone();
    let uri = HSTRING::from(uri);
    let result = GetCookiesCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe { manager.GetCookies(&uri, &handler).map_err(Into::into) }),
        Box::new(move |status, list| {
            status?;
            if let Some(list) = list {
                let mut count = 0u32;
                unsafe { list.Count(&mut count)? };
                for index in 0..count {
                    let cookie = unsafe { list.GetValueAtIndex(index)? };
                    let mut name = PWSTR::null();
                    let mut domain = PWSTR::null();
                    let mut path = PWSTR::null();
                    unsafe {
                        cookie.Name(&mut name)?;
                        cookie.Domain(&mut domain)?;
                        cookie.Path(&mut path)?;
                    }
                    list_in.borrow_mut().push((
                        take_pwstr(name),
                        take_pwstr(domain),
                        take_pwstr(path),
                    ));
                }
            }
            Ok(())
        }),
    );
    if result.is_err() {
        return Vec::new();
    }
    let borrowed = list_out.borrow();
    borrowed.clone()
}

/// True when the WebView2 profile has a signed-in Google session.
pub fn has_google_session(raw: &ICoreWebView2) -> bool {
    for uri in ["https://accounts.google.com/", "https://www.google.com/"] {
        for (name, _domain, _path) in cookies_for(raw, uri) {
            if AUTH_COOKIES.contains(&name.as_str()) {
                return true;
            }
        }
    }
    false
}

/// Delete Google sign-in cookies from the WebView2 profile. Returns the
/// number of cookies removed.
pub fn clear_google_session(raw: &ICoreWebView2) -> usize {
    let Some(manager) = cookie_manager(raw) else {
        return 0;
    };
    let mut removed = 0usize;
    for uri in [
        "https://accounts.google.com/",
        "https://www.google.com/",
        "https://mail.google.com/",
    ] {
        for (name, domain, path) in cookies_for(raw, uri) {
            let name_w = HSTRING::from(name.as_str());
            let domain_w = HSTRING::from(domain.as_str());
            let path_w = HSTRING::from(path.as_str());
            let ok = unsafe {
                manager
                    .DeleteCookiesWithDomainAndPath(&name_w, &domain_w, &path_w)
                    .is_ok()
            };
            if ok {
                removed += 1;
            } else {
                let uri_w = HSTRING::from(uri);
                if unsafe { manager.DeleteCookies(&name_w, &uri_w).is_ok() } {
                    removed += 1;
                }
            }
        }
    }
    removed
}

/// URL opened by the account panel's sign-in button.
pub const GOOGLE_SIGN_IN_URL: &str =
    "https://accounts.google.com/ServiceLogin?service=mail&continue=https://myaccount.google.com/";
pub const GOOGLE_ACCOUNT_URL: &str = "https://myaccount.google.com/";
