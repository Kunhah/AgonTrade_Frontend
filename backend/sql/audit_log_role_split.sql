-- Compliance audit_log: insert-only role split (Phase 4 hardening).
--
-- WHY THIS IS AN OPS TASK, NOT APP CODE:
-- The application's append-only `audit_log` already has a BEFORE UPDATE/DELETE
-- trigger (see audit.rs::initialize_audit_schema). That trigger is the primary
-- defence. A *role* split adds defence-in-depth, but it cannot be applied by the
-- app against its own connection: in Postgres the table OWNER's privileges come
-- from ownership, not GRANTs, so `REVOKE UPDATE, DELETE ... FROM <owner>` is a
-- no-op. Real enforcement requires the app to connect as a NON-OWNER role that
-- was never granted UPDATE/DELETE. Provision that here (run as a superuser /
-- the DB owner during deploy), then point the app's DATABASE_URL at it.
--
-- Apply once per environment. Replace the role name / password as appropriate
-- and keep the credential in the secret store (Dokploy), never in the repo.

-- 1. A dedicated least-privilege role the API connects as.
--    (If you already have a non-owner app role, skip CREATE and reuse it.)
-- CREATE ROLE agon_app LOGIN PASSWORD 'CHANGE_ME_USE_SECRET_STORE';

-- 2. Normal read/write everywhere the app needs it. Adjust to your grant model;
--    the point is: do NOT grant UPDATE/DELETE on audit_log below.
GRANT SELECT, INSERT, UPDATE, DELETE ON ALL TABLES IN SCHEMA public TO agon_app;
GRANT USAGE, SELECT ON ALL SEQUENCES IN SCHEMA public TO agon_app;

-- 3. Lock down audit_log specifically: append + read only. No UPDATE, no DELETE,
--    no TRUNCATE. This is the enforcement the in-app trigger can only approximate
--    when the app runs as owner.
REVOKE UPDATE, DELETE, TRUNCATE ON audit_log FROM agon_app;
GRANT SELECT, INSERT ON audit_log TO agon_app;
GRANT USAGE, SELECT ON SEQUENCE audit_log_id_seq TO agon_app;

-- 4. Retention pruning (when a legally-ratified retention period exists) must be
--    done by a SEPARATE privileged, audited maintenance job — NOT the app role.
--    With AUDIT_HASH_CHAIN enabled, any such prune also breaks the hash chain by
--    design, so a prune must re-anchor the chain and be itself recorded.
--
-- NOTE: the BEFORE UPDATE/DELETE trigger still applies to the owner too, so even
-- a maintenance job needs to drop/recreate it around an intentional prune.
