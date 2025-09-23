#!/bin/bash

# Kairos Trading Bot Platform Startup Script
# Fortune's Right Moment

echo "🚀 Starting Kairos Trading Bot Platform"
echo "   Fortune's Right Moment"
echo ""

# Check if database URL is set
if [ -z "$DATABASE_URL" ]; then
    echo "⚠️  DATABASE_URL not set, using default PostgreSQL connection"
    export DATABASE_URL="postgresql://${PGUSER}:${PGPASSWORD}@${PGHOST}:${PGPORT}/${PGDATABASE}"
fi

# Set default master password hash if not provided
if [ -z "$KAIROS_MASTER_PASSWORD_HASH" ]; then
    echo "⚠️  Setting default admin password (kairos_admin_2024)"
    export KAIROS_MASTER_PASSWORD_HASH="8b2c5c4b4db4c2f5d7e8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0"
fi

# Run database migrations first (when SQLx is ready)
echo "📊 Database connection configured..."

# Build the application
echo "🔧 Building Kairos platform..."
cargo build --release --bin main

if [ $? -eq 0 ]; then
    echo "✅ Build successful!"
    
    # Start the server
    echo "🌐 Starting server on port 5000..."
    echo ""
    ./target/release/main
else
    echo "❌ Build failed. Check compilation errors above."
    exit 1
fi