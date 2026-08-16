// Language detection for the bare root `/`, externalized from an inline <head>
// snippet so the CSP can keep `script-src 'self'`. Runs synchronously before
// paint so the WASM router (mounted later by bootstrap.js) reads the localized
// URL on its first pass and matches the right route directly.
//
// We rewrite with history.replaceState — NOT window.location.replace — so the
// browser keeps the current document and does not fire a second HTTP request
// (which users perceived as a "double load").
//
// Guard: only the bare root is rewritten here. Deeper un-prefixed paths are
// handled server-side (backend/src/lang_redirect.rs) and by bootstrap_pre.js,
// and this file doubles as the SPA fallback for un-prerendered paths, where it
// must be a no-op. Supported locales mirror match_supported_language() in
// frontend/src/i18n.rs: pt* -> pt-br, es* -> es, everything else -> en-us.
(function () {
  try {
    var path = window.location.pathname;
    if (path !== '/' && path !== '/index.html') return;

    var langs =
      navigator.languages && navigator.languages.length
        ? navigator.languages
        : [navigator.language || navigator.userLanguage || 'en'];

    var target = 'en-us';
    for (var i = 0; i < langs.length; i++) {
      var l = (langs[i] || '').toLowerCase();
      if (l.indexOf('pt') === 0) {
        target = 'pt-br';
        break;
      }
      if (l.indexOf('es') === 0) {
        target = 'es';
        break;
      }
      if (l.indexOf('en') === 0) {
        target = 'en-us';
        break;
      }
    }

    var dest = '/' + target + '/' + window.location.search + window.location.hash;
    window.history.replaceState(null, '', dest);
  } catch (e) {
    /* non-fatal: the WASM router still renders the default locale */
  }
})();
