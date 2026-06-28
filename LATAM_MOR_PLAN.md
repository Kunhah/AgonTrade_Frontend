# LatAm Merchant-of-Record integration plan

**Decision (2026-06-17):** LatAm is the primary market and cannot be dropped.
Stripe (where *we* are merchant of record) cannot discharge LatAm tax +
e-invoicing obligations. Chosen path: route **LatAm checkout through a LatAm
Merchant-of-Record (dLocal or EBANX)** that registers, collects, remits VAT, and
issues local invoices (nota fiscal / CFDI) with **no local entity required**;
keep **Stripe for the rest of the world**.

This doc is the implementation plan. Code is *not* written yet — it's gated on
picking a provider and confirming acceptance (Step 0).

## Step 0 — external / gating (you, before any code)

Apply to **dLocal** and **EBANX** and confirm, in writing, for each:

1. **Acceptance of the business** — a crypto-trading-bot SaaS. This is the make-
   or-break item; most MoRs decline it (see prior MoR research). Lead with the
   software-tool positioning, not "trading/signals/strategies".
2. **Tax handling as MoR** — they register/collect/remit VAT *and* issue the
   legally required local invoice (Brazil **NFS-e**, Mexico **CFDI 4.0**,
   CO/CL/PE e-invoices) in each target country, with no local entity from us.
3. **Recurring/subscriptions** — native support for monthly + annual cycles,
   currency per market, retries/dunning.
4. **Country coverage** vs our `PricingRegion` set: BR, MX, CO, CL, PE, AR.
5. **Payout** currency + cadence + fees, and **webhook** events for
   activate / renew / cancel / refund (we need these to provision tiers).

Pick one (or one primary + fallback). Everything below is provider-agnostic
until the adapter, which is provider-specific.

## Architecture fit (already in place)

The billing layer is already provider-abstracted — adding an MoR mirrors the
existing Paddle work:

- `trait BillingProvider` (`backend/src/billing_provider.rs`) — the seam every
  provider implements (checkout + normalized webhook → `BillingEvent`).
- `CheckoutContext` **already carries `region: PricingRegion`** — the routing
  input we need, no plumbing change.
- `BillingEvent` / `ParsedWebhookEvent` — normalized lifecycle; all downstream
  effects (tier provisioning, bot sync, metrics, emails, affiliate/reseller)
  are shared and provider-agnostic via `apply_billing_event`.
- `build_gateway_registry` — provider selection (currently one global provider
  from `PAYMENT_PROVIDER`, with a FastSpring stub already present).
- `detect_pricing_region` (`stripe_payment.rs`) — already classifies requests
  into `PricingRegion::{BrazilBrl, MexicoMxn, ColombiaCop, ChileClp, PeruPen,
  ArgentinaUsd, …}` from IP/locale/timezone headers.

## What to build (once provider chosen)

### 1. Region-based provider routing (the one real architectural change)
Today `build_gateway_registry` picks a single card provider globally. Change the
card-gateway selection to be **region-aware**:

- LatAm regions (`BrazilBrl, MexicoMxn, ColombiaCop, ChileClp, PeruPen,
  ArgentinaUsd`) → the LatAm MoR provider.
- Everything else → Stripe (unchanged).

Cleanest seam: a small `select_card_provider(region) -> Arc<dyn BillingProvider>`
used at checkout creation (we already compute `region` there) and a
provider-tag on each webhook route so inbound MoR webhooks dispatch to the MoR
parser. Keep `PAYMENT_PROVIDER` as the ROW/default selector.

### 2. `LatamMorProvider` implementing `BillingProvider`
Model on `backend/src/paddle_payment.rs`:
- **checkout** — create a hosted MoR checkout for the tier/period/currency;
  return `CheckoutOutcome::Hosted { id, url }`. Pass our `user_id`/`email`/
  `tier`/`billing_period` as MoR metadata (for webhook round-trip), exactly like
  the Paddle `custom_data` pattern.
- **webhook** — verify signature, map provider events → `BillingEvent`
  (`SubscriptionActivated`, `RecurringPaymentSucceeded`, `SubscriptionCanceled`,
  `Refunded`). Reuse the idempotency claim (`try_claim_webhook_event`).
- **commission/revenue basis** — MoR pays out **net of tax + fee**. Use the
  **pre-tax** amount as the commission basis (read the MoR's tax-exclusive
  subtotal, not the gross), consistent with the Stripe (`total - tax`) and
  Paddle (`totals.subtotal`) fixes already in place.

### 3. Pricing / currency
The MoR does its own geo-pricing and tax presentation per market (like Paddle),
so the localized `STRIPE_PRICE_*_{BRL,MXN,…}` tables are **not** used on the MoR
path — configure the equivalent prices in the MoR dashboard. Keep the LatAm
entries in `regional_price_cents` only for display/marketing math.

### 4. Config
- `LATAM_MOR_PROVIDER=dlocal|ebanx`, plus `*_API_KEY` / `*_WEBHOOK_SECRET`.
- New webhook route `/api/payment/webhook/{dlocal|ebanx}` (mirrors the existing
  `/api/payment/webhook/{asaas,mercadopago}` local-rail routes).

## Relationship to existing Asaas / MercadoPago work

Those are payment **gateways** (PIX, boleto, OXXO rails) — they move money but do
**not** discharge VAT/e-invoicing. They can remain as *payment methods presented
inside the MoR checkout* (if the MoR supports them) or be retired on the LatAm
path. They are not a substitute for the MoR's tax role.

## Out of scope / still ours

- **Crypto payments** remain a separate always-on path; the MoR doesn't touch
  them. Crypto-into-LatAm tax obligations remain unsolved by this plan.
- ROW (US/EU/CA/AU) stays on Stripe + Stripe Tax — see
  `STRIPE_TAX_COMPLIANCE.md` for that side's operational checklist.

## Sequence

1. Step 0 acceptance + coverage confirmation → pick provider.
2. Build region routing + `LatamMorProvider` (checkout + webhooks).
3. Sandbox test: LatAm checkout → MoR hosted page → activate webhook → tier
   provisioned; verify a local invoice (NFS-e/CFDI) is issued by the MoR.
4. Verify ROW still routes to Stripe unchanged.
5. Go live per market as the MoR confirms registration is active there.
