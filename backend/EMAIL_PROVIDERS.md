# Email providers — free-tier fallback chain

`email_service.rs` sends through an ordered chain of providers. The **primary**
is tried first; on failure (e.g. its free tier is exhausted) it walks the
**fallback** list in order and stops at the first success. Switching is
reactive — a fallback is only attempted when the one before it fails.

Adding a provider is a single `EmailProviderKind` variant plus its
`is_configured` + `send_via`/`send_email_via_*` arms — nothing else changes.

## Provider order & free tiers

| Order | Provider | Auth | Free tier |
| ----- | -------- | ---- | --------- |
| primary | **Resend** | `Authorization: Bearer RESEND_API_KEY` | 3,000/mo, 100/day |
| 1 | **Brevo** | `api-key: BREVO_API_KEY` | 300/day |
| 2 | **Mailjet** | Basic `MAILJET_API_KEY:MAILJET_SECRET_KEY` | 6,000/mo (200/day) |
| 3 | **SMTP2GO** | `X-Smtp2go-Api-Key: SMTP2GO_API_KEY` | 1,000/mo |
| 4 | **SMTP** | `SMTP_HOST/PORT/USERNAME/PASSWORD` (lettre; can point at SES) | — |

The chain automatically skips the primary if it reappears in the fallback list,
duplicates, unknown names, and any provider whose credentials are absent — so it
is safe to leave all of them listed. Each API provider has a 10s timeout and
never throws; Mailjet/SMTP2GO 2xx responses are still treated as failures when
the body reports no successful message.

## Environment variables

```sh
# Primary + ordered fallback chain (defaults shown).
EMAIL_PROVIDER=resend                       # alias of legacy EMAIL_DELIVERY_PROVIDER
EMAIL_FALLBACKS=brevo,mailjet,smtp2go,smtp  # comma-separated, in order

# From address — full "Name <addr>" (Brevo/Mailjet get name+addr split out).
EMAIL_FROM="EpochalQuant <no-reply@epochalquant.cloud>"   # falls back to RESEND_FROM_EMAIL

# Per-provider credentials (set the ones you use; unset providers are skipped).
RESEND_API_KEY=
RESEND_BASE_URL=https://api.resend.com      # point at a self-hosted Freesend relay
BREVO_API_KEY=
MAILJET_API_KEY=
MAILJET_SECRET_KEY=
SMTP2GO_API_KEY=
SMTP_HOST=
SMTP_PORT=587
SMTP_USERNAME=
SMTP_PASSWORD=
SMTP_USE_STARTTLS=true
```

The reputation/cost guardrails (`EMAIL_DAILY_CAP`, `EMAIL_WARMUP_START_DATE`,
the `email:paused` kill-switch, the suppression list) apply to the whole chain —
see [../../aws/SETUP.md](../../aws/SETUP.md). Transactional mail (login
confirmation, 2FA, password reset, admin alerts) bypasses those guardrails but
still uses the same provider fallback chain.

## DNS / deliverability (do this once per provider)

Verify the **same** sending domain in every provider you enable.

- **DKIM** — each provider gives its own DKIM selector (CNAME/TXT). They use
  different selector names, so all providers' DKIM records coexist with no
  conflict. This is what authenticates each sender and lets DMARC pass on
  whichever provider actually sent a given message (DKIM alignment).
- **SPF** — there is a single root `TXT` SPF record and it is capped at 10 DNS
  lookups. Do **not** stack all four `include:`s. Put only the **primary**
  provider in SPF (e.g. `v=spf1 include:_spf.resend.com ~all`) and rely on each
  provider's DKIM for DMARC alignment on fallback sends.
- **DMARC** — start permissive and tighten:
  `_dmarc  TXT  "v=DMARC1; p=none; rua=mailto:dmarc@epochalquant.cloud"`,
  then move to `p=quarantine` once you've confirmed DKIM passes from each
  provider in the DMARC aggregate reports.
