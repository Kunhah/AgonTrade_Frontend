// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { ISwapRouter } from "@uniswap/v3-periphery/contracts/interfaces/ISwapRouter.sol";
import { IUniswapV2Router02 } from "@uniswap/v2-periphery/contracts/interfaces/IUniswapV2Router02.sol";
import { ICurveFi } from "../interfaces/ICurveFi.sol";

/// @title RouterSwap
/// @notice Chain-agnostic, router-parameterized single-hop swap helpers.
///
/// Unlike `SwapTokens` (which hardcodes per-DEX router constants for a single
/// chain), every function here takes the `router`/`pool` address explicitly.
/// That lets `ArbitrageExecutor` run on any EVM chain against an owner-curated
/// whitelist of routers instead of a baked-in address per DEX.
///
/// All swaps deliver their output to the calling contract (`address(this)`),
/// because the executor chains hops together and only releases funds back to
/// the user once the full cycle has cleared its profitability check.
library RouterSwap {
    using SafeERC20 for IERC20;

    /// @notice The AMM ABI a whitelisted router speaks. Stored per-router so a
    ///         single `swap()` entry point can dispatch correctly.
    enum Kind {
        UniswapV2, // V2 router and all `swapExactTokensForTokens` forks (Sushi, Quickswap, Pancake, ...)
        UniswapV3, // V3 `ISwapRouter.exactInputSingle`; `extra` carries the uint24 fee tier
        Curve // StableSwap pool `exchange(i,j,dx,minDy)`; the "router" IS the pool, `extra` carries (i,j)
    }

    error UnsupportedKind(Kind kind);

    /// @param router       Whitelisted router (or Curve pool) to call.
    /// @param kind         Which ABI `router` speaks.
    /// @param tokenIn      Token sold this hop (must already be held by caller).
    /// @param tokenOut     Token bought this hop.
    /// @param amountIn     Exact input amount.
    /// @param minAmountOut Per-hop slippage floor (defense-in-depth; the cycle
    ///                     also enforces an aggregate `minProfit`).
    /// @param extra        Kind-specific params: V3 -> abi.encode(uint24 fee);
    ///                     Curve -> abi.encode(int128 i, int128 j); V2 -> empty.
    function swap(
        address router,
        Kind kind,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        uint256 minAmountOut,
        bytes calldata extra
    ) internal returns (uint256 amountOut) {
        if (kind == Kind.UniswapV2) {
            return _uniswapV2(router, tokenIn, tokenOut, amountIn, minAmountOut);
        }
        if (kind == Kind.UniswapV3) {
            return _uniswapV3(router, tokenIn, tokenOut, amountIn, minAmountOut, extra);
        }
        if (kind == Kind.Curve) {
            return _curve(router, tokenIn, tokenOut, amountIn, minAmountOut, extra);
        }
        revert UnsupportedKind(kind);
    }

    function _uniswapV2(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        uint256 minAmountOut
    ) private returns (uint256) {
        IERC20(tokenIn).forceApprove(router, amountIn);

        address[] memory path = new address[](2);
        path[0] = tokenIn;
        path[1] = tokenOut;

        uint256[] memory amounts = IUniswapV2Router02(router).swapExactTokensForTokens(
            amountIn, minAmountOut, path, address(this), block.timestamp
        );
        return amounts[amounts.length - 1];
    }

    function _uniswapV3(
        address router,
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        uint256 minAmountOut,
        bytes calldata extra
    ) private returns (uint256) {
        uint24 fee = abi.decode(extra, (uint24));

        IERC20(tokenIn).forceApprove(router, amountIn);

        ISwapRouter.ExactInputSingleParams memory params = ISwapRouter.ExactInputSingleParams({
            tokenIn: tokenIn,
            tokenOut: tokenOut,
            fee: fee,
            recipient: address(this),
            deadline: block.timestamp,
            amountIn: amountIn,
            amountOutMinimum: minAmountOut,
            sqrtPriceLimitX96: 0
        });
        return ISwapRouter(router).exactInputSingle(params);
    }

    function _curve(
        address pool,
        address tokenIn,
        address, /* tokenOut (resolved via i/j indices) */
        uint256 amountIn,
        uint256 minAmountOut,
        bytes calldata extra
    ) private returns (uint256) {
        (int128 i, int128 j) = abi.decode(extra, (int128, int128));

        IERC20(tokenIn).forceApprove(pool, amountIn);

        return ICurveFi(pool).exchange(i, j, amountIn, minAmountOut);
    }
}
