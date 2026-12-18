//! Forced light / dark page theme. WebView2's preferred color scheme makes
//! sites that follow the system theme (GitHub, many others) switch by
//! themselves. For sites that keep their own theme (Gmail, for example), a
//! small script checks the rendered page and applies a color-inverting filter
//! only when the page does not already match the requested theme.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_13, ICoreWebView2Profile, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
    COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
};
use wry::WebViewExtWindows;
use windows::core::Interface;

use crate::config::PageTheme;

/// Tell WebView2 which color scheme pages should see for
/// `prefers-color-scheme`. This applies to the whole profile.
#[cfg(target_os = "windows")]
pub fn apply_preferred_scheme(webview: &wry::WebView, theme: PageTheme) {
    let raw = webview.webview();
    let scheme = match theme {
        PageTheme::Auto => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,
        PageTheme::Light => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,
        PageTheme::Dark => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK,
    };
    unsafe {
        let Ok(webview13) = raw.cast::<ICoreWebView2_13>() else {
            return;
        };
        let Ok(profile) = webview13.Profile() else {
            return;
        };
        let Ok(profile) = profile.cast::<ICoreWebView2Profile>() else {
            return;
        };
        let _ = profile.SetPreferredColorScheme(scheme);
    }
}

/// Script registered at document start for forced themes. `None` means the
/// automatic theme (no override).
pub fn theme_script(theme: PageTheme) -> Option<String> {
    let mode = match theme {
        PageTheme::Auto => return None,
        PageTheme::Light => "light",
        PageTheme::Dark => "dark",
    };
    Some(format!(
        r#"(function () {{
  try {{
    var protocol = location.protocol;
    if (protocol !== 'http:' && protocol !== 'https:') return;
    var mode = '{mode}';
    function luminance(color) {{
      var m = /rgba?\((\d+),\s*(\d+),\s*(\d+)(?:,\s*([\d.]+))?\)/.exec(color || '');
      if (!m) return null;
      var alpha = m[4] === undefined ? 1 : parseFloat(m[4]);
      if (alpha === 0) return null;
      return (0.2126 * parseInt(m[1], 10) + 0.7152 * parseInt(m[2], 10) + 0.0722 * parseInt(m[3], 10)) / 255;
    }}
    function pageIsDark() {{
      try {{
        var body = document.body;
        var root = document.documentElement;
        var lum = body ? luminance(getComputedStyle(body).backgroundColor) : null;
        if (lum === null && root) lum = luminance(getComputedStyle(root).backgroundColor);
        if (lum === null) return false;
        return lum < 0.45;
      }} catch (_) {{ return false; }}
    }}
    function apply() {{
      try {{
        var root = document.documentElement;
        if (!root) return;
        var isDark = pageIsDark();
        var wantDark = mode === 'dark';
        var style = document.getElementById('nucleo-theme-style');
        var need = (isDark !== wantDark);
        if (need) {{
          if (!style) {{
            style = document.createElement('style');
            style.id = 'nucleo-theme-style';
            // The filter also inverts the page canvas, so the background
            // set here is the pre-inversion color: white becomes black in
            // dark mode, black becomes white in light mode. Native controls
            // need the opposite color-scheme for the same reason.
            style.textContent = 'html{{filter:invert(1) hue-rotate(180deg) !important;background:' + (wantDark ? '#ffffff' : '#000000') + ' !important;color-scheme:' + (wantDark ? 'light' : 'dark') + ' !important;}}' +
              'html img,html video,html canvas,html iframe,html picture,html embed,html object{{filter:invert(1) hue-rotate(180deg) !important;}}';
            (document.head || root).appendChild(style);
          }}
        }} else if (style) {{
          style.remove();
        }}
        root.style.colorScheme = need ? (wantDark ? 'light' : 'dark') : mode;
        try {{ root.setAttribute('data-nucleo-theme', mode); }} catch (_) {{}}
      }} catch (_) {{}}
    }}
    function schedule() {{ setTimeout(apply, 120); setTimeout(apply, 700); setTimeout(apply, 1800); setTimeout(apply, 3500); }}
    if (document.readyState === 'loading') {{
      document.addEventListener('DOMContentLoaded', schedule, {{ once: true }});
    }} else {{
      schedule();
    }}
    var runs = 0;
    var timer = setInterval(function () {{
      apply();
      if (++runs > 25) clearInterval(timer);
    }}, 1200);
    document.addEventListener('yt-navigate-finish', schedule);
    document.addEventListener('pjax:end', schedule);
    window.addEventListener('popstate', schedule);
  }} catch (_) {{}}
}})();"#
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_scripts_for_forced_themes_only() {
        assert!(theme_script(PageTheme::Auto).is_none());
        let dark = theme_script(PageTheme::Dark).unwrap();
        assert!(dark.contains("var mode = 'dark'"));
        assert!(dark.contains("nucleo-theme-style"));
        assert!(dark.contains("invert(1) hue-rotate(180deg)"));
        assert!(dark.contains("'#ffffff'"));
        let light = theme_script(PageTheme::Light).unwrap();
        assert!(light.contains("var mode = 'light'"));
        assert!(light.contains("'#000000'"));
    }
}
