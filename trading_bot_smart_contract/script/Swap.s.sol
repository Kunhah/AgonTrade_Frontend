// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { Script, console } from "forge-std/Script.sol";
import { Swap } from "../src/SwapPerformance.sol";
import { SwapNoFee } from "../src/SwapNoFee.sol";
import { ChainlinkPriceFeed } from "../src/ChainlinkPriceFeed.sol";
import { IPriceFeed } from "../src/interfaces/IPriceFeed.sol";
import { AggregatorV3Interface } from "../src/interfaces/AggregatorV3Interface.sol";

/// @title SwapScript
/// @notice Deploys ChainlinkPriceFeed + Swap + SwapNoFee for a single chain.
///
/// Usage:
///   CHAIN=polygon forge script script/Swap.s.sol --rpc-url $RPC --broadcast
///
/// Reads `script/config/<chain>.json`, which has parallel arrays so the
/// cheatcode decoder doesn't fight us:
///   {
///     "usdt": "0x...",                  // 0x000...0 if chain has no USDT
///     "usdc": "0x...",
///     "tokens":      ["0x...", ...],
///     "aggregators": ["0x...", ...],
///     "heartbeats":  [27, 300, ...],
///     "labels":      ["WETH/USD", ...]  // ignored on-chain, present for diff review
///   }
contract SwapScript is Script {
    error ConfigLengthMismatch(uint256 tokens, uint256 aggregators, uint256 heartbeats);

    function setUp() public {}

    function run() public {
        string memory chain = vm.envString("CHAIN");
        string memory path = string.concat("script/config/", chain, ".json");
        string memory raw = vm.readFile(path);

        address usdt = abi.decode(vm.parseJson(raw, ".usdt"), (address));
        address usdc = abi.decode(vm.parseJson(raw, ".usdc"), (address));

        address[] memory tokens = abi.decode(vm.parseJson(raw, ".tokens"), (address[]));
        address[] memory aggregatorAddrs = abi.decode(vm.parseJson(raw, ".aggregators"), (address[]));
        uint256[] memory heartbeats256 = abi.decode(vm.parseJson(raw, ".heartbeats"), (uint256[]));

        if (tokens.length != aggregatorAddrs.length || tokens.length != heartbeats256.length) {
            revert ConfigLengthMismatch(tokens.length, aggregatorAddrs.length, heartbeats256.length);
        }

        AggregatorV3Interface[] memory aggregators = new AggregatorV3Interface[](aggregatorAddrs.length);
        uint32[] memory heartbeats = new uint32[](heartbeats256.length);
        for (uint256 i = 0; i < tokens.length; i++) {
            aggregators[i] = AggregatorV3Interface(aggregatorAddrs[i]);
            // Heartbeats fit comfortably in uint32 (max ~136 years), so the
            // narrowing is safe. We still bound-check to catch typos.
            require(heartbeats256[i] <= type(uint32).max, "heartbeat overflow");
            heartbeats[i] = uint32(heartbeats256[i]);
        }

        vm.startBroadcast();

        ChainlinkPriceFeed feed = new ChainlinkPriceFeed(usdt, usdc, tokens, aggregators, heartbeats);
        console.log("ChainlinkPriceFeed deployed at:", address(feed));

        Swap swap = new Swap(IPriceFeed(address(feed)));
        console.log("Swap (performance fee) deployed at:", address(swap));

        SwapNoFee swapNoFee = new SwapNoFee();
        console.log("SwapNoFee deployed at:", address(swapNoFee));

        vm.stopBroadcast();
    }
}
