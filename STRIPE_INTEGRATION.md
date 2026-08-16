# Stripe Payment Integration Guide

## Current Status

The Stripe payment integration has been **fully implemented** but is currently **disabled** to allow fast build times. All code is ready to use - it just needs to be enabled.

## Pricing Tiers Configured

| Tier | Monthly Price | Annual Price (15% off) | Bots | Simulations | Backtests/Day |
|------|--------------|----------------------|------|-------------|---------------|
| Free | $0 | $0 | 1 | 2 | 2 |
| Basic | $29 | $295.80/year | 3 | 10 | 10 |
| Pro | $79 | $805.80/year | 10 | 50 | 50 |
| Advanced | $149 | $1,519.80/year | 25 | 200 | 200 |
| VIP | $299 | $3,052.20/year | 50 | 1000 | 1000 |
| Fund | $499 | $5,098.20/year | 100 | 5000 | 5000 |
| Enterprise | Custom | Custom | Unlimited | Custom | Custom |

### Tier Mapping (Backend Database)
- Free = tier 0
- Basic = tier 1
- Pro = tier 2
- Advanced = tier 3
- VIP = tier 4
- Fund = tier 5
- Enterprise = tier 6

## How to Enable Stripe Integration

### Step 1: Get Your Stripe Keys

1. Create a Stripe account at https://stripe.com
2. Get your **Secret Key** from the Stripe Dashboard (Developers > API keys)
3. Get your **Webhook Secret** (Developers > Webhooks)

### Step 2: Set Environment Variables

Add these to your Replit Secrets:

```bash
STRIPE_SECRET_KEY=sk_live_...  # or sk_test_... for testing
STRIPE_WEBHOOK_SECRET=whsec_...
```

### Step 3: Enable Stripe in the Code

1. **Uncomment the Stripe dependency in `Cargo.toml`:**

```toml
# Change this:
# async-stripe = { version = "0.39", features = ["checkout", "webhook-events", "runtime-tokio-hyper-rustls"] }

# To this:
async-stripe = { version = "0.39", features = ["checkout", "webhook-events", "runtime-tokio-hyper-rustls"] }
```

2. **Uncomment Stripe module in `src/main.rs`:**

```rust
// Change this:
// mod stripe_payment;
// use stripe_payment::StripeService;

// To this:
mod stripe_payment;
use stripe_payment::StripeService;
```

3. **Replace placeholder routes in `src/main.rs`:**

Find the section with:
```rust
// Stripe payment routes (placeholder - enable in src/stripe_payment.rs)
.route("/api/payment/create-checkout", post(stripe_placeholder))
.route("/api/payment/webhook", post(stripe_placeholder))
.route("/payment/success", get(stripe_placeholder))
.route("/payment/cancel", get(stripe_placeholder))
```

Replace with:
```rust
// Stripe payment routes
.route("/api/payment/create-checkout", post(stripe_payment::create_checkout_session))
.route("/api/payment/webhook", post(stripe_payment::handle_webhook))
.route("/payment/success", get(stripe_payment::payment_success))
.route("/payment/cancel", get(stripe_payment::payment_cancel))
```

4. **Add back the Stripe service initialization** in `src/main.rs`:

Add this after `let api_client = Arc::new(ApiClient::new(backend_url));`:

```rust
// Initialize Stripe service
let stripe_service = Arc::new(
    StripeService::new()
        .expect("Failed to initialize Stripe service. Check STRIPE_SECRET_KEY environment variable.")
);
```

5. **Update the Extension layer** at the end of the router setup:

```rust
// Change this:
.layer(Extension(api_client))
.layer(CorsLayer::permissive());

// To this:
.layer(Extension(api_client))
.layer(Extension(stripe_service))
.layer(CorsLayer::permissive());
```

6. **Remove the stripe_placeholder function** from the end of `src/main.rs`

### Step 4: Build the Application

⚠️ **Important**: The first build with Stripe will take 10-15 minutes due to the large `async-stripe` dependency tree. Subsequent builds will be fast (30 seconds).

```bash
cargo build --release --bin frontend
```

### Step 5: Configure Stripe Webhook

1. In your Stripe Dashboard, go to Developers > Webhooks
2. Add an endpoint URL: `https://your-replit-domain.repl.co/api/payment/webhook`
3. Select these events to listen for:
   - `checkout.session.completed`
   - `customer.subscription.deleted`
4. Copy the webhook signing secret to your `STRIPE_WEBHOOK_SECRET` environment variable

### Step 6: Test the Integration

1. Click "Get Started" on any pricing tier (except Free and Enterprise)
2. You'll be redirected to Stripe Checkout
3. Use Stripe test cards: `4242 4242 4242 4242` (any future date, any CVC)
4. After successful payment, the webhook will update the user's tier

## What's Already Implemented

### Frontend (`static/index.html`)
- ✅ 6 pricing tiers with monthly/annual toggle
- ✅ Stripe Checkout buttons on pricing cards
- ✅ JavaScript to create checkout sessions
- ✅ Success/cancel redirect handlers
- ✅ Modern glassmorphic UI design

### Backend (`src/stripe_payment.rs`)
- ✅ Stripe Checkout session creation
- ✅ Monthly and annual billing with 15% annual discount
- ✅ Webhook event handling
- ✅ Tier metadata tracking
- ✅ Multiple payment methods support
- ✅ Subscription management

### Payment Flow
1. User clicks "Get Started" on a pricing tier
2. Frontend calls `/api/payment/create-checkout` with tier and billing period
3. Backend creates Stripe Checkout session with correct pricing
4. User redirects to Stripe to complete payment
5. Stripe sends webhook to `/api/payment/webhook` on success
6. Backend verifies the webhook signature, claims the event_id for idempotency, and updates the user tier (see `handle_webhook` in `backend/src/stripe_payment.rs`)
7. User redirects back to dashboard with upgraded account

## Database Integration

The webhook handler persists tier upgrades via `auth_service.set_subscription_tier_by_email` and mirrors the change to the bot via `bot_user_sync.set_subscription_tier_by_email`. Event-level idempotency is provided by the `stripe_webhook_events` table (see `BusinessMetricsService::try_claim_webhook_event` / `release_webhook_event`): on any Stripe retry of the same `event_id`, the handler short-circuits with `200 OK` instead of re-running side effects (tier set, emails, affiliate payouts, metric deltas). If downstream processing fails, the claim is released so Stripe's next retry can re-process the event.

## Security Notes

- ✅ Stripe webhook signatures are verified
- ✅ Webhook events are deduplicated by `event_id` (at-most-once side effects)
- ✅ API keys are stored in environment variables
- ✅ HTTPS is enforced for production
- ✅ No sensitive data stored in frontend
- ✅ PCI compliance handled by Stripe

## Support

For issues:
1. Check Stripe Dashboard logs (Developers > Logs)
2. Check webhook delivery status (Developers > Webhooks)
3. Verify environment variables are set correctly
4. Check application logs for errors

## Next Steps

1. Set up Stripe account and get API keys
2. Follow the "How to Enable" steps above
3. Test with Stripe test mode first
4. Switch to live mode when ready for production
5. Integrate database updates in webhook handler
6. Add subscription management UI in dashboard

---

**Note**: The Stripe integration code is production-ready and follows best practices. It just needs to be enabled and configured with your Stripe account.
