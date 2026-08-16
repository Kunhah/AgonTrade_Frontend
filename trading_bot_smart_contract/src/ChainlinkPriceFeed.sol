// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { Ownable } from "@openzeppelin/contracts/access/Ownable.sol";
import { IPriceFeed } from "./interfaces/IPriceFeed.sol";
import { AggregatorV3Interface } from "./interfaces/AggregatorV3Interface.sol";

/// @title ChainlinkPriceFeed
/// @notice Generic Chainlink-backed `IPriceFeed`. One instance is deployed per
///         chain with the chain's USDT/USDC addresses and a token→aggregator
///         mapping; the owner can extend the mapping later as new tokens are
///         supported.
///
/// Replaces the prior `PolygonChainlink` library, which hard-coded Polygon
/// addresses and could not be reused on other chains.
contract ChainlinkPriceFeed is IPriceFeed, Ownable {
    uint256 private constant TARGET_DECIMALS = 1e8;

    /// @notice Per-chain USDT and USDC addresses set at deploy time. They are
    ///         immutable so the swap contract can rely on them without admin
    ///         drift.
    address public immutable USDT;
    address public immutable USDC;

    struct FeedConfig {
        AggregatorV3Interface aggregator;
        uint32 heartbeat; // seconds before a price is considered stale
    }

    mapping(address => FeedConfig) public feeds;

    event FeedSet(address indexed token, address aggregator, uint32 heartbeat);
    event FeedRemoved(address indexed token);

    error FeedNotConfigured(address token);
    error InvalidOraclePrice(address token, address aggregator, int256 answer);
    error OracleRoundIncomplete(address token, address aggregator, uint80 roundId, uint80 answeredInRound);
    error OracleTimestampInvalid(address token, address aggregator, uint256 updatedAt);
    error OraclePriceStale(address token, address aggregator, uint256 updatedAt, uint32 heartbeat);
    error UnsupportedOracleDecimals(address aggregator, uint8 decimals);
    error LengthMismatch();

    /// @param _usdt The chain's USDT address. May be zero if the chain has no
    ///        USDT (rare); referral rewards will then be denominated in USDC.
    /// @param _usdc The chain's USDC address.
    /// @param tokens Tokens to seed at deploy time.
    /// @param aggregators Chainlink aggregators paired with `tokens`.
    /// @param heartbeats Stale-after thresholds paired with `tokens`.
    constructor(
        address _usdt,
        address _usdc,
        address[] memory tokens,
        AggregatorV3Interface[] memory aggregators,
        uint32[] memory heartbeats
    ) Ownable(msg.sender) {
        USDT = _usdt;
        USDC = _usdc;
        if (tokens.length != aggregators.length || tokens.length != heartbeats.length) {
            revert LengthMismatch();
        }
        for (uint256 i = 0; i < tokens.length; i++) {
            _setFeed(tokens[i], aggregators[i], heartbeats[i]);
        }
    }

    /// @notice Add or replace the feed for `token`.
    function setFeed(address token, AggregatorV3Interface aggregator, uint32 heartbeat) external onlyOwner {
        _setFeed(token, aggregator, heartbeat);
    }

    /// @notice Bulk variant for cheaper config rolls when multiple tokens land
    ///         in the same admin tx.
    function setFeeds(
        address[] calldata tokens,
        AggregatorV3Interface[] calldata aggregators,
        uint32[] calldata heartbeats
    ) external onlyOwner {
        if (tokens.length != aggregators.length || tokens.length != heartbeats.length) {
            revert LengthMismatch();
        }
        for (uint256 i = 0; i < tokens.length; i++) {
            _setFeed(tokens[i], aggregators[i], heartbeats[i]);
        }
    }

    function removeFeed(address token) external onlyOwner {
        delete feeds[token];
        emit FeedRemoved(token);
    }

    function usdt() external view returns (address) {
        return USDT;
    }

    function usdc() external view returns (address) {
        return USDC;
    }

    function getPriceUsd1e8(address token) external view returns (uint256) {
        // USDC and USDT are treated as $1.00 sentinels, matching the prior
        // contract's behaviour. Skipping the oracle here means stable-coin
        // valuations don't depend on a stable-coin feed being healthy.
        if (token == USDC || (USDT != address(0) && token == USDT)) {
            return TARGET_DECIMALS;
        }

        FeedConfig memory cfg = feeds[token];
        if (address(cfg.aggregator) == address(0)) {
            revert FeedNotConfigured(token);
        }

        (uint80 roundId, int256 answer,, uint256 updatedAt, uint80 answeredInRound) =
            cfg.aggregator.latestRoundData();

        if (answer <= 0) {
            revert InvalidOraclePrice(token, address(cfg.aggregator), answer);
        }
        if (updatedAt == 0 || updatedAt > block.timestamp) {
            revert OracleTimestampInvalid(token, address(cfg.aggregator), updatedAt);
        }
        if (answeredInRound < roundId) {
            revert OracleRoundIncomplete(token, address(cfg.aggregator), roundId, answeredInRound);
        }
        if (block.timestamp - updatedAt > cfg.heartbeat) {
            revert OraclePriceStale(token, address(cfg.aggregator), updatedAt, cfg.heartbeat);
        }

        uint8 feedDecimals = cfg.aggregator.decimals();
        if (feedDecimals > 18) {
            revert UnsupportedOracleDecimals(address(cfg.aggregator), feedDecimals);
        }

        return _scalePriceTo1e8(uint256(answer), feedDecimals);
    }

    function _setFeed(address token, AggregatorV3Interface aggregator, uint32 heartbeat) internal {
        feeds[token] = FeedConfig({ aggregator: aggregator, heartbeat: heartbeat });
        emit FeedSet(token, address(aggregator), heartbeat);
    }

    function _scalePriceTo1e8(uint256 price, uint8 decimals) internal pure returns (uint256) {
        if (decimals == 8) return price;
        if (decimals < 8) return price * (10 ** (8 - decimals));
        return price / (10 ** (decimals - 8));
    }
}
