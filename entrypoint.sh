#!/bin/sh
set -e

run_vault_seed() {
  if [ "${VAULT_55521_AUTO_SEED:-false}" != "true" ]; then
    return 0
  fi

  echo "VAULT auto-seed enabled. Seeding admin accounts from VAULT_* env vars..."
  retries=20
  i=1
  while [ "$i" -le "$retries" ]; do
    if /usr/local/bin/admin_user_upsert --from-env; then
      echo "VAULT admin seeding completed."
      return 0
    fi
    echo "VAULT seed attempt $i/$retries failed; retrying in 3s..."
    i=$((i + 1))
    sleep 3
  done
  echo "VAULT admin seeding failed after retries."
  return 1
}

run_vault_seed

echo "Starting backend..."
/usr/local/bin/backend &
backend_pid=$!

# Wait for backend. Container exits when service stops.
wait "$backend_pid"
