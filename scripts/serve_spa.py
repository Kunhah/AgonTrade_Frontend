#!/usr/bin/env python3
import errno
import http.server
import os
import pathlib
import sys
import urllib.error
import urllib.request


class SPAHandler(http.server.SimpleHTTPRequestHandler):
    """
    Simple HTTP handler that falls back to index.html for unknown paths so client-side
    routing can handle them (e.g., /en-us/dashboard).
    """

    lang_prefixes = {"en-us", "pt-br", "es"}
    def resolve_lang_prefixed(self, path: str) -> str | None:
        """
        If the request is like /en-us/epochalquant_frontend.js, try to serve epochalquant_frontend.js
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

    def do_GET(self):
        if self._maybe_proxy_api():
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

        # Fallback: always serve index.html
        self.path = "/index.html"
        return super().do_GET()

    def do_POST(self):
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
        if not self.path.startswith("/api/"):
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
