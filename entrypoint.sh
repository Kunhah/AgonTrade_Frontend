#!/bin/sh
set -e

echo "Starting backend..."
/usr/local/bin/backend &
backend_pid=$!

echo "Starting frontend..."
/usr/local/bin/frontend &
frontend_pid=$!

# Wait for both processes. Container exits when both services stop.
wait "$backend_pid" "$frontend_pid"
