// Google Tag Manager loader, externalized from an inline <head> snippet so the
// Content-Security-Policy can keep `script-src 'self'` (no 'unsafe-inline').
// Referenced by frontend/index.html and the SSG-generated pages as
// /static/gtm.js. Container ID GTM-NJ6DC968.
//
// LGPD: nothing is fetched from Google until the visitor accepts analytics
// cookies in the banner. The choice lives in localStorage under
// `eq_cookie_consent_v1` (written by the banner in cookie_consent.rs and the
// bootstrap.js fallback); both dispatch `eq:analytics-consent` on accept so the
// container loads in the same page view. There is deliberately no <noscript>
// iframe: it would load the container without asking.
//
// No session-recording tool (Clarity, Hotjar, rrweb, ...) may be added to the
// container: the CSP in backend/src/main.rs only allows Google Tag Manager and
// Google Analytics, so a recorder would be blocked anyway. If one is ever
// needed it must get its own consent category and mask every input.
(function (w, d) {
  var KEY = 'eq_cookie_consent_v1';
  var loaded = false;

  function consented() {
    try {
      return w.localStorage.getItem(KEY) === 'accepted';
    } catch (_) {
      return false;
    }
  }

  function load() {
    if (loaded || !consented()) return;
    loaded = true;
    (function (w, d, s, l, i) {
      w[l] = w[l] || [];
      w[l].push({ 'gtm.start': new Date().getTime(), event: 'gtm.js' });
      var f = d.getElementsByTagName(s)[0],
        j = d.createElement(s),
        dl = l != 'dataLayer' ? '&l=' + l : '';
      j.async = true;
      j.src = 'https://www.googletagmanager.com/gtm.js?id=' + i + dl;
      f.parentNode.insertBefore(j, f);
    })(w, d, 'script', 'dataLayer', 'GTM-NJ6DC968');
  }

  // Withdrawing consent must be as easy as giving it. A loaded container can't
  // be unloaded, so drop Google's first-party cookies and reload without it.
  function revoke() {
    if (!loaded) return;
    d.cookie.split(';').forEach(function (part) {
      var name = part.split('=')[0].trim();
      if (name === '_ga' || name.indexOf('_ga_') === 0 || name === '_gid' || name === '_gat') {
        var host = w.location.hostname;
        d.cookie = name + '=; Max-Age=0; Path=/';
        d.cookie = name + '=; Max-Age=0; Path=/; Domain=' + host;
        d.cookie = name + '=; Max-Age=0; Path=/; Domain=.' + host.split('.').slice(-2).join('.');
      }
    });
    w.location.reload();
  }

  w.addEventListener('eq:analytics-consent', function (evt) {
    if (evt && evt.detail === false) {
      revoke();
    } else {
      load();
    }
  });
  load();
})(window, document);
