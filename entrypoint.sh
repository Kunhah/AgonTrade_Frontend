#!/bin/sh
set -e

# Background the VAULT admin seeder.
#
# Why background: the seeder needs Postgres reachable, but at container
# startup Docker sometimes hasn't fully attached the user-defined network
# yet — so getaddrinfo("postgres") returns EAI_AGAIN ("Temporary failure
# in name resolution"). If we run the seeder synchronously, it blocks the
# entrypoint while the backend itself (which has its own retry logic in
# its connection pool) is perfectly capable of starting and waiting for
# DNS to come up. Backgrounding the seeder lets the container start
# immediately, the healthcheck pass, and the seeder can spend its full
# retry budget without holding everything else hostage.
#
# Failures here are non-fatal: admin can always be seeded later from the
# Vault UI or by re-running this binary manually with
#   docker exec <container> /usr/local/bin/admin_user_upsert --from-env
if [ "${VAULT_55521_AUTO_SEED:-false}" = "true" ]; then
  (
    echo "VAULT auto-seed enabled. Will attempt seeding in background..."
    retries=20
    i=1
    while [ "$i" -le "$retries" ]; do
      if /usr/local/bin/admin_user_upsert --from-env; then
        echo "VAULT admin seeding completed."
        exit 0
      fi
      echo "VAULT seed attempt $i/$retries failed; retrying in 3s..."
      i=$((i + 1))
      sleep 3
    done
    echo "WARNING: VAULT admin seeding gave up after $retries attempts; backend keeps running, admin must be seeded manually." >&2
  ) &
fi

echo "Starting backend..."
exec /usr/local/bin/backend
