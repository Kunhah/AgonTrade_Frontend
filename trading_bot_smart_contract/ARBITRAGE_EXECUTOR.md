# ArbitrageExecutor — non-custodial atomic on-chain arbitrage

Replaces the old custodial on-chain path (where the bot held the user's private
key and fired two independent router swaps) with a single atomic, non-custodial
flow.

## Custody model

1. **User keeps custody.** From their own wallet (MetaMask / WalletConnect via
   the dApp) the user does two things, both signed by them:
   - `approve(executor, amount)` on the ERC20 they want arbitraged, and
   - `setAuthorization(true, maxAmountPerTrade)` on the executor — the standing
     opt-in. `setAuthorization(false, 0)` / `revokeAuthorization()` instantly
     turns the operator off.
2. **Operator submits, never custodies.** The bot (the contract `owner`) calls
   `executeArbitrage(user, steps, amountIn, minProfit)`. In one transaction the
   contract pulls `amountIn`, walks the swap cycle across an owner-curated
   **router whitelist**, requires the cycle to end in the same token it started
   (`tokenIn == tokenOut`) and to yield at least `amountIn + minProfit`, takes a
   capped fee on the **profit only**, and returns principal + net profit to the
   user — all before the tx ends.

If the cycle isn't profitable the whole transaction reverts: the user keeps
their tokens and the operator eats the gas. The contract never holds user funds
between transactions, so the user's downside is provably bounded.

## Contracts

- `src/ArbitrageExecutor.sol` — the executor (Ownable + ReentrancyGuard +
  Pausable). Router whitelist, per-user authorization, `executeArbitrage`,
  capped profit fee, `rescueTokens` (dust only — no user funds are ever held).
- `src/libs/RouterSwap.sol` — chain-agnostic, router-parameterized V2 / V3 /
  Curve swap dispatch (the executor passes the whitelisted router per hop, so
  the same bytecode runs on any EVM chain).

## Deploy

```sh
CHAIN=polygon forge script script/ArbitrageExecutor.s.sol \
  --rpc-url "$RPC" --broadcast
```

Reads `script/config/arb-<chain>.json`:

```json
{
  "feeRecipient": "0x...",
  "feeBps": 1000,
  "routers": ["0x...uniV3", "0x...quickswapV2", "0x...sushiV2"],
  "kinds":   [1, 0, 0],
  "labels":  ["UniswapV3", "QuickSwap", "SushiSwap"]
}
```

`kinds` map to `RouterSwap.Kind`: `0 = UniswapV2`, `1 = UniswapV3`, `2 = Curve`.
The broadcasting EOA becomes the operator/owner.

## Wiring the bot (operator side)

`Arbitrage_Bot` reads an optional `ARB_ATOMIC_EXECUTOR` env var (a JSON
`ArbExecutorConfig`). When set, any opportunity whose **both** legs are
whitelisted routers runs as one atomic `executeArbitrage` tx instead of two
separate legs.

```json
{
  "chain_id": 137,
  "rpc_url": "https://polygon-rpc.com",
  "operator_private_key": "0x...",       // the contract owner; pays gas only
  "executor_address": "0x...",            // deployed ArbitrageExecutor
  "user_address": "0x...",                // the funded, authorized wallet
  "gas_limit": 600000,
  "tokens": [
    { "symbol": "USDC", "address": "0x...", "decimals": 6 },
    { "symbol": "WETH", "address": "0x...", "decimals": 18 }
  ],
  "routers": [
    { "dex": "QuickSwap", "address": "0x...", "kind": "UniswapV2" },
    { "dex": "SushiSwap", "address": "0x...", "kind": "UniswapV2" },
    { "dex": "UniswapV3", "address": "0x...", "kind": "UniswapV3", "fee": 500 }
  ],
  "mev_protection": null
}
```

`dex` names must match the `ExchangeId` the opportunities carry. Curve legs are
not auto-built (they need explicit coin indices) — such pairs fall back to the
normal path.

## Wiring the dApp (user side)

`Arbitrage_Fullstack/arbitrage` exposes `/dapp`. Public env:

```
NEXT_PUBLIC_ARB_CHAIN_ID=137
NEXT_PUBLIC_ARB_RPC_URL=https://polygon-rpc.com
NEXT_PUBLIC_ARB_EXECUTOR_ADDRESS=0x...
NEXT_PUBLIC_WALLETCONNECT_PROJECT_ID=...        # for WalletConnect
NEXT_PUBLIC_ARB_TOKENS=[{"symbol":"USDC","address":"0x...","decimals":6}]
```

The page connects the wallet, sends the `approve` + `setAuthorization`
transactions, then mirrors the authorization to the app DB via
`POST /api/wallet/authorize` (bookkeeping only — the chain is the source of
truth).

## Tests

```sh
forge test --match-contract ArbitrageExecutorTest
```
