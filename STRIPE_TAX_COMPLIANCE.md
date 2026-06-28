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

---

# Full compliance checklist (Stripe as Merchant of Record = YOU)

We chose to stay on Stripe rather than a Merchant-of-Record (Paddle). That means
**we are the seller of record** and carry the registration, filing, remittance,
invoicing, and record-keeping obligations ourselves. Stripe Tax *calculates and
collects*; it does **not** register or file for us. This section is the
authoritative "will compliance be a problem?" checklist. Items are tagged:

- ✅ **code** — handled in this repo
- ⚙️ **ops** — you must do it in the Stripe Dashboard or with your accountant;
  no code can do it for you
- ⚠️ **decision** — a business/legal choice that affects code or markets

## A. Registration, filing & remittance — ⚙️ ops (the big one)

Stripe Tax does not file or remit. You must:

1. Register for VAT/GST/sales-tax in every jurisdiction where you cross a
   threshold (EU OSS, UK, each US state with economic nexus, AU, CA, etc.).
2. Add each registration in **Settings → Tax → Registrations** so Stripe starts
   collecting there. Stripe only collects where you've registered; everywhere
   else it charges **$0 and stays silent** — so missing a registration looks
   fine at checkout but accrues a liability.
3. File and remit on each jurisdiction's schedule — yourself, or via a Stripe
   filing partner (e.g. Taxually/Marosa in the Dashboard) or TaxJar/Avalara.
4. Turn on **Stripe Tax threshold monitoring** (Settings → Tax → Monitoring) so
   Stripe alerts you as you approach a registration obligation in a new
   jurisdiction. Without this you won't know when you've created a new duty.

## B. Latin-America coverage gap — ⚠️ decision + ⚙️ ops (CRITICAL)

Our pricing tables localize into **BRL, MXN, COP, CLP, PEN, and Argentina**.
Stripe Tax's supported-country list does **not** match that footprint:

| Region we price | Stripe Tax calculation? | Note |
|---|---|---|
| Mexico (MXN) | ✅ supported | Full support requires a MX presence; otherwise remote-seller rules apply |
| Colombia (COP) | ✅ supported | Remote seller, no physical presence |
| Chile (CLP) | ✅ supported | Remote seller, no physical presence |
| Peru (PEN) | ✅ supported | Remote seller, no physical presence |
| **Brazil (BRL)** | ❌ **not supported** | Stripe Tax cannot calculate; Brazil also requires **nota fiscal** e-invoicing |
| **Argentina** | ❌ **not supported** | Stripe Tax cannot calculate |

Consequences if unaddressed:

- For **Brazil & Argentina**, `automatic_tax` will charge **$0 tax** while we
  may still owe local tax and (Brazil) issue **nota fiscal**. We are selling
  into those markets with no tax handling.
- Even where Stripe Tax calculates (MX/CO/CL/PE), it does **not** produce the
  local **CFDI (Mexico)** / e-invoices those countries legally require, and does
  not file.

**Decision required.** Options, roughly in order of safety:
  1. Disable BRL/ARS local pricing and bill those customers in USD with a clear
     foreign-seller stance (simplest; reduces local exposure).
  2. Keep local pricing only for MX/CO/CL/PE, register there, and add a local
     e-invoicing provider for CFDI / nota fiscal.
  3. Route LatAm through a Merchant-of-Record (Paddle/local rails — see
     `project_asaas_brazil_gateway` work) and keep Stripe for the rest.
  Until one is chosen, treat LatAm local-currency sales as **non-compliant**.

## C. Consumer price display (EU/UK B2C) — ⚠️ decision

We chose **tax-exclusive everywhere**. EU and UK consumer-protection law
requires prices shown to **consumers** to be **VAT-inclusive** (the all-in price
must be displayed before checkout). Tax-exclusive display to EU/UK B2C buyers is
a display-compliance risk.

- ✅ code — interim mitigation shipped: the pricing page legal note now states
  prices exclude tax and tax is added at checkout (`pricing.billing_note`,
  localized en/pt/es). This is the minimum honest disclosure and is generally
  acceptable for **B2B**.
- ⚠️ decision — for strict EU/UK **B2C** compliance, switch those regions to
  **tax-inclusive** display + `tax_behavior = inclusive` on EU/UK Prices (the
  "mixed" model: inclusive in VAT regions, exclusive in the US). Say the word and
  I'll wire region-aware tax behavior + inclusive price display.

## D. Refunds & credit notes — ⚙️ ops + ✅ code

- ✅ code — `charge.refunded` is handled for our internal accounting
  (`EventType::ChargeRefunded` → `BillingEvent::Refunded`).
- ⚙️ ops — for **tax** to reverse correctly, refunds must be issued as a
  **Credit Note** (Invoicing → Credit notes) or a reversal tax transaction, not
  only a raw charge refund. A raw refund leaves the collected tax on the Stripe
  Tax report, overstating your liability. Stripe also recommends **fully**
  reversing and re-creating rather than refunding a partial tax amount, so total
  tax stays proportional to the subtotal.

## E. Invoices & receipts — ⚙️ ops

- Stripe auto-creates an Invoice per subscription charge with the tax breakdown.
  Enable **hosted invoice page + PDF + email receipts** (Settings → Invoicing /
  Customer emails) so customers receive a compliant tax invoice.
- Confirm invoices include your legal entity name, address, and tax IDs
  (Settings → Invoice template) — required fields vary by jurisdiction.

## F. B2B reverse charge — ✅ code + ⚙️ ops

- ✅ code — `tax_id_collection` is enabled, so business buyers can enter a
  VAT/GST ID and qualify for reverse charge.
- ⚙️ ops — reverse charge only applies once Stripe validates the ID; encourage
  business customers to enter it. Nothing else to build.

## G. Record retention — ⚙️ ops

Most jurisdictions require retaining tax records/invoices for 5–10 years. Stripe
stores them, but export periodic backups (Tax → Reports) to satisfy retention
independent of the Stripe account.

## H. Out of Stripe Tax scope — ⚙️ ops

- **Crypto payments** and **zero-amount / fully-discounted checkouts** bypass
  Stripe entirely → no tax is computed or recorded. If crypto sales create a tax
  obligation, accrue it manually or via a separate engine.

## Bottom line

Code is ready for compliant Stripe Tax operation in **supported** markets. The
remaining blockers are operational/decision, not code:
- ⚙️ Register + enable monitoring + file (Section A) — required before going
  live anywhere you have nexus.
- ⚠️ Resolve the **Brazil/Argentina** (and broader LatAm e-invoicing) gap
  (Section B) — the highest compliance risk given current pricing.
- ⚠️ Decide EU/UK B2C inclusive display (Section C).
- ⚙️ Issue refunds as credit notes; enable invoice emails (Sections D, E).
