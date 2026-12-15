#!/usr/bin/env python3
import errno
import http.server
import os
import pathlib
import sys
import urllib.error
import urllib.parse
import urllib.request


# Logo paths the app asks for -> (file in brands/<brand>/images, content type).
BRAND_LOGOS = {
    "/images/favicon.svg": ("brand-favicon.ico", "image/x-icon"),
    "/favicon.ico": ("brand-favicon.ico", "image/x-icon"),
    "/images/AgonTradeLogoV3(nobg).svg": ("brand-icon.png", "image/png"),
    "/images/AgonTradeLogoV3(logo).svg": ("brand-touch-icon.png", "image/png"),
    "/images/AgonTradeLogoV2(nobg).svg": ("brand-icon-512.png", "image/png"),
    "/images/AgonTradeLogoV2(logonobg).svg": ("brand-icon-512.png", "image/png"),
    "/images/AgonTradeLogoV2(logo).svg": ("brand-touch-icon.png", "image/png"),
    "/images/AgonTradeLogoV2.svg": ("brand-touch-icon.png", "image/png"),
    "/images/brand-favicon.ico": ("brand-favicon.ico", "image/x-icon"),
    "/images/brand-icon.png": ("brand-icon.png", "image/png"),
    "/images/brand-icon-512.png": ("brand-icon-512.png", "image/png"),
    "/images/brand-touch-icon.png": ("brand-touch-icon.png", "image/png"),
}

class SPAHandler(http.server.SimpleHTTPRequestHandler):
    """
    Simple HTTP handler that falls back to index.html for unknown paths so client-side
    routing can handle them (e.g., /en-us/dashboard).
    """

    lang_prefixes = {"en-us", "pt-br", "es"}
    def resolve_lang_prefixed(self, path: str) -> str | None:
        """
        If the request is like /en-us/agontrade_frontend.js, try to serve agontrade_frontend.js
        from the root of web-dist.
        """
        trimmed = path.lstrip("/")
        if not trimmed:
            return None
        parts = trimmed.split("/", 1)
        if parts[0].lower() in self.lang_prefixes and len(parts) > 1:
            candidate = pathlib.Path(self.directory) / parts[1]
            if candidate.is_file():
                return "/" + parts[1]
        return None

    def resolve_static_page(self, path: str) -> str | None:
        """
        Map pretty URLs to static HTML pages if a matching file exists in web-dist.
        - / -> index.html
        - /dashboard -> dashboard/index.html (if present)
        - /en-us/dashboard -> en-us/dashboard/index.html (if present)
        """
        trimmed = path.lstrip("/").split("?", 1)[0].split("#", 1)[0].rstrip("/")

        # Handle language prefixes transparently
        parts = trimmed.split("/", 1)
        if parts and parts[0].lower() in self.lang_prefixes:
            lang_prefix = parts[0].lower()
            remainder = parts[1] if len(parts) > 1 else ""
        else:
            lang_prefix = ""
            remainder = trimmed

        base_dir = pathlib.Path(self.directory)
        if lang_prefix:
            base_dir = base_dir / lang_prefix

        if remainder == "" or remainder == "index":
            candidate_paths = [base_dir / "index.html"]
        else:
            candidate_paths = [
                base_dir / remainder / "index.html",
                base_dir / f"{remainder}.html",
            ]

        for candidate in candidate_paths:
            if candidate.is_file():
                rel = candidate.relative_to(self.directory)
                return "/" + rel.as_posix()

        return None

    def _solana_perps_markets(self):
        """Stand-in for the arbitrage service's market list, for previews
        against a backend that does not have that route yet. Same shape as
        `VenueMarketsView`, built from the venue's public price feed (no
        order book here, so no spread)."""
        import datetime
        import json

        try:
            req = urllib.request.Request(
                "https://api.pacifica.fi/api/v1/info/prices", headers={"User-Agent": "preview"}
            )
            with urllib.request.urlopen(req, timeout=10) as resp:
                rows = json.loads(resp.read()).get("data") or []
        except Exception as exc:  # noqa: BLE001
            self.send_error(502, f"market feed unavailable: {exc}")
            return
        markets = []
        for r in rows:
            try:
                price = float(r.get("mid") or r.get("mark") or 0)
                rate = float(r.get("funding") or 0)
                volume = float(r.get("volume_24h") or 0)
            except (TypeError, ValueError):
                continue
            if price <= 0:
                continue
            markets.append({
                "symbol": r["symbol"],
                "base": r["symbol"],
                "price": price,
                "funding_rate": rate,
                "interval_hours": 1,
                "apr_pct": round(rate * 8760 * 100, 1),
                "volume_24h_usd": round(volume),
                "spread_bps": None,
                "next_funding_ms": None,
            })
        markets.sort(key=lambda m: -m["volume_24h_usd"])
        body = json.dumps({
            "screened_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
            "markets": markets,
        }).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        # Graveyard Test routes go to a local `graveyard serve` when one is set.
        gy = os.environ.get("GRAVEYARD_URL")
        if gy and self.path.startswith("/api/graveyard/"):
            try:
                with urllib.request.urlopen(gy.rstrip("/") + self.path, timeout=300) as resp:
                    body, status, ctype = resp.read(), resp.status, resp.headers.get("Content-Type", "application/json")
            except urllib.error.HTTPError as exc:
                body, status, ctype = exc.read(), exc.code, "application/json"
            except Exception as exc:  # noqa: BLE001
                self.send_error(502, f"graveyard service unreachable: {exc}")
                return
            self.send_response(status)
            self.send_header("Content-Type", ctype)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self.path.split("?")[0] == "/api/arbitrage/api/v1/solana-perps/markets":
            return self._solana_perps_markets()
        if self._maybe_proxy_api():
            return

        bare, _, query = self.path.partition("?")

        # The live site is built with SITE_BRAND=agon, which swaps the logos
        # (scripts/apply_brand.sh). Serve those logo files here too, unless
        # SITE_BRAND=agontrade is set. The brand name in the text is compiled
        # in and stays as the local build has it.
        brand = os.environ.get("SITE_BRAND", "agon")
        swap = BRAND_LOGOS.get(urllib.parse.unquote(bare)) if brand != "agontrade" else None
        if swap:
            logo = pathlib.Path(__file__).resolve().parent.parent / "brands" / brand / "images" / swap[0]
            if logo.is_file():
                body = logo.read_bytes()
                self.send_response(200)
                self.send_header("Content-Type", swap[1])
                self.send_header("Content-Length", str(len(body)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(body)
                return

        # The bare root is a shell without stylesheets. The real backend
        # redirects it to the visitor's language, so do the same here.
        if bare in ("/", "/index.html"):
            accepted = (self.headers.get("Accept-Language") or "").lower()
            first = accepted.split(",")[0].strip()
            lang = "pt-br" if first.startswith("pt") else "es" if first.startswith("es") else "en-us"
            self.send_response(302)
            self.send_header("Location", f"/{lang}/" + (f"?{query}" if query else ""))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            return

        # Fix language-prefixed asset paths
        lang_path = self.resolve_lang_prefixed(self.path)
        if lang_path:
            self.path = lang_path
            return super().do_GET()

        # Map simple routes to static HTML pages if present
        static_target = self.resolve_static_page(self.path)
        if static_target:
            self.path = static_target
            return super().do_GET()

        # Check if requested path maps to a real file
        translated = pathlib.Path(self.translate_path(self.path))
        if translated.is_file():
            return super().do_GET()

        # Pages that were not prerendered: serve the language's home shell
        # (it carries the stylesheets); the app routes to the page itself.
        first = self.path.lstrip("/").split("/", 1)[0].split("?", 1)[0]
        if first in self.lang_prefixes and (pathlib.Path(self.directory) / first / "index.html").is_file():
            self.path = f"/{first}/index.html"
            return super().do_GET()

        # Fallback: always serve index.html
        self.path = "/index.html"
        return super().do_GET()

    def do_POST(self):
        gy = os.environ.get("GRAVEYARD_URL")
        if gy and self.path.startswith("/api/graveyard/"):
            length = int(self.headers.get("Content-Length") or 0)
            data = self.rfile.read(length) if length else b"{}"
            req = urllib.request.Request(gy.rstrip("/") + self.path, data=data,
                                         headers={"Content-Type": "application/json"}, method="POST")
            try:
                with urllib.request.urlopen(req, timeout=1800) as resp:
                    body, status = resp.read(), resp.status
            except urllib.error.HTTPError as exc:
                body, status = exc.read(), exc.code
            except Exception as exc:  # noqa: BLE001
                self.send_error(502, f"graveyard service unreachable: {exc}")
                return
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
            return
        if self._maybe_proxy_api():
            return
        self.send_error(501, "Unsupported method ('POST')")

    def do_PUT(self):
        if self._maybe_proxy_api():
            return
        self.send_error(501, "Unsupported method ('PUT')")

    def do_PATCH(self):
        if self._maybe_proxy_api():
            return
        self.send_error(501, "Unsupported method ('PATCH')")

    def do_DELETE(self):
        if self._maybe_proxy_api():
            return
        self.send_error(501, "Unsupported method ('DELETE')")

    def do_OPTIONS(self):
        if self._maybe_proxy_api():
            return
        self.send_response(204)
        self.end_headers()

    def _maybe_proxy_api(self) -> bool:
        # REST lives under /api/; gRPC-web calls go to /<package>.<Service>/<Method>
        # (e.g. /agontrade.bot.BotService/ListBots). Both belong to the backend.
        if not (self.path.startswith("/api/") or self.path.startswith("/agontrade.")):
            return False
        self._proxy_to_backend()
        return True

    def _proxy_to_backend(self) -> None:
        backend_base = os.environ.get("BACKEND_PROXY_URL", "http://localhost:5000").rstrip("/")
        target = f"{backend_base}{self.path}"
        method = self.command.upper()
        body = None
        content_length = int(self.headers.get("Content-Length", "0") or "0")
        if content_length > 0:
            body = self.rfile.read(content_length)

        forwarded_headers = {}
        for key, value in self.headers.items():
            lower = key.lower()
            if lower in {"host", "content-length", "connection"}:
                continue
            # The backend checks where a request came from. Present this
            # proxy's requests as coming from the backend's own site, the way
            # a dev proxy does, or it refuses logins from http://localhost.
            if lower == "origin":
                value = backend_base
            elif lower == "referer":
                value = backend_base + "/"
            forwarded_headers[key] = value

        req = urllib.request.Request(
            target,
            data=body,
            headers=forwarded_headers,
            method=method,
        )

        try:
            with urllib.request.urlopen(req, timeout=30) as response:
                payload = response.read()
                self.send_response(response.status)
                for key, value in response.headers.items():
                    lower = key.lower()
                    if lower in {"content-length", "connection", "transfer-encoding"}:
                        continue
                    self.send_header(key, value)
                self.send_header("Content-Length", str(len(payload)))
                self.end_headers()
                if payload:
                    self.wfile.write(payload)
        except urllib.error.HTTPError as err:
            payload = err.read() if err.fp else b""
            self.send_response(err.code)
            if err.headers:
                for key, value in err.headers.items():
                    lower = key.lower()
                    if lower in {"content-length", "connection", "transfer-encoding"}:
                        continue
                    self.send_header(key, value)
            self.send_header("Content-Length", str(len(payload)))
            self.end_headers()
            if payload:
                self.wfile.write(payload)
        except Exception as err:
            message = f'{{"error":"backend proxy failed: {err}"}}'.encode("utf-8")
            self.send_response(502)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(message)))
            self.end_headers()
            self.wfile.write(message)


def main():
    root = pathlib.Path(__file__).resolve().parent.parent / "web-dist"
    os.chdir(root)
    requested_port = int(os.environ.get("PORT", "8081"))
    fallback_ports = [requested_port]
    if requested_port != 8082:
        fallback_ports.append(8082)

    for i, port in enumerate(fallback_ports):
        try:
            server = http.server.ThreadingHTTPServer(("0.0.0.0", port), SPAHandler)
            print(f"Serving {root} with SPA fallback on http://0.0.0.0:{port}")
            server.serve_forever()
            return 0
        except OSError as err:
            is_last_attempt = i == len(fallback_ports) - 1
            if err.errno == errno.EADDRINUSE and not is_last_attempt:
                print(f"Port {port} is in use, trying {fallback_ports[i + 1]}...")
                continue
            raise

    return 1


if __name__ == "__main__":
    sys.exit(main())
