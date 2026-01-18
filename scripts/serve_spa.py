#!/usr/bin/env python3
import http.server
import os
import pathlib
import sys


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


def main():
    root = pathlib.Path(__file__).resolve().parent.parent / "web-dist"
    os.chdir(root)
    port = int(os.environ.get("PORT", "8080"))
    print(f"Serving {root} with SPA fallback on http://0.0.0.0:{port}")
    http.server.test(HandlerClass=SPAHandler, port=port)


if __name__ == "__main__":
    sys.exit(main())
