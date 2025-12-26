#!/bin/sh
set -e

echo "Starting backend..."
/usr/local/bin/backend &
backend_pid=$!

# Wait for backend. Container exits when service stops.
wait "$backend_pid"
