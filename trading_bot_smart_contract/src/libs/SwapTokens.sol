// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { ISwapRouter } from "@uniswap/v3-periphery/contracts/interfaces/ISwapRouter.sol";
import { IUniswapV2Router02 } from "@uniswap/v2-periphery/contracts/interfaces/IUniswapV2Router02.sol";
import { ICurveFi } from "../interfaces/ICurveFi.sol";

/**
 * @title SwapTokens
 * @dev Chain-agnostic token-swap helpers for Uniswap V3, Uniswap-V2-style
 *      routers (Uniswap V2 / SushiSwap / QuickSwap / PancakeSwap / any V2 fork),
 *      Curve, and generic aggregators.
 *
 * Router addresses are NOT hardcoded here. The calling contract holds the
 * per-chain router addresses (set once at deploy) and passes the right one in,
 * so the SAME bytecode works on every EVM chain — only the deploy-time router
 * config differs.
 *
 * Notes for production:
 * - The calling contract must hold `tokenIn` balance when calling these.
 * - Approvals are max-set once per (token, router) and skipped thereafter.
 * - Curve token-index discovery queries `coins(i)` with try/catch up to MAX_COINS.
 */
library SwapTokens {
    using SafeERC20 for IERC20;

    uint256 private constant MAX_CURVE_COINS = 32; // safe upper bound; adjust if you know pools bigger

    error AggregatorCallFailed(address router, bytes returnData);
    error AggregatorOutputBelowMinimum(uint256 actual, uint256 minimum);
    error RouterNotConfigured();

    /**
     * @dev Internal helper to safely set allowance for `spender` to at least `amount`.
     *      Sets to max once and skips on subsequent calls to save gas.
     */
    function ensureApprove(
        address token,
        address spender,
        uint256 amount
    ) internal {
        IERC20 t = IERC20(token);
        uint256 current = t.allowance(address(this), spender);
        if (current < amount) {
            t.approve(spender, type(uint256).max);
        }
    }

    /**
     * @dev Swap via a Uniswap V3 `SwapRouter`. `router` is the per-chain
     *      V3 router supplied by the caller. Caller must hold `tokenIn`.
     */
    function UniswapV3(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        uint256 minAmountOut
    ) internal returns (bool, uint256) {
        if (router == address(0)) revert RouterNotConfigured();

        ensureApprove(tokenIn, router, amountIn);

        ISwapRouter.ExactInputSingleParams memory params = ISwapRouter
            .ExactInputSingleParams({
                tokenIn: tokenIn,
                tokenOut: tokenOut,
                fee: 3000, // 0.3% pool - change if you prefer a different fee tier
                recipient: address(this), // receive to this contract then forward to receiver
                deadline: block.timestamp + 300,
                amountIn: amountIn,
                amountOutMinimum: minAmountOut,
                sqrtPriceLimitX96: 0
            });

        uint256 amountOut = ISwapRouter(router).exactInputSingle(params);

        // forward to receiver
        if (receiver != address(this)) {
            IERC20(tokenOut).safeTransfer(receiver, amountOut);
        }

        return (true, amountOut);
    }

    /**
     * @dev Swap via any Uniswap-V2-style router (Uniswap V2, SushiSwap,
     *      QuickSwap, PancakeSwap, or any V2 fork). `router` is supplied by the
     *      caller so the same code serves every chain and every V2 DEX.
     */
    function UniswapV2(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        uint256 minAmountOut
    ) internal returns (bool, uint256) {
        if (router == address(0)) revert RouterNotConfigured();

        address[] memory path = new address[](2);
        path[0] = tokenIn;
        path[1] = tokenOut;

        ensureApprove(tokenIn, router, amountIn);

        uint256[] memory amounts = IUniswapV2Router02(router).swapExactTokensForTokens(
            amountIn,
            minAmountOut,
            path,
            address(this),
            block.timestamp + 300
        );

        uint256 amountOut = amounts[amounts.length - 1];
        if (receiver != address(this)) {
            IERC20(tokenOut).safeTransfer(receiver, amountOut);
        }

        return (true, amountOut);
    }

    /**
     * @dev Swap via a Curve pool. Chain-agnostic already: the pool address is
     *      passed per call.
     *
     * curvePool: address of the Curve pool (implements `coins(uint256)` and
     * `exchange(int128,int128,uint256,uint256)`).
     */
    function Curve(
        int128 i,
        int128 j,
        address curvePool,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        uint256 minAmountOut
    ) internal returns (bool, uint256) {

        if (i == int128(-1) || j == int128(-1)) {
            (i, j) = getCurveTokenIndices(curvePool, tokenIn, tokenOut);
        }

        // approve pool to take `amountIn` of tokenIn
        IERC20(tokenIn).safeIncreaseAllowance(curvePool, amountIn);
        // For safety with tokens that don't support increaseAllowance, also call ensureApprove as fallback
        try IERC20(tokenIn).allowance(address(this), curvePool) returns (uint256 allowanceAfter) {
            if (allowanceAfter < amountIn) {
                ensureApprove(tokenIn, curvePool, amountIn);
            }
        } catch {
            ensureApprove(tokenIn, curvePool, amountIn);
        }

        // perform exchange: the pool will send the output tokens to this contract
        uint256 amountOut = ICurveFi(curvePool).exchange(i, j, amountIn, minAmountOut);

        // forward output token to receiver
        address outTokenAddr = ICurveFi(curvePool).coins(uint256(uint128(j)));
        if (receiver != address(this)) {
            IERC20(outTokenAddr).safeTransfer(receiver, amountOut);
        }

        return (true, amountOut);
    }

    /**
     * @dev Generic external-aggregator swap (1inch / 0x / Paraswap / ...).
     *      Chain-agnostic already: the off-chain client packs
     *      `(address router, uint256 minAmountOut, bytes calldata)` into
     *      `extraData`. We approve the router for `amountIn` of `tokenIn`,
     *      record the receiver's `tokenOut` balance, low-level-call the router,
     *      then verify the realized output against `minAmountOut`.
     */
    function Aggregator(
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        bytes calldata extraData
    ) internal returns (bool, uint256) {
        (address router, uint256 minAmountOut, bytes memory routerCalldata) =
            abi.decode(extraData, (address, uint256, bytes));

        ensureApprove(tokenIn, router, amountIn);

        uint256 balanceBefore = IERC20(tokenOut).balanceOf(address(this));

        (bool ok, bytes memory ret) = router.call(routerCalldata);
        if (!ok) {
            revert AggregatorCallFailed(router, ret);
        }

        uint256 balanceAfter = IERC20(tokenOut).balanceOf(address(this));
        // Routers vary on whether they send output to msg.sender or to the
        // recipient encoded in calldata; we only trust the realized balance
        // delta on this contract.
        uint256 amountOut = balanceAfter - balanceBefore;
        if (amountOut < minAmountOut) {
            revert AggregatorOutputBelowMinimum(amountOut, minAmountOut);
        }

        if (receiver != address(this) && amountOut > 0) {
            IERC20(tokenOut).safeTransfer(receiver, amountOut);
        }

        return (true, amountOut);
    }

    /**
     * @dev Find token indices i and j for tokenIn and tokenOut on a Curve pool by calling coins(k).
     *      Tries indices 0 .. MAX_CURVE_COINS-1 and returns when matches are found.
     *      Reverts if a token is not found or indices are identical.
     */
    function getCurveTokenIndices(
        address curvePool,
        address tokenIn,
        address tokenOut
    ) internal view returns (int128 iIndex, int128 jIndex) {

        bool foundI = false;
        bool foundJ = false;
        uint256 foundICandidate;
        uint256 foundJCandidate;

        for (uint256 k = 0; k < MAX_CURVE_COINS; k++) {
            try ICurveFi(curvePool).coins(k) returns (address coinAddr) {
                if (!foundI && coinAddr == tokenIn) {
                    foundI = true;
                    foundICandidate = k;
                    if (foundJ) break;
                }
                if (!foundJ && coinAddr == tokenOut) {
                    foundJ = true;
                    foundJCandidate = k;
                    if (foundI) break;
                }
            } catch {
                // coins(k) reverted (likely index out-of-range) -> stop searching
                break;
            }
        }

        require(foundI && foundJ, "Curve: token(s) not in pool");
        require(foundICandidate != foundJCandidate, "Curve: invalid or same token indices");

        iIndex = int128(int256(int256(foundICandidate)));
        jIndex = int128(int256(int256(foundJCandidate)));
    }
}
