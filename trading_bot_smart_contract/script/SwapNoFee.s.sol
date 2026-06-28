// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { Script, console } from "forge-std/Script.sol";
import { SwapNoFee } from "../src/SwapNoFee.sol";

/// @title SwapNoFeeScript
/// @notice Deploys the chain-agnostic no-fee trading router `SwapNoFee`. The
///         contract bytecode is identical on every chain; only the DEX router
///         addresses differ, so they are read per-chain from
///         `script/config/swapnofee-<chain>.json`:
///
///   {
///     "uniswapV3Router":   "0x...",   // address(0) if the DEX isn't on this chain
///     "uniswapV2Router":   "0x...",
///     "sushiswapRouter":   "0x...",
///     "quickswapRouter":   "0x...",
///     "pancakeswapRouter": "0x..."
///   }
///
/// The broadcasting EOA becomes the contract `owner` — i.e. the backend operator
/// allowed to call `BatchSwap` (it is `onlyOwner`).
///
/// Usage:
///   CHAIN=polygon forge script script/SwapNoFee.s.sol:SwapNoFeeScript \
///     --rpc-url "$RPC" --private-key "$OPERATOR_PK" --broadcast
contract SwapNoFeeScript is Script {
    function run() public {
        string memory chain = vm.envString("CHAIN");
        string memory path = string.concat("script/config/swapnofee-", chain, ".json");
        string memory raw = vm.readFile(path);

        address uniV3 = abi.decode(vm.parseJson(raw, ".uniswapV3Router"), (address));
        address uniV2 = abi.decode(vm.parseJson(raw, ".uniswapV2Router"), (address));
        address sushi = abi.decode(vm.parseJson(raw, ".sushiswapRouter"), (address));
        address quick = abi.decode(vm.parseJson(raw, ".quickswapRouter"), (address));
        address pancake = abi.decode(vm.parseJson(raw, ".pancakeswapRouter"), (address));

        vm.startBroadcast();

        SwapNoFee swap = new SwapNoFee(uniV3, uniV2, sushi, quick, pancake);
        console.log("SwapNoFee deployed at:", address(swap));
        console.log("owner (operator):     ", swap.owner());
        console.log("uniswapV3Router:      ", uniV3);
        console.log("uniswapV2Router:      ", uniV2);
        console.log("sushiswapRouter:      ", sushi);
        console.log("quickswapRouter:      ", quick);
        console.log("pancakeswapRouter:    ", pancake);

        vm.stopBroadcast();
    }
}
