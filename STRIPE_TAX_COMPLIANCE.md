# Stripe Tax Compliance

This document covers the tax-compliance setup for EpochalQuant's Stripe billing.

**Model chosen:** Full **Stripe Tax** (automatic calculation, collection, and
reporting), **tax-exclusive** everywhere (tax is added on top of the displayed
price, in every region).

## What the code does

`backend/src/stripe_payment.rs` enables Stripe Tax on every Checkout Session it
creates, via the `apply_stripe_tax()` helper. It is wired into:

- `stripe_create_checkout()` — the main subscription checkout (monthly, annual,
  annual-installments) across all pricing regions.
- `create_reseller_bulk_checkout_session()` — one-time reseller license packs.

`apply_stripe_tax()` sets three things on the session:

| Field | Value | Why |
|-------|-------|-----|
| `automatic_tax.enabled` | `true` | Stripe computes, collects, and reports the correct sales tax / VAT / GST per jurisdiction. |
| `billing_address_collection` | `Required` | The buyer's address is the location input Stripe Tax needs. For new customers, the collected address is saved to the Customer so renewal invoices recalculate tax. |
| `tax_id_collection.enabled` | `true` | Lets B2B buyers enter a VAT/GST/Tax ID, enabling EU reverse-charge and similar exemptions. |

**Tax behavior (exclusive):** tax is added on top of the price.

- Inline `price_data` line items (annual-installments and reseller packs) set
  `tax_behavior = Exclusive` directly in code.
- The **normal subscription path uses existing Stripe Price objects** (the
  `STRIPE_PRICE_*` env vars). `tax_behavior` **cannot** be overridden at
  checkout — it must be set to `exclusive` on each Price (see below).

## Required Stripe Dashboard configuration

⚠️ **Without these, `automatic_tax` makes Checkout fail** with errors like
*"automatic tax requires an origin address"* or *"missing tax registration"*.
The code change alone is not sufficient.

### 1. Origin address — Settings → Tax
Set your business origin address. This is where Stripe sources the supply from
and is mandatory for automatic tax.

### 2. Tax registrations — Settings → Tax → Registrations
Add a registration for **every jurisdiction where you are obligated to
collect** (e.g. EU OSS, UK VAT, each US state where you have nexus,
Australia GST, Canada GST/HST, and the LatAm regions you price in: BR, MX, CO,
CL, PE). Stripe only collects tax in jurisdictions you've registered. Consult
your accountant on where you have a registration obligation — registering
where you have no nexus over-collects; missing a jurisdiction under-collects.

### 3. Default product tax code — Settings → Tax
Set the account default to a SaaS code, typically
**`txcd_10103001` (Software as a service — B2B/B2C, electronically supplied)**.
Confirm the exact code with your accountant; SaaS is taxed differently across
jurisdictions and the code drives the rate.

### 4. `tax_behavior = exclusive` on every Price
For each `STRIPE_PRICE_*` Price (all tiers × billing periods × currencies),
set the Price's tax behavior to **exclusive**. Tax behavior is immutable once
set on a Price — if a Price was created without it, create a new Price and
update the corresponding `STRIPE_PRICE_*` env var.

To audit/patch via API:
```bash
# Inspect
stripe prices retrieve price_xxx

# Tax behavior can only be set at creation. To fix an existing price,
# create a replacement with the same product/amount/currency/recurring:
stripe prices create \
  --product=prod_xxx --currency=usd --unit-amount=2770 \
  -d "recurring[interval]"=month \
  --tax-behavior=exclusive
```

### 5. Enable Stripe Tax
Settings → Tax → toggle Stripe Tax **on**. (Pricing: ~0.5% per transaction
where tax is calculated.)

## Invoices & reporting

- Stripe attaches the tax breakdown to each Invoice automatically; the existing
  `InvoicePaid` / `InvoicePaymentSucceeded` webhook handling is unaffected
  (`invoice.total` already includes tax; `invoice.amount_paid` is the gross).
- **If you record net revenue for accounting/affiliate payouts**, note that
  `amount_paid`/`total` now include tax. Affiliate commission and business
  metrics are computed from `monthly_amount_decimal` metadata (set from the
  pre-tax price), so payouts are unaffected — but verify any downstream report
  that reads `invoice.total` does not treat tax as revenue.
- Filing: Stripe Dashboard → Tax → Registrations & Reports, or integrate
  Stripe Tax filing partners. Stripe does **not** file/remit for you by
  default — it produces the reports; you (or a partner like TaxJar/Avalara via
  Stripe) file.

## Things NOT covered by this change

- **Crypto payments** (`crypto_payment.rs`) and **zero-amount / fully-discounted
  checkouts** bypass Stripe and therefore Stripe Tax. If crypto sales create a
  tax obligation, that must be handled separately (manual accrual or a separate
  tax engine).
- **Reverse charge correctness** depends on buyers entering a valid Tax ID;
  Stripe validates format and (for some jurisdictions) the registry.

## Test plan (Stripe test mode)

1. Set test-mode origin address + a couple of test registrations (e.g. a US
   state and EU OSS) and toggle Stripe Tax on in test mode.
2. Checkout from an EU country → expect VAT added on top, Tax ID field shown,
   valid VAT ID → reverse charge (tax → 0).
3. Checkout from a registered US state → expect state sales tax added; from an
   unregistered state → expect $0 tax.
4. Confirm the resulting Invoice shows a tax line and `invoice.total` =
   price + tax.
5. Verify tier provisioning still fires (webhook `checkout.session.completed`).
