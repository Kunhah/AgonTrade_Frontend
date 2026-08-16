# PayPal Payouts — fiat affiliate/reseller/creator payouts

The **fiat** payout rail for partner earnings. It disburses a partner's accrued
USD balance to their PayPal account via PayPal's
[Payouts API](https://developer.paypal.com/docs/payouts/standard/). It is the
money-OUT counterpart to our checkout rails.

Unlike `crypto` and `stripe_connect` (settled by an admin manually pasting a
`tx_ref`), a `paypal` payout is **dispatched programmatically**: an admin action
calls the PayPal API, PayPal emails the recipient, and the money moves from our
PayPal business balance.

## How it works

1. **Partner requests a withdrawal** on their earnings page
   (`/affiliate/earnings`, `/reseller/earnings`), picking **PayPal (fiat)** and
   entering their PayPal email. Min withdrawal is $50; one open request at a time.
   → row in `payout_requests`, `method='paypal'`, `status='pending'`.
2. **Admin dispatches it** — `POST /api/admin/payouts/{id}/send-paypal`.
   Backend calls PayPal Payouts, stores the `payout_batch_id` as `tx_ref`, and
   moves the request to `processing`.
3. **Admin confirms settlement** — `POST /api/admin/payouts/{id}/sync-paypal`
   polls the batch. On PayPal `SUCCESS` → `paid`. On terminal failure
   (`DENIED`/`FAILED`/`RETURNED`/…) → back to `approved` for retry or reject.
   Otherwise it stays `processing`.

Balances are unchanged by all this: `available = lifetime commissions −
committed withdrawals`, where committed = pending/approved/processing/paid.

## Configuration

Set in Dokploy (never commit secrets). Absent the client id/secret the rail is
**dormant** — the PayPal method is simply unavailable and partners fall back to
crypto, exactly as before this rail existed.

| Env var | Required | Notes |
|---|---|---|
| `PAYPAL_CLIENT_ID` | yes | REST app client id (Payouts feature enabled) |
| `PAYPAL_SECRET` | yes | REST app secret |
| `PAYPAL_ENV` | no | `sandbox` (default) or `live`/`production` |

Create the REST app under **PayPal Developer → Apps & Credentials**, and enable
**Payouts** for it (may require account review for live).

## Ops notes (important)

- **Fund the balance.** PayPal Payouts draws from your PayPal **business
  balance** — it does NOT auto-pull from a card/bank. Keep it funded or batches
  fail with `INSUFFICIENT_FUNDS`.
- **Fees.** PayPal charges a per-payout fee; it is not deducted from the
  partner's stated amount here (they receive the full requested USD).
- **Idempotency.** The payout request id is used as PayPal's `sender_batch_id`,
  so re-dispatching the same request is rejected by PayPal.
- **Async settlement.** A dispatched batch is not instantly `paid` — always run
  `sync-paypal` (or check the PayPal dashboard) before treating it as settled.
- **Test in sandbox first** with sandbox business + personal accounts.
