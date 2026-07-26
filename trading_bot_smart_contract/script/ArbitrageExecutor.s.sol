// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { Script, console } from "forge-std/Script.sol";
import { ArbitrageExecutor } from "../src/ArbitrageExecutor.sol";
import { RouterSwap } from "../src/libs/RouterSwap.sol";

/// @title ArbitrageExecutorScript
/// @notice Deploys `ArbitrageExecutor` and seeds its router whitelist for one
///         chain. The contract is chain-agnostic, so the only per-chain input
///         is which routers to trust.
///
/// Usage:
///   CHAIN=polygon forge script script/ArbitrageExecutor.s.sol --rpc-url $RPC --broadcast
///
/// Reads `script/config/arb-<chain>.json` with parallel arrays (so the
/// cheatcode JSON decoder stays happy):
///   {
///     "feeRecipient": "0x...",
///     "feeBps": 25,                         // 0.25% of volume
///     "routers": ["0x...", ...],
///     "kinds":   [1, 0, 0],                 // RouterSwap.Kind: 0=V2, 1=V3, 2=Curve
///     "labels":  ["UniswapV3", ...]         // ignored on-chain, present for diff review
///   }
contract ArbitrageExecutorScript is Script {
    error ConfigLengthMismatch(uint256 routers, uint256 kinds);

    function run() public {
        string memory chain = vm.envString("CHAIN");
        string memory path = string.concat("script/config/arb-", chain, ".json");
        string memory raw = vm.readFile(path);

        address feeRecipient = abi.decode(vm.parseJson(raw, ".feeRecipient"), (address));
        uint256 feeBps256 = abi.decode(vm.parseJson(raw, ".feeBps"), (uint256));
        require(feeBps256 <= type(uint16).max, "feeBps overflow");

        address[] memory routers = abi.decode(vm.parseJson(raw, ".routers"), (address[]));
        uint256[] memory kinds256 = abi.decode(vm.parseJson(raw, ".kinds"), (uint256[]));
        if (routers.length != kinds256.length) {
            revert ConfigLengthMismatch(routers.length, kinds256.length);
        }

        RouterSwap.Kind[] memory kinds = new RouterSwap.Kind[](kinds256.length);
        for (uint256 i = 0; i < kinds256.length; i++) {
            require(kinds256[i] <= uint256(type(uint8).max), "kind overflow");
            kinds[i] = RouterSwap.Kind(uint8(kinds256[i]));
        }

        vm.startBroadcast();

        // The broadcasting EOA becomes the operator/owner.
        ArbitrageExecutor executor = new ArbitrageExecutor(msg.sender, feeRecipient, uint16(feeBps256));
        console.log("ArbitrageExecutor deployed at:", address(executor));

        executor.setRouters(routers, kinds, true);
        console.log("Whitelisted routers:", routers.length);

        vm.stopBroadcast();
    }
}
