//! Native ad and tracker blocker.
//!
//! On Windows, Núcleo hooks WebView2's `WebResourceRequested` event and answers
//! requests to known ad/tracker domains with an empty 403 response before they
//! leave the browser. A small cosmetic stylesheet hides common ad containers
//! that are served from first-party domains. No external program is needed.

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use url::Url;

/// Cosmetic filter injected in the main frame of every page.
pub const COSMETIC_CSS: &str = "\
.adsbygoogle,\
ins.adsbygoogle,\
iframe[src*=\"doubleclick.net\"],\
iframe[src*=\"googlesyndication.com\"],\
iframe[src*=\"amazon-adsystem.com\"],\
iframe[src*=\"adnxs.com\"],\
iframe[src*=\"criteo\"],\
iframe[id^=\"google_ads_iframe\"],\
iframe[name^=\"google_ads_iframe\"],\
div[id^=\"google_ads_iframe\"],\
div[id^=\"div-gpt-ad\"],\
div[data-ad-slot],\
div[data-ad-client],\
div[class*=\"advertisement\"],\
div[id*=\"advertisement\"],\
div[class*=\"ad-banner\"],\
div[class*=\"ads-container\"],\
div[class*=\"ads-wrapper\"],\
div[id*=\"banner-ad\"],\
div[class*=\"sponsored-ad\"],\
aside[class*=\"ad-\"],\
section[class*=\"advertisement\"]\
{display:none !important;}";

/// Script injected at document start in the main frame. The style element
/// hides matching nodes as soon as the parser creates them.
pub fn cosmetic_script() -> String {
    format!(
        r#"(function () {{
  try {{
    if (window.top !== window) return;
    var css = `{css}`;
    function inject() {{
      if (!document.documentElement || document.getElementById('nucleo-adblock-style')) return;
      var style = document.createElement('style');
      style.id = 'nucleo-adblock-style';
      style.textContent = css;
      (document.head || document.documentElement).appendChild(style);
    }}
    inject();
    document.addEventListener('DOMContentLoaded', inject, {{ once: true }});
  }} catch (_) {{}}
}})();
"#,
        css = COSMETIC_CSS
    )
}

/// Well-known ad, tracking and analytics domains. Matching is done on the host
/// and its parent domains, so `ads.example.com` matches `example.com` too.
const BLOCKED_DOMAINS: &[&str] = &[
    // Google advertising and analytics
    "2mdn.net",
    "admob.com",
    "doubleclick.net",
    "google-analytics.com",
    "googleadservices.com",
    "googlesyndication.com",
    "googletagmanager.com",
    "googletagservices.com",
    "googlerankings.com",
    // Amazon / Microsoft advertising
    "amazon-adsystem.com",
    "assoc-amazon.com",
    "bat.bing.com",
    "bingads.microsoft.com",
    "clarity.ms",
    // Exchanges, SSPs and DSPs
    "33across.com",
    "adform.net",
    "adformdsp.net",
    "adition.com",
    "adnxs.com",
    "adsrvr.org",
    "adtech.de",
    "adtechus.com",
    "advertising.com",
    "agkn.com",
    "bidswitch.net",
    "casalemedia.com",
    "criteo.com",
    "criteo.net",
    "demdex.net",
    "everesttech.net",
    "exelator.com",
    "exponential.com",
    "flashtalking.com",
    "gumgum.com",
    "indexww.com",
    "inmobi.com",
    "innovid.com",
    "krxd.net",
    "magnite.com",
    "mathtag.com",
    "mediaplex.com",
    "moatads.com",
    "omtrdc.net",
    "openx.com",
    "openx.net",
    "pubmatic.com",
    "rlcdn.com",
    "rubiconproject.com",
    "serving-sys.com",
    "sharethrough.com",
    "smartadserver.com",
    "spotx.tv",
    "spotxchange.com",
    "springserve.com",
    "stickyadstv.com",
    "tapad.com",
    "teads.tv",
    "tremorhub.com",
    "tribalfusion.com",
    "turn.com",
    "yieldlab.net",
    "yieldmo.com",
    // Native ads and recommendation widgets
    "adblade.com",
    "content.ad",
    "mgid.com",
    "nativo.com",
    "nativo.net",
    "outbrain.com",
    "outbrainimg.com",
    "plista.com",
    "revcontent.com",
    "taboola.com",
    "zemanta.com",
    "zergnet.com",
    // Pop-ups, push and adult ad networks
    "adcash.com",
    "admaven.com",
    "ad-maven.com",
    "adskeeper.com",
    "adskeeper.co.uk",
    "adsterra.com",
    "adxpansion.com",
    "clickadu.com",
    "clickaine.com",
    "clicksor.com",
    "ero-advertising.com",
    "exoclick.com",
    "hilltopads.net",
    "juicyads.com",
    "onclickads.net",
    "popads.net",
    "popcash.net",
    "popmyads.com",
    "propellerads.com",
    "revenuehits.com",
    "trafficjunky.com",
    "trafficstars.com",
    // Analytics, heatmaps and session recording
    "amplitude.com",
    "bugsnag.com",
    "chartbeat.com",
    "chartbeat.net",
    "crazyegg.com",
    "fullstory.com",
    "heap.io",
    "heapanalytics.com",
    "hotjar.com",
    "hotjar.io",
    "inspectlet.com",
    "kissmetrics.com",
    "luckyorange.com",
    "mixpanel.com",
    "mouseflow.com",
    "newrelic.com",
    "nr-data.net",
    "optimizely.com",
    "parsely.com",
    "quantcount.com",
    "quantserve.com",
    "scorecardresearch.com",
    "segment.com",
    "segment.io",
    "sessioncam.com",
    "sharethis.com",
    "smartlook.com",
    "visualwebsiteoptimizer.com",
    "vwo.com",
    // Verification, identity and other trackers
    "2o7.net",
    "adloox.com",
    "admob.com",
    "admantx.com",
    "adsafeprotected.com",
    "an.facebook.com",
    "an.yandex.ru",
    "atdmt.com",
    "bluekai.com",
    "confiant-integrations.net",
    "crwdcntrl.net",
    "doubleverify.com",
    "geoedge.be",
    "grapeshot.co.uk",
    "iasds01.com",
    "integralads.com",
    "izooto.com",
    "ligatus.com",
    "liveramp.com",
    "mc.yandex.ru",
    "mediashakers.com",
    "meetrics.net",
    "top-fwz1.mail.ru",
    // Mobile / misc
    "adnium.com",
    "adroll.com",
    "addthis.com",
];

/// Subdomains that almost always serve ads or tracking code, even when the
/// registrable domain itself is not on the list.
const AD_SUBDOMAINS: &[&str] = &[
    "ads",
    "adserver",
    "adservice",
    "adservices",
    "adtrack",
    "adtracking",
    "advertising",
    "analytics",
    "banner",
    "banners",
    "metrics",
    "pixel",
    "pixels",
    "popads",
    "popunder",
    "telemetry",
    "tracker",
    "tracking",
];

fn blocked_set() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| BLOCKED_DOMAINS.iter().copied().collect())
}

fn host_is_blocked(raw_host: &str) -> bool {
    let host = raw_host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || host.parse::<std::net::IpAddr>().is_ok() {
        return false;
    }
    let set = blocked_set();

    // Match the host itself and every parent domain.
    let mut suffix = host.as_str();
    loop {
        if set.contains(suffix) {
            return true;
        }
        match suffix.find('.') {
            Some(index) => suffix = &suffix[index + 1..],
            None => break,
        }
    }

    // Heuristic: an ad-like subdomain label. Only labels left of the
    // registrable domain are considered, so "example.com" is never matched.
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() >= 3 {
        for label in &labels[..labels.len() - 2] {
            if AD_SUBDOMAINS.contains(label) {
                return true;
            }
        }
    }
    false
}

/// Decide whether a request URL should be blocked before it is sent.
pub fn should_block_url(raw_url: &str) -> bool {
    let Ok(url) = Url::parse(raw_url) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    host_is_blocked(host)
}

/// Attach the native blocker to a WebView2 instance. Every blocked request
/// increments `blocked`, which the menu shows as a live counter.
#[cfg(target_os = "windows")]
pub fn attach(webview: &wry::WebView, blocked: Arc<AtomicU64>) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
        ICoreWebView2_2, ICoreWebView2_22,
    };
    use webview2_com::{take_pwstr, WebResourceRequestedEventHandler};
    use windows::core::{Interface, HSTRING, PWSTR};
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    let filter = HSTRING::from("*");
    unsafe {
        // Prefer the newer filter API so iframes and workers are covered too.
        match raw.cast::<ICoreWebView2_22>() {
            Ok(webview_22) => webview_22
                .AddWebResourceRequestedFilterWithRequestSourceKinds(
                    &filter,
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
                )
                .map_err(|error| error.to_string())?,
            Err(_) => raw
                .AddWebResourceRequestedFilter(&filter, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
                .map_err(|error| error.to_string())?,
        }

        let environment = raw
            .cast::<ICoreWebView2_2>()
            .and_then(|webview| webview.Environment())
            .map_err(|error| error.to_string())?;

        let mut token: i64 = 0;
        raw.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else {
                    return Ok(());
                };
                let request = args.Request()?;
                let mut uri = PWSTR::null();
                request.Uri(&mut uri)?;
                let uri = take_pwstr(uri);
                if !should_block_url(&uri) {
                    return Ok(());
                }
                blocked.fetch_add(1, Ordering::Relaxed);
                let reason = HSTRING::from("Blocked");
                let headers = HSTRING::from("Content-Type: text/plain");
                let response =
                    environment.CreateWebResourceResponse(None, 403, &reason, &headers)?;
                args.SetResponse(&response)?;
                Ok(())
            })),
            &mut token,
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_known_ad_domains_and_subdomains() {
        assert!(should_block_url("https://doubleclick.net/ads.js"));
        assert!(should_block_url("https://securepubads.g.doubleclick.net/tag/js/gpt.js"));
        assert!(should_block_url("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js"));
        assert!(should_block_url("https://www.google-analytics.com/analytics.js"));
        assert!(should_block_url("https://www.googletagmanager.com/gtm.js?id=GTM-123"));
        assert!(should_block_url("https://cdn.taboola.com/libtrc/loader.js"));
        assert!(should_block_url("https://static.criteo.net/js/ld/ld.js"));
        assert!(should_block_url("http://ads.example.com/banner.png"));
        assert!(should_block_url("https://analytics.example.org/collect"));
        assert!(should_block_url("https://TRACKING.Example.com/pixel.gif"));
    }

    #[test]
    fn never_blocks_regular_sites_or_local_pages() {
        assert!(!should_block_url("https://www.google.com/search?q=nucleo"));
        assert!(!should_block_url("https://duckduckgo.com/?q=nucleo"));
        assert!(!should_block_url("https://github.com/lorlemm10/nucleo"));
        assert!(!should_block_url("https://www.youtube.com/watch?v=abc"));
        assert!(!should_block_url("https://mail.google.com/mail/u/0/"));
        assert!(!should_block_url("https://web.whatsapp.com/"));
        assert!(!should_block_url("https://en.wikipedia.org/wiki/Rust"));
        assert!(!should_block_url("https://example.com/ads/banner.js"));
        assert!(!should_block_url("http://nucleo.start/index.html"));
        assert!(!should_block_url("http://127.0.0.1:8080/ads/"));
        assert!(!should_block_url("javascript:alert(1)"));
        assert!(!should_block_url("not a url"));
    }

    #[test]
    fn cosmetic_script_and_css_are_present() {
        let script = cosmetic_script();
        assert!(COSMETIC_CSS.contains("adsbygoogle"));
        assert!(script.contains("nucleo-adblock-style"));
        assert!(script.contains("adsbygoogle"));
    }
}
