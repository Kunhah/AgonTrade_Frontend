// Google Tag Manager loader, externalized from an inline <head> snippet so the
// Content-Security-Policy can keep `script-src 'self'` (no 'unsafe-inline').
// Referenced by frontend/index.html and the SSG-generated pages as
// /static/gtm.js. Container ID matches the GTM <noscript> iframe (GTM-NJ6DC968).
(function (w, d, s, l, i) {
  w[l] = w[l] || [];
  w[l].push({ 'gtm.start': new Date().getTime(), event: 'gtm.js' });
  var f = d.getElementsByTagName(s)[0],
    j = d.createElement(s),
    dl = l != 'dataLayer' ? '&l=' + l : '';
  j.async = true;
  j.src = 'https://www.googletagmanager.com/gtm.js?id=' + i + dl;
  f.parentNode.insertBefore(j, f);
})(window, document, 'script', 'dataLayer', 'GTM-NJ6DC968');
