//! Native ad and tracker blocker.
//!
//! On Windows, Núcleo hooks WebView2's `WebResourceRequested` event and answers
//! requests to known ad/tracker domains with an empty 403 response before they
//! leave the browser. A small cosmetic stylesheet hides common ad containers
//! that are served from first-party domains. No external program is needed.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
section[class*=\"advertisement\"],\
yt-mealbar-promo-renderer,\
ytmusic-mealbar-promo-renderer,\
ytmusic-statement-banner-renderer,\
ytd-promoted-sparkles-web-renderer,\
ytd-promoted-video-renderer,\
ytd-display-ad-renderer,\
ytd-ad-slot-renderer,\
ytd-in-feed-ad-layout-renderer,\
ytd-banner-promo-renderer,\
ytd-statement-banner-renderer,\
ytd-companion-slot-renderer,\
ytd-action-companion-ad-renderer,\
ytd-primetime-promo-renderer,\
ytd-merch-shelf-renderer,\
ytd-brand-video-shelf-renderer,\
ytd-brand-video-singleton-renderer,\
ytd-player-legacy-desktop-watch-ads-renderer,\
ytd-engagement-panel-section-list-renderer[target-id=\"engagement-panel-ads\"],\
ytd-rich-item-renderer:has(ytd-ad-slot-renderer),\
ytd-rich-item-renderer:has(ytd-in-feed-ad-layout-renderer),\
#masthead-ad,\
#player-ads,\
.html5-video-player .video-ads,\
.html5-video-player .ytp-ad-module,\
.html5-video-player .ytp-ad-overlay-slot,\
.html5-video-player .ytp-ad-overlay-container,\
.html5-video-player .ytp-ad-image-overlay\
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

/// Script injected at document start on YouTube pages. It removes ad breaks
/// from the player responses (initial page data, fetch and XHR), hides
/// sponsored cards with the cosmetic CSS and skips any in-player ad that
/// still reaches the video element. Other sites return immediately.
pub fn youtube_script() -> &'static str {
    r##"(function () {
  try {
    var host = (location.hostname || '').toLowerCase();
    var onYouTube = host === 'youtube.com' || host === 'youtube-nocookie.com'
      || /(^|\.)youtube\.com$/.test(host) || /(^|\.)youtube-nocookie\.com$/.test(host);
    if (!onYouTube) return;

    var AD_KEYS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
    function stripAds(data) {
      if (!data || typeof data !== 'object') return data;
      try {
        for (var i = 0; i < AD_KEYS.length; i++) {
          if (AD_KEYS[i] in data) {
            try { delete data[AD_KEYS[i]]; } catch (_) {}
          }
        }
      } catch (_) {}
      return data;
    }
    function patchText(text) {
      if (typeof text !== 'string' || text.length < 20) return text;
      if (text.indexOf('adPlacements') === -1 && text.indexOf('playerAds') === -1 && text.indexOf('adSlots') === -1) return text;
      try {
        return JSON.stringify(stripAds(JSON.parse(text)));
      } catch (_) { return text; }
    }

    // Initial page data: YouTube assigns window.ytInitialPlayerResponse inline.
    var initialResponse;
    try {
      Object.defineProperty(window, 'ytInitialPlayerResponse', {
        configurable: true,
        enumerable: true,
        get: function () { return initialResponse; },
        set: function (value) { initialResponse = stripAds(value); }
      });
    } catch (_) {}

    // fetch() responses from the player endpoint.
    try {
      var nativeFetch = window.fetch;
      if (typeof nativeFetch === 'function') {
        window.fetch = function (input, init) {
          var url = '';
          try { url = typeof input === 'string' ? input : (input && input.url) || ''; } catch (_) {}
          var pending = nativeFetch.apply(this, arguments);
          if (url.indexOf('/youtubei/v1/player') === -1) return pending;
          return pending.then(function (response) {
            try {
              if (!response || !response.ok) return response;
              var copy = response.clone();
              return copy.json().then(function (data) {
                var body = JSON.stringify(stripAds(data));
                var headers = new Headers(copy.headers);
                headers.delete('content-length');
                headers.delete('content-encoding');
                if (!headers.has('content-type')) headers.set('content-type', 'application/json');
                return new Response(body, { status: response.status, statusText: response.statusText, headers: headers });
              }).catch(function () { return response; });
            } catch (_) { return response; }
          });
        };
      }
    } catch (_) {}

    // XMLHttpRequest responses from the player endpoint.
    try {
      var proto = XMLHttpRequest.prototype;
      var textProp = Object.getOwnPropertyDescriptor(proto, 'responseText');
      var responseProp = Object.getOwnPropertyDescriptor(proto, 'response');
      var nativeOpen = proto.open;
      proto.open = function (method, url) {
        try { this.__nucleoPlayer = String(url).indexOf('/youtubei/v1/player') !== -1; } catch (_) {}
        return nativeOpen.apply(this, arguments);
      };
      if (textProp && textProp.get) {
        Object.defineProperty(proto, 'responseText', {
          configurable: true,
          get: function () {
            var text = textProp.get.call(this);
            if (!this.__nucleoPlayer || this.readyState !== 4) return text;
            return patchText(text);
          }
        });
      }
      if (responseProp && responseProp.get) {
        Object.defineProperty(proto, 'response', {
          configurable: true,
          get: function () {
            var value = responseProp.get.call(this);
            if (!this.__nucleoPlayer || this.readyState !== 4 || value == null) return value;
            if (typeof value === 'string') return patchText(value);
            if (typeof value === 'object') return stripAds(value);
            return value;
          }
        });
      }
    } catch (_) {}

    // In-player ads that still reach the player: jump to the end and press skip.
    function skipVideoAd() {
      try {
        // Close the "YouTube Premium" upsell dialog if it appears.
        var promo = document.querySelector('yt-mealbar-promo-renderer');
        if (promo) {
          var dismiss = promo.querySelector('#dismiss-button button') || promo.querySelector('#dismiss-button');
          if (dismiss) { try { dismiss.click(); } catch (_) {} }
        }
        var player = document.querySelector('.html5-video-player');
        if (!player) return;
        var showing = player.classList.contains('ad-showing') || player.classList.contains('ad-interrupting');
        if (showing) {
          var video = player.querySelector('video.html5-main-video') || player.querySelector('video');
          if (video) {
            try {
              if (isFinite(video.duration) && video.duration > 0) video.currentTime = video.duration;
            } catch (_) {}
          }
          var buttons = player.querySelectorAll('.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button, .ytp-ad-overlay-close-button, .ytp-ad-overlay-close-container');
          for (var i = 0; i < buttons.length; i++) {
            try { buttons[i].click(); } catch (_) {}
          }
        }
        var overlays = document.querySelectorAll('.ytp-ad-overlay-slot, .ytp-ad-image-overlay, .ytp-ad-overlay-container');
        for (var j = 0; j < overlays.length; j++) {
          try { overlays[j].style.display = 'none'; } catch (_) {}
        }
      } catch (_) {}
    }
    document.addEventListener('yt-navigate-finish', skipVideoAd);
    document.addEventListener('yt-page-data-updated', skipVideoAd);
    document.addEventListener('DOMContentLoaded', skipVideoAd, { once: true });
    setInterval(skipVideoAd, 300);
  } catch (_) {}
})();
"##
}

/// All scripts injected at document start when the ad blocker is enabled.
pub fn adblock_script() -> String {
    format!("{}\n{}", cosmetic_script(), youtube_script())
}

/// Register the ad blocker script on a WebView2 instance and return its script
/// id, so it can be removed again when the user turns the blocker off.
#[cfg(target_os = "windows")]
pub fn add_document_script(webview: &wry::WebView, script: &str) -> Result<String, String> {
    use std::cell::RefCell;
    use std::rc::Rc;
    use webview2_com::AddScriptToExecuteOnDocumentCreatedCompletedHandler;
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    let script = HSTRING::from(script);
    let id = Rc::new(RefCell::new(String::new()));
    let id_in_callback = id.clone();
    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            raw.AddScriptToExecuteOnDocumentCreated(&script, &handler)
                .map_err(Into::into)
        }),
        Box::new(move |status, script_id| {
            status?;
            *id_in_callback.borrow_mut() = script_id;
            Ok(())
        }),
    )
    .map_err(|error| error.to_string())?;
    let result = id.borrow().clone();
    Ok(result)
}

/// Remove a script registered with [`add_document_script`].
#[cfg(target_os = "windows")]
pub fn remove_document_script(webview: &wry::WebView, id: &str) {
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;

    let raw = webview.webview();
    let _ = unsafe { raw.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id)) };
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

/// YouTube ad and tracking endpoints served from YouTube's own hosts.
/// Video streams (`googlevideo.com`) are never blocked.
fn is_youtube_ad_url(host: &str, url: &Url) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let youtube = host == "youtube.com"
        || host.ends_with(".youtube.com")
        || host == "youtube-nocookie.com"
        || host.ends_with(".youtube-nocookie.com");
    if !youtube {
        return false;
    }
    let path = url.path();
    path.starts_with("/pagead/")
        || path == "/pagead"
        || path.starts_with("/api/stats/ads")
        || path.starts_with("/get_midroll_")
        || path == "/ptracking"
        || path.contains("/youtubei/v1/player/ad_break")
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
    host_is_blocked(host) || is_youtube_ad_url(host, &url)
}

/// Attach the native blocker to a WebView2 instance. Every blocked request
/// increments `blocked`, which the menu shows as a live counter.
#[cfg(target_os = "windows")]
pub fn attach(
    webview: &wry::WebView,
    blocked: Arc<AtomicU64>,
    enabled: Arc<AtomicBool>,
) -> Result<(), String> {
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
                if !enabled.load(Ordering::Relaxed) || !should_block_url(&uri) {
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
    fn blocks_youtube_ad_endpoints_but_not_video_streams() {
        assert!(should_block_url("https://www.youtube.com/pagead/adview?ai=abc"));
        assert!(should_block_url("https://www.youtube.com/api/stats/ads?x=1"));
        assert!(should_block_url("https://www.youtube.com/get_midroll_info?x=1"));
        assert!(should_block_url("https://www.youtube.com/ptracking?x=1"));
        assert!(should_block_url("https://www.youtube.com/youtubei/v1/player/ad_break?x=1"));
        assert!(!should_block_url("https://www.youtube.com/watch?v=abc"));
        assert!(!should_block_url("https://www.youtube.com/youtubei/v1/player?key=1"));
        assert!(!should_block_url("https://rr1---sn-abc.googlevideo.com/videoplayback?id=1"));
        assert!(!should_block_url("https://i.ytimg.com/vi/abc/hqdefault.jpg"));
    }

    #[test]
    fn cosmetic_script_and_css_are_present() {
        let script = cosmetic_script();
        assert!(COSMETIC_CSS.contains("adsbygoogle"));
        assert!(COSMETIC_CSS.contains("ytd-ad-slot-renderer"));
        assert!(COSMETIC_CSS.contains("ytd-promoted-sparkles-web-renderer"));
        assert!(script.contains("nucleo-adblock-style"));
        assert!(script.contains("adsbygoogle"));
    }

    #[test]
    fn adblock_script_combines_cosmetic_and_youtube_scripts() {
        let script = adblock_script();
        assert!(script.contains("nucleo-adblock-style"));
        assert!(script.contains("ytInitialPlayerResponse"));
        assert!(script.contains("yt-mealbar-promo-renderer"));
    }

    #[test]
    fn youtube_script_strips_player_ads_and_skips_video_ads() {
        let script = youtube_script();
        assert!(script.contains("ytInitialPlayerResponse"));
        assert!(script.contains("adPlacements"));
        assert!(script.contains("playerAds"));
        assert!(script.contains("/youtubei/v1/player"));
        assert!(script.contains("ad-showing"));
        assert!(script.contains("ytp-ad-skip-button"));
        assert!(script.contains("yt-mealbar-promo-renderer"));
        assert!(script.contains("youtube.com"));
    }
}
