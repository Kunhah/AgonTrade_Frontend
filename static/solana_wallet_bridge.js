// AgonTrade Solana wallet bridge.
//
// Exposes a tiny `window.epochalSolana` API that the wasm frontend
// calls into. We can't talk to Phantom directly from wasm-bindgen
// because Phantom's `signTransaction` / `signAndSendTransaction` need
// a real `@solana/web3.js` Transaction object, not raw bytes. This
// file is the smallest possible JS to bridge that gap.
//
// We load `@solana/web3.js` lazily on first use so it doesn't tax the
// initial page paint of users who never visit the Solana dashboard.
//
// Three exposed functions:
//   epochalSolana.isAvailable()          → bool
//   epochalSolana.connect()              → { pubkey } | throws
//   epochalSolana.signAndSend(base64)    → { signature } | throws
//   epochalSolana.signMessage(text)      → { signature_hex } | throws
//
// All async; throws plain Error objects on failure.

(function () {
  "use strict";

  if (typeof window === "undefined") return;

  // Pinned UMD/IIFE bundle of @solana/web3.js. The library exposes the
  // `solanaWeb3` global once loaded. Pin to a known version so a CDN
  // hijack can't push a different bundle.
  const WEB3_URL = "https://unpkg.com/@solana/web3.js@1.95.4/lib/index.iife.min.js";

  let _web3Promise = null;
  function loadWeb3() {
    if (window.solanaWeb3) return Promise.resolve(window.solanaWeb3);
    if (_web3Promise) return _web3Promise;
    _web3Promise = new Promise(function (resolve, reject) {
      const s = document.createElement("script");
      s.src = WEB3_URL;
      s.async = true;
      s.crossOrigin = "anonymous";
      s.onload = function () {
        if (window.solanaWeb3) resolve(window.solanaWeb3);
        else reject(new Error("solana-web3.js loaded but global missing"));
      };
      s.onerror = function () {
        _web3Promise = null;
        reject(new Error("failed to load @solana/web3.js from " + WEB3_URL));
      };
      document.head.appendChild(s);
    });
    return _web3Promise;
  }

  // Locate any Solana wallet that exposes a Wallet-Standard-ish API.
  // Phantom is the dominant one; Backpack and Solflare follow the same
  // shape on `window.solana`. Some wallets only register under
  // `window.phantom.solana` — we check both.
  function getProvider() {
    const w = window;
    // Each wallet's own handle first, then the shared `window.solana` slot
    // (whichever wallet claimed it). Brave's built-in wallet is included.
    const candidates = [
      w.phantom && w.phantom.solana,
      w.backpack,
      w.solflare,
      w.braveSolana,
      w.solana,
    ];
    for (let i = 0; i < candidates.length; i++) {
      const p = candidates[i];
      if (p && typeof p.connect === "function") return p;
    }
    return null;
  }

  function base64ToBytes(b64) {
    const bin = atob(b64);
    const len = bin.length;
    const out = new Uint8Array(len);
    for (let i = 0; i < len; i++) out[i] = bin.charCodeAt(i);
    return out;
  }

  async function isAvailable() {
    return Boolean(getProvider());
  }

  async function connect() {
    const provider = getProvider();
    if (!provider) {
      throw new Error("no Solana wallet found — install Phantom, Backpack, or Solflare");
    }
    const resp = await provider.connect();
    // Phantom returns { publicKey: PublicKey }; Backpack returns the
    // same shape. PublicKey has a `toString()` that base58-encodes.
    const pk = resp && resp.publicKey ? resp.publicKey : provider.publicKey;
    if (!pk) throw new Error("wallet connected but did not return a public key");
    return { pubkey: pk.toString() };
  }

  async function signAndSend(unsignedTxBase64) {
    const provider = getProvider();
    if (!provider) throw new Error("no Solana wallet found");
    const web3 = await loadWeb3();

    const bytes = base64ToBytes(unsignedTxBase64);

    // Try VersionedTransaction first (forward-compatible), fall back to
    // legacy Transaction. The bot today builds legacy txs, but if it
    // ever switches the deserialiser auto-picks.
    let tx;
    try {
      tx = web3.VersionedTransaction.deserialize(bytes);
    } catch (_) {
      tx = web3.Transaction.from(bytes);
    }

    // `signAndSendTransaction` is supported by all current Phantom-
    // compatible wallets. It pops the wallet's confirmation UI, signs,
    // and broadcasts via the wallet's RPC. Returns `{ signature }`.
    const result = await provider.signAndSendTransaction(tx);
    if (!result || !result.signature) {
      throw new Error("wallet returned no signature");
    }
    return { signature: result.signature };
  }

  // Sign only — used when we want the bot to broadcast (audit trail).
  async function signOnly(unsignedTxBase64) {
    const provider = getProvider();
    if (!provider) throw new Error("no Solana wallet found");
    const web3 = await loadWeb3();
    const bytes = base64ToBytes(unsignedTxBase64);
    let tx;
    try {
      tx = web3.VersionedTransaction.deserialize(bytes);
    } catch (_) {
      tx = web3.Transaction.from(bytes);
    }
    const signed = await provider.signTransaction(tx);
    const serialized = signed.serialize();
    // base64-encode the signed bytes for transport back to the bot.
    let bin = "";
    for (let i = 0; i < serialized.length; i++) bin += String.fromCharCode(serialized[i]);
    return { signed_tx_base64: btoa(bin) };
  }

  // Sign a plain text message (no transaction, nothing is sent on-chain).
  // The wallet shows the text and signs its UTF-8 bytes. Returns the 64-byte
  // Ed25519 signature as hex.
  async function signMessage(text) {
    const provider = getProvider();
    if (!provider) throw new Error("no Solana wallet found");
    if (typeof provider.signMessage !== "function") {
      throw new Error("this wallet cannot sign messages");
    }
    const bytes = new TextEncoder().encode(text);
    const result = await provider.signMessage(bytes, "utf8");
    const sig = result && result.signature ? result.signature : result;
    if (!sig || sig.length !== 64) throw new Error("wallet returned no signature");
    let hex = "";
    for (let i = 0; i < sig.length; i++) hex += sig[i].toString(16).padStart(2, "0");
    return { signature_hex: hex };
  }

  window.epochalSolana = {
    isAvailable: isAvailable,
    connect: connect,
    signAndSend: signAndSend,
    signOnly: signOnly,
    signMessage: signMessage,
  };
})();
