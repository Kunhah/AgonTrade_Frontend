# Paddle Payment Integration Guide

EpochalQuant can run card billing on **either Stripe or Paddle**, selected at
startup. Both implement the same `BillingProvider` adapter
(`backend/src/billing_provider.rs`); all downstream effects — tier provisioning,
bot sync, business metrics, emails, affiliate commissions — are shared and
provider-agnostic. Paddle is a **merchant-of-record**: it owns the buyer
relationship, charges in local currencies, handles sales tax/VAT, and absorbs
most chargebacks.

## Choosing the provider

Set one environment variable:

```bash
PAYMENT_PROVIDER=paddle   # or: stripe (default if unset)
```

One card processor is active at a time. Crypto remains a separate, always-on
path. If the selected provider's secrets are missing, payment endpoints return
`503` (same fallback as before).

## Scope (v1 — core lifecycle)

Paddle covers: **checkout**, the **webhook lifecycle** (activate / renew /
cancel / refund), and the **customer portal**.

Stripe-only (return `503` / no-op under Paddle, by design):
- Coupon sync (`/coupons` admin CRUD still stores locally; not pushed to Paddle)
- Annual-installment plans (`/api/payment/annual-installments/*`)
- Per-region localized Stripe Price tables (Paddle does its own geo-pricing)

Reseller links are not yet supported on Paddle — checkout returns `501` for them.

## Tax compliance

**Paddle is the Merchant of Record (MoR) — let Paddle handle tax. There is no
tax configuration on our side, and none should be added.**

Unlike Stripe + Stripe Tax (where *we* are the merchant of record and must
register, file, and remit per jurisdiction — see `STRIPE_TAX_COMPLIANCE.md`),
Paddle is legally the seller. Paddle calculates, collects, **and remits/files**
sales tax / VAT / GST under *its own* registrations, and pays us out **net of
tax and Paddle's fee**. So:

- There is **no** `automatic_tax`-style flag or registration list to maintain
  for the Paddle path. Tax presentation (inclusive vs exclusive per market) is a
  Paddle dashboard setting, not something we pass at checkout.
- Tax-exclusive vs -inclusive, geo-pricing, and currency are all Paddle's.

### Commission / revenue basis (important)

Because Paddle remits the tax it collects, affiliate commissions, reseller
revenue, and business metrics are computed on the **pre-tax** amount, to avoid
paying out a share of tax we never keep:

- **Activation** (`subscription.activated`) uses the `tier_amount_cents` custom
  data we set at checkout — pre-tax by construction.
- **Recurring payments** (`transaction.completed`) use
  `details.totals.subtotal` (pre-tax), **not** `totals.total` (which includes
  tax). See `transaction_total_cents()` in `backend/src/paddle_payment.rs`.

This matches the Stripe path, which subtracts `invoice.tax` from the gross for
the same reason. If you ever need *gross* (tax-inclusive) figures for
accounting, read them from Paddle's `totals.total` / payout reports directly
rather than from the commission basis.

## Setup

### 1. Get Paddle credentials (Paddle Billing)

From the Paddle dashboard (use **Sandbox** first):
- **API key** → `PADDLE_API_KEY`
- **Webhook signing secret** (Notifications → your destination) →
  `PADDLE_WEBHOOK_SECRET`

### 2. Create Prices and map them

Create a recurring **Price** per tier/billing-period in Paddle, then map each
`pri_…` id via env vars named `PADDLE_PRICE_<TIER>_<MONTHLY|YEARLY>`:

```bash
PADDLE_PRICE_BASIC_MONTHLY=pri_...
PADDLE_PRICE_BASIC_YEARLY=pri_...
PADDLE_PRICE_PRO_MONTHLY=pri_...
PADDLE_PRICE_PRO_YEARLY=pri_...
PADDLE_PRICE_ADVANCED_MONTHLY=pri_...
PADDLE_PRICE_ADVANCED_YEARLY=pri_...
PADDLE_PRICE_VIP_MONTHLY=pri_...
PADDLE_PRICE_VIP_YEARLY=pri_...
PADDLE_PRICE_FUND_MONTHLY=pri_...
PADDLE_PRICE_FUND_YEARLY=pri_...
```

`annual` and `annual_installments` billing periods both resolve to the `_YEARLY`
price. Configure a **default payment link** in Paddle (Checkout settings) so
created transactions return a hosted `checkout.url`.

### 3. Environment

```bash
PAYMENT_PROVIDER=paddle
PADDLE_ENV=sandbox            # or: production
PADDLE_API_KEY=...
PADDLE_WEBHOOK_SECRET=pdl_ntfset_...
APP_BASE_URL=https://your-domain   # used for return URLs
# + the PADDLE_PRICE_* map above
```

### 4. Configure the webhook destination

Point a Paddle notification destination at:

```
https://your-domain/api/payment/webhook
```

Subscribe to at least these events:
- `subscription.activated` — provisions the tier (mirrors Stripe
  `checkout.session.completed`)
- `transaction.completed` — records revenue + affiliate commission per payment
  (mirrors Stripe `invoice.paid`)
- `subscription.canceled` — downgrades to tier 0
- `subscription.resumed` — reactivation metric
- `adjustment.created` — refunds (downgrade only on a full refund)

Reconciliation to a local user travels in the transaction's `custom_data`
(`user_id`, `user_email`, `tier`, `tier_name`, `billing_period`,
`tier_amount_cents`), which Paddle propagates to the subscription.

## Security / reliability

- Webhook signatures are verified: `Paddle-Signature: ts=…;h1=…`, HMAC-SHA256 of
  `"{ts}:{body}"` with `PADDLE_WEBHOOK_SECRET`, compared in constant time
  (`verify_paddle_signature`).
- Events are deduplicated by Paddle `event_id` via the shared
  `try_claim_webhook_event` idempotency table — retries are at-most-once for side
  effects, identical to the Stripe path.

## Testing

1. Set `PAYMENT_PROVIDER=paddle` + sandbox `PADDLE_*` vars.
2. `POST /api/payment/create-checkout` with a tier/billing period → returns a
   Paddle checkout URL.
3. Complete a sandbox payment; Paddle delivers `subscription.activated` +
   `transaction.completed` to `/api/payment/webhook`.
4. Verify the user's `tier` is set in Postgres and mirrored to the bot.
5. Re-deliver the same event (Paddle dashboard) → second delivery is a no-op.

Unit tests for signature verification and event mapping live in
`backend/src/paddle_payment.rs` (`cargo test paddle_payment`).

> ⚠️ Validate the exact Paddle JSON field paths (`custom_data` propagation,
> `details.totals.total`, adjustment `type`/`action`) against real sandbox
> payloads during step 3 — they are mapped in `map_paddle_event` and are the
> most likely thing to need a tweak for your Paddle account configuration.
