// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

/// @title IPriceFeed
/// @notice Per-chain price oracle abstraction used by SwapPerformance.
///         One implementation is deployed per chain with chain-specific token
///         and aggregator addresses, then injected into the Swap contract.
///
/// All prices are normalized to USD with 8 decimals (matching Chainlink's
/// default scale). Implementations must revert on stale, missing, or invalid
/// data so that fee computations never silently use bad prices.
interface IPriceFeed {
    /// @notice Price of `token` in USD with 1e8 scaling. MUST revert on
    ///         stale/missing data.
    function getPriceUsd1e8(address token) external view returns (uint256);

    /// @notice The chain's USDT address. Used by SwapPerformance to pay out
    ///         referral rewards in USDT regardless of the trading pair.
    function usdt() external view returns (address);

    /// @notice The chain's USDC address. Stable-coin sentinel that returns 1e8
    ///         immediately without a Chainlink lookup.
    function usdc() external view returns (address);
}
