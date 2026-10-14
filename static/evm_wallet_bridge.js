// EpochalQuant EVM wallet bridge.
//
// Sibling to solana_wallet_bridge.js but for EIP-1193 wallets
// (MetaMask, Rabby, Coinbase Wallet, Brave Wallet, Frame, ...).
// Pure EIP-1193 — no wagmi, no viem, no external CDN. The wasm
// frontend owns its own state; this file just lets it talk to the
// provider that the wallet extension already injected on `window`.
//
// Exposed surface:
//   epochalEvm.isAvailable()                 → bool
//   epochalEvm.connect()                     → { address, chain_id_hex, chain_id }
//   epochalEvm.getChainId()                  → { chain_id_hex, chain_id }
//   epochalEvm.switchChain(chain_id_dec)     → { chain_id_hex, chain_id }
//   epochalEvm.signAndSend(txParams)         → { tx_hash }
//   epochalEvm.personalSign(message)         → { signature }
//
// txParams: { to, data, value?, gas?, chainId } — strings; value/gas
// are hex-prefixed wei/gas. The wallet adds `from` from the connected
// account and pops its own confirm UI; we never see the user's key.
//
// All async; throws plain Error objects on failure.

(function () {
  "use strict";

  if (typeof window === "undefined") return;

  // EIP-1193 providers register on `window.ethereum`. Some wallets
  // (Coinbase Wallet, Rabby, Brave) also expose an array of providers
  // via `window.ethereum.providers`. Pick the first one that isn't a
  // sandboxed MetaMask Snap — most setups Just Work with `window.ethereum`.
  function getProvider() {
    const w = window;
    if (!w.ethereum) return null;
    if (Array.isArray(w.ethereum.providers) && w.ethereum.providers.length > 0) {
      // Prefer MetaMask when multiple providers are present (mirrors EIP-5749).
      const mm = w.ethereum.providers.find(function (p) { return p && p.isMetaMask; });
      return mm || w.ethereum.providers[0];
    }
    return w.ethereum;
  }

  function hexToDec(hex) {
    if (typeof hex !== "string") return null;
    const n = parseInt(hex, 16);
    return Number.isFinite(n) ? n : null;
  }

  function decToHex(dec) {
    return "0x" + Number(dec).toString(16);
  }

  async function isAvailable() {
    return Boolean(getProvider());
  }

  async function connect() {
    const provider = getProvider();
    if (!provider) {
      throw new Error("no EVM wallet found — install MetaMask, Rabby, or Coinbase Wallet");
    }
    const accounts = await provider.request({ method: "eth_requestAccounts" });
    if (!Array.isArray(accounts) || accounts.length === 0) {
      throw new Error("wallet connected but returned no accounts");
    }
    const chainIdHex = await provider.request({ method: "eth_chainId" });
    return {
      address: accounts[0],
      chain_id_hex: chainIdHex,
      chain_id: hexToDec(chainIdHex),
    };
  }

  async function getChainId() {
    const provider = getProvider();
    if (!provider) throw new Error("no EVM wallet found");
    const chainIdHex = await provider.request({ method: "eth_chainId" });
    return { chain_id_hex: chainIdHex, chain_id: hexToDec(chainIdHex) };
  }

  // Ask the wallet to switch the active chain. If the chain isn't
  // known to the wallet, MetaMask returns error code 4902 and the
  // caller is expected to add it via `wallet_addEthereumChain` — we
  // don't auto-add here because every supported chain in EpochalQuant
  // is a mainstream network the wallet already knows about. Re-throwing
  // the error gives the Rust side enough info to show a helpful message.
  async function switchChain(chainIdDec) {
    const provider = getProvider();
    if (!provider) throw new Error("no EVM wallet found");
    const chainIdHex = decToHex(chainIdDec);
    await provider.request({
      method: "wallet_switchEthereumChain",
      params: [{ chainId: chainIdHex }],
    });
    return { chain_id_hex: chainIdHex, chain_id: Number(chainIdDec) };
  }

  // Build the `eth_sendTransaction` params object from a plain object.
  // The bot's /api/evm/build-tx returns `{ to, data, value, gas_limit,
  // chain_id }` — we accept that shape directly. `chainId` is informational
  // (wallet should already be on the right chain); if it isn't, the
  // caller should `switchChain` first to avoid the wallet warning.
  async function signAndSend(txParams) {
    const provider = getProvider();
    if (!provider) throw new Error("no EVM wallet found");

    const accounts = await provider.request({ method: "eth_accounts" });
    if (!Array.isArray(accounts) || accounts.length === 0) {
      throw new Error("no wallet account connected — call connect() first");
    }

    const tx = { from: accounts[0] };
    if (txParams.to) tx.to = txParams.to;
    if (txParams.data) tx.data = txParams.data;
    if (txParams.value) tx.value = txParams.value;
    if (txParams.gas) tx.gas = txParams.gas;
    // Some wallets accept `chainId` in the tx object as a guardrail;
    // others ignore it. Pass through when present.
    if (txParams.chainId !== undefined && txParams.chainId !== null) {
      tx.chainId = typeof txParams.chainId === "string"
        ? txParams.chainId
        : decToHex(txParams.chainId);
    }

    const txHash = await provider.request({
      method: "eth_sendTransaction",
      params: [tx],
    });
    if (!txHash) throw new Error("wallet returned no tx hash");
    return { tx_hash: txHash };
  }

  // Optional sign-only path (audit-trail use cases — bot broadcasts).
  // Uses `personal_sign` which prompts the wallet's signature UI and
  // returns an ECDSA-recoverable signature over the message bytes.
  async function personalSign(message) {
    const provider = getProvider();
    if (!provider) throw new Error("no EVM wallet found");
    const accounts = await provider.request({ method: "eth_accounts" });
    if (!Array.isArray(accounts) || accounts.length === 0) {
      throw new Error("no wallet account connected — call connect() first");
    }
    const signature = await provider.request({
      method: "personal_sign",
      params: [message, accounts[0]],
    });
    if (!signature) throw new Error("wallet returned no signature");
    return { signature: signature };
  }

  // EIP-712 structured-data signing (`eth_signTypedData_v4`). `typedData`
  // is the full {types, domain, primaryType, message} object; the wallet
  // shows the fields to the user. Used for Hyperliquid's one-time agent
  // approval. Wallets require domain.chainId to equal the active chain.
  async function signTypedData(typedData) {
    const provider = getProvider();
    if (!provider) throw new Error("no EVM wallet found");
    const accounts = await provider.request({ method: "eth_accounts" });
    if (!Array.isArray(accounts) || accounts.length === 0) {
      throw new Error("no wallet account connected — call connect() first");
    }
    const payload = typeof typedData === "string" ? typedData : JSON.stringify(typedData);
    const signature = await provider.request({
      method: "eth_signTypedData_v4",
      params: [accounts[0], payload],
    });
    if (!signature) throw new Error("wallet returned no signature");
    return { signature: signature };
  }

  window.epochalEvm = {
    isAvailable: isAvailable,
    connect: connect,
    getChainId: getChainId,
    switchChain: switchChain,
    signAndSend: signAndSend,
    personalSign: personalSign,
    signTypedData: signTypedData,
  };
})();
