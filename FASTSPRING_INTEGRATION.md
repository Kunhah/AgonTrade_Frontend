# FastSpring Payment Integration Guide

EpochalQuant can run card billing on **Stripe, Paddle, or FastSpring**, selected
at startup. All three implement the same `PaymentGateway` adapter
(`backend/src/billing_provider.rs`); every downstream effect — tier
provisioning, bot sync, business metrics, emails, affiliate commissions — is
shared and provider-agnostic. FastSpring is a **merchant-of-record**: it owns
the buyer relationship, charges in local currencies, handles sales tax/VAT, and
absorbs most chargebacks.

## Choosing the provider

Set one environment variable:

```bash
PAYMENT_PROVIDER=fastspring   # or: paddle | stripe (default if unset)
```

One card processor is active at a time. Crypto and the local rails (Asaas,
MercadoPago) remain separate, always-on paths. If the selected provider's
secrets are missing, card payment endpoints return `503`.

## Scope (v1 — core lifecycle)

FastSpring covers: **checkout**, the **webhook lifecycle** (activate / renew /
cancel / refund), and the **account-management portal**.

Stripe-only (return `503` / no-op under FastSpring, by design):
- Coupon sync (`/coupons` admin CRUD still stores locally; not pushed)
- Annual-installment plans (`/api/payment/annual-installments/*`)
- Per-region localized Stripe Price tables (FastSpring does its own geo-pricing)

Reseller links are not supported on FastSpring — checkout returns `501` for them.

## Tax compliance

**FastSpring is the Merchant of Record (MoR) — let FastSpring handle tax. There
is no tax configuration on our side, and none should be added.**

Unlike Stripe + Stripe Tax (where *we* are the merchant of record and must
register, file, and remit per jurisdiction — see `STRIPE_TAX_COMPLIANCE.md`),
FastSpring is legally the seller. It calculates, collects, **and remits/files**
sales tax / VAT / GST under *its own* registrations, and pays us out **net of
tax and FastSpring's fee**. So:

- There is **no** registration list or `automatic_tax`-style flag to maintain
  for the FastSpring path. Tax presentation (inclusive vs exclusive per market)
  is a FastSpring storefront setting, not something we pass at checkout.

### Commission / revenue basis (important)

Because FastSpring remits the tax it collects, affiliate commissions, reseller
revenue, and business metrics are computed on the **pre-tax** amount, to avoid
paying out a share of tax we never keep:

- **Activation** (`subscription.activated`) uses the `tier_amount_cents` tag we
  set at checkout — pre-tax by construction.
- **Recurring charges** (`subscription.charge.completed`) use the order
  `subtotal` (pre-tax), **not** `total` (which includes tax). See
  `charge_total_cents()` in `backend/src/fastspring_payment.rs`.

## Setup

### 1. Get FastSpring credentials

From the FastSpring dashboard (use a **Test** store first):
- **API credentials** (Integrations → API Credentials) → `FASTSPRING_USERNAME` +
  `FASTSPRING_PASSWORD` (HTTP Basic auth)
- **Webhook HMAC secret** (Integrations → Webhooks → *HMAC SHA256 Secret*) →
  `FASTSPRING_WEBHOOK_SECRET`
- **Storefront** host (e.g. `mystore.onfastspring.com`, or
  `mystore.test.onfastspring.com` for test) → `FASTSPRING_STOREFRONT`

### 2. Create Products and map them

Create a subscription **Product** per tier/billing-period in FastSpring, then map
each product *path* via env vars named
`FASTSPRING_PRODUCT_<TIER>_<MONTHLY|YEARLY>`:

```bash
FASTSPRING_PRODUCT_BASIC_MONTHLY=basic-monthly
FASTSPRING_PRODUCT_BASIC_YEARLY=basic-yearly
FASTSPRING_PRODUCT_PRO_MONTHLY=pro-monthly
FASTSPRING_PRODUCT_PRO_YEARLY=pro-yearly
FASTSPRING_PRODUCT_ADVANCED_MONTHLY=advanced-monthly
FASTSPRING_PRODUCT_ADVANCED_YEARLY=advanced-yearly
FASTSPRING_PRODUCT_VIP_MONTHLY=vip-monthly
FASTSPRING_PRODUCT_VIP_YEARLY=vip-yearly
FASTSPRING_PRODUCT_FUND_MONTHLY=fund-monthly
FASTSPRING_PRODUCT_FUND_YEARLY=fund-yearly
# Optional: a generic product for one-off marketplace strategy purchases
# (price is overridden per order); omit to disable marketplace checkout.
FASTSPRING_MARKETPLACE_PRODUCT=marketplace-strategy
```

`annual` and `annual_installments` billing periods both resolve to the `_YEARLY`
product.

### 3. Environment

```bash
PAYMENT_PROVIDER=fastspring
FASTSPRING_USERNAME=...
FASTSPRING_PASSWORD=...
FASTSPRING_WEBHOOK_SECRET=...
FASTSPRING_STOREFRONT=mystore.onfastspring.com
# + the FASTSPRING_PRODUCT_* map above
```

(No `*_ENV` toggle: test vs live is decided by which store's credentials +
storefront you supply.)

### 4. Configure the webhook destination

Point a FastSpring webhook at:

```
https://your-domain/api/payment/webhook/fastspring
```

(The legacy `/api/payment/webhook` route also works when FastSpring is the
default card gateway.) Subscribe to at least these events:
- `subscription.activated` — provisions the tier
- `subscription.charge.completed` — records revenue + affiliate per payment
- `subscription.deactivated` — downgrades to tier 0 (access ends here)
- `subscription.uncanceled` — reactivation metric
- `return.created` — refunds (downgrade only on a full return)
- `order.completed` — one-off marketplace strategy purchases (tagged orders only)

Reconciliation to a local user travels in the checkout session's `tags`
(`user_id`, `user_email`, `tier`, `tier_name`, `billing_period`,
`tier_amount_cents`), which FastSpring echoes on every resulting event.

## Security / reliability

- Webhook signatures are verified: `X-FS-Signature` is
  `base64(HMAC-SHA256(raw_body, FASTSPRING_WEBHOOK_SECRET))`, compared in
  constant time (`verify_fastspring_signature`).
- FastSpring batches events as `{ "events": [...] }`; each is parsed and
  deduplicated by its FastSpring event `id` via the shared
  `try_claim_webhook_event` idempotency table — retries are at-most-once for side
  effects, identical to the Stripe/Paddle paths.

## Testing

1. Set `PAYMENT_PROVIDER=fastspring` + test-store `FASTSPRING_*` vars.
2. `POST /api/payment/create-checkout` with a tier/billing period → returns a
   `https://{storefront}/session/{id}` checkout URL.
3. Complete a test payment; FastSpring delivers `subscription.activated` +
   `subscription.charge.completed` to `/api/payment/webhook/fastspring`.
4. Verify the user's `tier` is set in Postgres and mirrored to the bot.
5. Re-deliver the same event (FastSpring dashboard) → second delivery is a no-op.

Unit tests for signature verification and event mapping live in
`backend/src/fastspring_payment.rs` (`cargo test fastspring_payment`).

> ⚠️ Validate the exact FastSpring JSON field paths (`tags` propagation, charge
> `subtotal`, the `return.created` full-vs-partial flag, and the order id used as
> `provider_ref`) against real test-store payloads during step 3 — they are
> mapped in `map_fastspring_event` and are the most likely thing to need a tweak
> for your FastSpring store configuration.
```
