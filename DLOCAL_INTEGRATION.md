# dLocal (dLocal Go) Integration

dLocal is wired as a LatAm **merchant-of-record** payment gateway, implementing
the same `PaymentGateway` trait as Stripe/Paddle/Asaas
(`backend/src/dlocal_payment.rs`). All downstream effects — tier provisioning,
bot sync, metrics, emails, affiliate/reseller — run through the one shared
`apply_billing_event` engine, exactly like every other gateway.

## How it routes

- dLocal is registered as a **local rail** in the gateway registry and claims
  card checkouts for the LatAm pricing regions: **BR, MX, CO, CL, PE, AR**
  (`handles` = `Card` + a LatAm `PricingRegion`).
- It is registered **ahead of** Asaas/MercadoPago, so when dLocal is configured
  it wins those regions (it's the MoR that also handles tax + invoicing). Rest
  of the world stays on the default card gateway (`PAYMENT_PROVIDER`).
- **Inert until configured:** with no `DLOCAL_*` secrets, `try_build` returns
  `None` and LatAm falls back to the existing rails / default — nothing changes.

## Event model (expiring source, like Asaas/MercadoPago)

dLocal Go is payment-centric (PIX/boleto/OXXO aren't silently re-charged), so a
confirmed payment grants the tier with a **local expiry** (source `"dlocal"`,
registered in `auth::is_expiring_source`). A lapse auto-downgrades via the shared
expiry sweep; each renewal is a fresh payment. As MoR, dLocal handles local VAT
+ invoicing (nota fiscal / CFDI) itself — nothing for us to do.

## Configuration

```bash
DLOCAL_API_KEY=...        # dLocal Go API key
DLOCAL_SECRET_KEY=...     # dLocal Go secret key
DLOCAL_ENV=sandbox        # or: production
# Optional per-market local prices (else falls back to the USD catalog price):
#   DLOCAL_PRICE_<TIER>_<MONTHLY|YEARLY>_<COUNTRY>, major-unit decimal
DLOCAL_PRICE_PRO_MONTHLY_BR=97.70
DLOCAL_PRICE_PRO_MONTHLY_MX=...
```

- Auth: `Authorization: Bearer <API_KEY>:<SECRET_KEY>`.
- Base URLs: sandbox `https://api-sbx.dlocalgo.com`, production
  `https://api.dlocalgo.com`.
- Amounts are sent as **major-unit decimals** (e.g. `97.70`), not cents.

## Webhook

- Point the dLocal Go notification URL at **`/api/payment/webhook/dlocal`**
  (the generic `{provider}` route resolves it by `name()` — no new route).
- dLocal POSTs only `{"payment_id":"DP-…"}`; the adapter GETs the payment to
  read `status` + `order_id`, then maps `PAID → activate`,
  `REFUNDED/CHARGEBACK → revoke`, else no-op.
- Signature verified from the `Authorization: V2-HMAC-SHA256, Signature: <hex>`
  header, where `hex = HMAC_SHA256(secret_key, api_key + raw_body)`.
- Reconciliation rides in `order_id = "email|tier|period"`, echoed back on the
  payment (shared `local_gateway` convention).

## Scope / status

- ✅ Code complete + unit-tested (signature verify, status→event mapping, region
  routing, price resolution); backend compiles, 8/8 dLocal tests pass.
- **Inert until** `DLOCAL_*` secrets are set and dLocal accepts the business
  (see `MOR_APPLICATION_BLURB.md` §0 — dLocal classifies crypto software as
  *restricted/approvable*).
- ⚠️ **Verify against your dLocal Go account before go-live** (the API contract
  is from public docs): exact create-payment fields for your account, whether
  `order_id` echoes on the payment GET, the precise refund/chargeback status
  strings (`status_to_event`), and the notification signature format. Adjust the
  small mapping helpers if your account differs.
- Reseller links and the marketplace one-off checkout are not on the dLocal path
  (return `Unsupported`), matching the Asaas rail.
