#!/bin/bash
set -e

export PROTOC=/nix/store/5z2aqlsjmnjqq1qlhbxyhrfa36rd8f4r-protobuf-30.2/bin/protoc

echo "=== Starting placeholder server while building ==="
# Start a simple placeholder HTTP server on port 5000 so the workflow is considered "running"
python3 -c "
import http.server, socketserver, threading, time

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header('Content-Type', 'text/html')
        self.end_headers()
        self.wfile.write(b'<h1>EpochalQuant building...</h1><p>Backend is compiling, please wait a few minutes.</p>')
    def log_message(self, *args): pass

httpd = socketserver.TCPServer(('', 5000), Handler)
httpd.allow_reuse_address = True
t = threading.Thread(target=httpd.serve_forever)
t.daemon = True
t.start()
print('Placeholder server running on port 5000')
while True:
    time.sleep(1)
" &
PLACEHOLDER_PID=$!
echo "Placeholder PID: $PLACEHOLDER_PID"

# Wait for placeholder to start
sleep 2

echo "=== Building backend binary ==="
cargo build --bin epochalquant_backend 2>&1

echo "=== Build complete! Stopping placeholder and starting real server ==="
kill $PLACEHOLDER_PID 2>/dev/null || true
wait $PLACEHOLDER_PID 2>/dev/null || true
sleep 1

exec ./target/debug/epochalquant_backend
