#!/usr/bin/env python3
"""Daily history of Uniswap v3 pools on Ethereum, for the Model lab's LP replay.

Writes static/data/lp_pools.json (served at /static/data/lp_pools.json). Rerun
it to extend the file: it reads the last day already written and fetches only
the days after it.

What is recorded, per pool and UTC day (state at the day's last block):

* the pool price (sqrtPriceX96), as quote per base;
* the fee growth since the previous day, from feeGrowthGlobal0X128 and
  feeGrowthGlobal1X128. Uniswap's own counters of fees earned per unit of
  in-range liquidity. A position that stays in range earns exactly
  L * growth. So the day's fee yield of a *full-range* position is

      y = (dg0 * sqrtP^2 + dg1) / (2 * sqrtP)          (raw units; decimals cancel)

  and a narrower range earns y times its capital efficiency while in range.
  No TVL, volume or liquidity estimate is involved.

Source: any Ethereum archive JSON-RPC (default: the free eth.drpc.org endpoint,
which caps batches at three calls and rate-limits, hence the pacing and
retries). Every pool is read in one Multicall2 tryAggregate per day, so a full
build from May 2021 is about 2,000 calls; an update is one per new day. Raw
answers are cached in scripts/.cache/lp_raw.jsonl so an interrupted build
resumes where it stopped.

    python3 scripts/build_lp_pools.py                 # build or extend
    python3 scripts/build_lp_pools.py --derive-only   # rewrite from the cache, no RPC
    LP_RPC_URL=https://... python3 scripts/build_lp_pools.py
"""

import datetime as dt
import json
import os
import sys
import time
import urllib.error
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "static", "data", "lp_pools.json")
CACHE = os.path.join(ROOT, "scripts", ".cache", "lp_raw.jsonl")
RPC = os.environ.get("LP_RPC_URL", "https://eth.drpc.org")
BATCH = 3
PACE_S = 0.4

MULTICALL2 = "0x5BA1e12693Dc8F9c48aAD8770482f4739bEeD696"
SLOT0, FG0, FG1, BLOCK_TS = "0x3850c7bd", "0xf3058399", "0x46141319", "0x0f28c97d"
FIRST_DAY = dt.date(2021, 5, 10)  # Uniswap v3 launched 2021-05-05
M256 = 2**256

# base/quote: the price is quote per base. quote_usd: "stable" counts the
# quote as $1 (USDC, USDT); "eth" prices it from the USDC/WETH 0.05% pool on
# the same day.
POOLS = [
    dict(id="usdc_weth_005", name="USDC/WETH 0.05%", address="0x88e6A0c2dDD26FEEb64F039a2c41296FcB3f5640",
         t0=("USDC", 6), t1=("WETH", 18), fee_bps=5, base=1, quote_usd="stable"),
    dict(id="usdc_weth_030", name="USDC/WETH 0.3%", address="0x8ad599c3A0ff1De082011EFDDc58f1908eb6e6D8",
         t0=("USDC", 6), t1=("WETH", 18), fee_bps=30, base=1, quote_usd="stable"),
    dict(id="weth_usdt_030", name="WETH/USDT 0.3%", address="0x4e68Ccd3E89f51C3074ca5072bbAC773960dFa36",
         t0=("WETH", 18), t1=("USDT", 6), fee_bps=30, base=0, quote_usd="stable"),
    dict(id="wbtc_weth_005", name="WBTC/WETH 0.05%", address="0x4585FE77225b41b697C938B018E2Ac67Ac5a20c0",
         t0=("WBTC", 8), t1=("WETH", 18), fee_bps=5, base=0, quote_usd="eth"),
    dict(id="wbtc_weth_030", name="WBTC/WETH 0.3%", address="0xCBCdF9626bC03E24f779434178A73a0B4bad62eD",
         t0=("WBTC", 8), t1=("WETH", 18), fee_bps=30, base=0, quote_usd="eth"),
    # Fetched but not published. 77% of its fee growth since 2021 came from ten
    # days when the price sat where almost no liquidity was, so fees per unit of
    # liquidity spiked. A real position would have diluted those moments with its
    # own liquidity, which the small-position model ignores, so a +/-2% range
    # showed +156% that no position earned. Stable pools need tick-level data.
    dict(id="usdc_usdt_001", name="USDC/USDT 0.01%", address="0x3416cF6C708Da44DB2624D63ea0AAef7113527C6",
         t0=("USDC", 6), t1=("USDT", 6), fee_bps=1, base=0, quote_usd="stable", publish=False),
]

# ─────────────────────────────── RPC ───────────────────────────────

def post(body):
    wait = 2.0
    for attempt in range(10):
        req = urllib.request.Request(RPC, data=json.dumps(body).encode(),
                                     headers={"content-type": "application/json", "user-agent": "agontrade-lp-build"})
        try:
            with urllib.request.urlopen(req, timeout=60) as r:
                out = json.load(r)
            time.sleep(PACE_S)
            return out
        except (urllib.error.URLError, TimeoutError, ConnectionError) as e:
            code = getattr(e, "code", None)
            print(f"  rpc {code or e} - retry in {wait:.0f}s", file=sys.stderr)
            time.sleep(wait)
            wait = min(wait * 2, 120)
    raise RuntimeError("RPC kept failing")


def word(n):
    return n.to_bytes(32, "big")


def enc_try_aggregate(calls):
    """tryAggregate(false, (address,bytes)[])"""
    elems = []
    for addr, data in calls:
        d = bytes.fromhex(data[2:])
        padded = d + b"\0" * ((32 - len(d) % 32) % 32)
        elems.append(bytes(12) + bytes.fromhex(addr[2:]) + word(64) + word(len(d)) + padded)
    offsets, cur = [], 32 * len(elems)
    for e in elems:
        offsets.append(word(cur))
        cur += len(e)
    arr = word(len(elems)) + b"".join(offsets) + b"".join(elems)
    return "0xbce38bd7" + (word(0) + word(64) + arr).hex()


def dec_try_aggregate(hexdata):
    """-> [(success, bytes)]"""
    b = bytes.fromhex(hexdata[2:])
    base = int.from_bytes(b[0:32], "big")
    n = int.from_bytes(b[base:base + 32], "big")
    out = []
    for i in range(n):
        o = base + 32 + int.from_bytes(b[base + 32 + 32 * i: base + 64 + 32 * i], "big")
        ok = int.from_bytes(b[o:o + 32], "big") == 1
        p = o + int.from_bytes(b[o + 32:o + 64], "big")
        ln = int.from_bytes(b[p:p + 32], "big")
        out.append((ok, b[p + 32:p + 32 + ln]))
    return out


def block_anchors(latest):
    nums = list(range(12_300_000, latest, 250_000)) + [latest]
    ts = {}
    for i in range(0, len(nums), BATCH):
        res = post([{"jsonrpc": "2.0", "id": k, "method": "eth_getBlockByNumber", "params": [hex(x), False]}
                    for k, x in enumerate(nums[i:i + BATCH])])
        for r in res:
            blk = r["result"]
            ts[int(blk["number"], 16)] = int(blk["timestamp"], 16)
    return sorted(ts.items())


def block_at(anchors, t):
    for (b0, t0), (b1, t1) in zip(anchors, anchors[1:]):
        if t0 <= t <= t1:
            return int(b0 + (t - t0) * (b1 - b0) / (t1 - t0))
    return anchors[-1][0]

# ─────────────────────────────── fetch ───────────────────────────────

def day_end_ts(day):
    return int(dt.datetime(day.year, day.month, day.day, tzinfo=dt.timezone.utc).timestamp()) + 86_399


def read_cache():
    raw = {}
    if os.path.exists(CACHE):
        with open(CACHE) as f:
            for line in f:
                r = json.loads(line)
                raw[r["day"]] = r
    return raw


def fetch_days(days, anchors, raw):
    todo = [d for d in days if d.isoformat() not in raw]
    print(f"{len(todo)} days to fetch ({len(days) - len(todo)} cached)", file=sys.stderr)
    calls = [(MULTICALL2, BLOCK_TS)]
    for p in POOLS:
        calls += [(p["address"], SLOT0), (p["address"], FG0), (p["address"], FG1)]
    data = enc_try_aggregate(calls)
    os.makedirs(os.path.dirname(CACHE), exist_ok=True)
    with open(CACHE, "a") as cache:
        for i in range(0, len(todo), BATCH):
            chunk = todo[i:i + BATCH]
            body = [{"jsonrpc": "2.0", "id": k, "method": "eth_call",
                     "params": [{"to": MULTICALL2, "data": data}, hex(block_at(anchors, day_end_ts(d)))]}
                    for k, d in enumerate(chunk)]
            for r in post(body):
                d = chunk[r["id"]]
                if "result" not in r:
                    print(f"  {d}: {r.get('error')}", file=sys.stderr)
                    continue
                res = dec_try_aggregate(r["result"])
                rec = {"day": d.isoformat(), "block_ts": int.from_bytes(res[0][1], "big"), "pools": {}}
                for j, p in enumerate(POOLS):
                    s0, g0, g1 = res[1 + 3 * j: 4 + 3 * j]
                    if s0[0] and g0[0] and g1[0] and int.from_bytes(s0[1][:32], "big") > 0:
                        rec["pools"][p["id"]] = [hex(int.from_bytes(s0[1][:32], "big")),
                                                 hex(int.from_bytes(g0[1], "big")),
                                                 hex(int.from_bytes(g1[1], "big"))]
                raw[rec["day"]] = rec
                cache.write(json.dumps(rec) + "\n")
            cache.flush()
            done = min(i + BATCH, len(todo))
            if done % 60 < BATCH or done == len(todo):
                print(f"  {done}/{len(todo)} through {chunk[-1]}", file=sys.stderr)
    return raw

# ─────────────────────────────── derive ───────────────────────────────

def sig(x, n=6):
    return float(f"{x:.{n}g}")


def derive(raw):
    days = sorted(raw)
    # ETH in USD per day, from the USDC/WETH 0.05% pool: token0 USDC(6), token1 WETH(18).
    eth_usd = {}
    for d in days:
        s = raw[d]["pools"].get("usdc_weth_005")
        if s:
            sp = int(s[0], 16) / 2**96
            eth_usd[d] = 1 / (sp * sp) * 10 ** (18 - 6)
    out = []
    for p in POOLS:
        if not p.get("publish", True):
            continue
        (s0, d0), (s1, d1) = p["t0"], p["t1"]
        rows, prev = [], None
        for d in days:
            s = raw[d]["pools"].get(p["id"])
            if not s:
                prev = None
                continue
            spx, g0, g1 = int(s[0], 16), int(s[1], 16), int(s[2], 16)
            if prev is not None:
                sp = spx / 2**96
                dg0 = ((g0 - prev[1]) % M256) / 2**128
                dg1 = ((g1 - prev[2]) % M256) / 2**128
                y = (dg0 * sp * sp + dg1) / (2 * sp)
                price01 = sp * sp * 10 ** (d0 - d1)  # token1 per token0, human
                price = price01 if p["base"] == 0 else 1 / price01
                q_usd = 1.0 if p["quote_usd"] == "stable" else eth_usd.get(d)
                if q_usd and y >= 0:
                    rows.append([d, sig(price), sig(y, 5), sig(q_usd)])
            prev = (spx, g0, g1)
        base, quote = (s0, s1) if p["base"] == 0 else (s1, s0)
        out.append({"id": p["id"], "name": p["name"], "address": p["address"], "fee_bps": p["fee_bps"],
                    "base": base, "quote": quote, "quote_usd": p["quote_usd"],
                    "columns": ["day", "price", "full_range_fee_yield", "quote_usd"], "days": rows})
    return out


def main():
    raw = read_cache()
    if "--derive-only" in sys.argv:
        # Rewrite the file from the cache alone (no RPC).
        last_full = dt.date.fromisoformat(max(raw))
    else:
        latest = int(post({"jsonrpc": "2.0", "id": 1, "method": "eth_blockNumber", "params": []})["result"], 16)
        anchors = block_anchors(latest)
        last_full = dt.datetime.fromtimestamp(anchors[-1][1], dt.timezone.utc).date() - dt.timedelta(days=1)
        days = [FIRST_DAY + dt.timedelta(days=i) for i in range((last_full - FIRST_DAY).days + 1)]
        raw = fetch_days(days, anchors, raw)
    pools = derive(raw)
    doc = {
        "generated": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "through": last_full.isoformat(),
        "chain": "ethereum",
        "source": "Uniswap v3 pool state (slot0, feeGrowthGlobal0X128/1X128) at each UTC day's last block, read via Multicall2",
        "method": "full_range_fee_yield = (dg0*sqrtP^2 + dg1) / (2*sqrtP) in raw units: fees one day paid a full-range position, as a fraction of its value. A range position earns it times its capital efficiency while the price is inside the range.",
        "pools": pools,
    }
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w") as f:
        json.dump(doc, f, separators=(",", ":"))
    for p in pools:
        ys = [r[2] for r in p["days"]]
        apr = sum(ys) / len(ys) * 365 * 100 if ys else 0
        print(f"{p['name']:18} {len(p['days'])} days {p['days'][0][0] if ys else '-'} .. {p['days'][-1][0] if ys else '-'}  "
              f"mean full-range fee APR {apr:.1f}%", file=sys.stderr)
    print(f"wrote {OUT} ({os.path.getsize(OUT) / 1024:.0f} KB)", file=sys.stderr)


if __name__ == "__main__":
    main()
