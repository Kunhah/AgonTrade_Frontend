// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import "forge-std/Test.sol";
import { ChainlinkPriceFeed } from "../src/ChainlinkPriceFeed.sol";
import { AggregatorV3Interface } from "../src/interfaces/AggregatorV3Interface.sol";

/// @notice Minimal Chainlink aggregator stub. Mirrors the slots
///         `latestRoundData` returns so we can drive freshness tests without
///         a live oracle.
contract MockAggregator is AggregatorV3Interface {
    int256 public answer;
    uint8 public override decimals;
    uint256 public updatedAt;
    uint80 public roundId;
    uint80 public answeredInRound;

    constructor(uint8 _decimals, int256 _answer) {
        decimals = _decimals;
        answer = _answer;
        updatedAt = block.timestamp;
        roundId = 1;
        answeredInRound = 1;
    }

    function setAnswer(int256 _answer) external { answer = _answer; }
    function setUpdatedAt(uint256 ts) external { updatedAt = ts; }
    function setRoundIds(uint80 r, uint80 ar) external { roundId = r; answeredInRound = ar; }

    function latestRoundData() external view returns (uint80, int256, uint256, uint256, uint80) {
        return (roundId, answer, 0, updatedAt, answeredInRound);
    }
    function getRoundData(uint80) external view returns (uint80, int256, uint256, uint256, uint80) {
        return (roundId, answer, 0, updatedAt, answeredInRound);
    }
    function description() external pure returns (string memory) { return "mock"; }
    function version() external pure returns (uint256) { return 1; }
}

contract ChainlinkPriceFeedTest is Test {
    address constant USDT = address(0x1111);
    address constant USDC = address(0x2222);
    address constant WBTC = address(0x3333);

    function _deployWithBtc(uint8 dec, int256 price, uint32 heartbeat)
        internal
        returns (ChainlinkPriceFeed feed, MockAggregator agg)
    {
        agg = new MockAggregator(dec, price);
        address[] memory tokens = new address[](1);
        tokens[0] = WBTC;
        AggregatorV3Interface[] memory aggs = new AggregatorV3Interface[](1);
        aggs[0] = agg;
        uint32[] memory heartbeats = new uint32[](1);
        heartbeats[0] = heartbeat;
        feed = new ChainlinkPriceFeed(USDT, USDC, tokens, aggs, heartbeats);
    }

    function testStablesReturnOneDollarWithoutLookup() public {
        (ChainlinkPriceFeed feed,) = _deployWithBtc(8, 50_000e8, 3600);
        assertEq(feed.getPriceUsd1e8(USDT), 1e8);
        assertEq(feed.getPriceUsd1e8(USDC), 1e8);
    }

    function testConfiguredTokenReturnsScaledPrice() public {
        (ChainlinkPriceFeed feed,) = _deployWithBtc(8, 50_000e8, 3600);
        assertEq(feed.getPriceUsd1e8(WBTC), 50_000e8);
    }

    function testPriceIsNormalizedTo1e8FromHigherDecimals() public {
        // 18-decimal Chainlink feed reporting $1.50 -> 1.5e18.
        // Should normalize down to 1.5e8.
        (ChainlinkPriceFeed feed,) = _deployWithBtc(18, 1_500_000_000_000_000_000, 3600);
        assertEq(feed.getPriceUsd1e8(WBTC), 1_500_000_00); // 1.5e8
    }

    function testRevertsWhenFeedNotConfigured() public {
        (ChainlinkPriceFeed feed,) = _deployWithBtc(8, 50_000e8, 3600);
        vm.expectRevert(abi.encodeWithSelector(ChainlinkPriceFeed.FeedNotConfigured.selector, address(0xDEAD)));
        feed.getPriceUsd1e8(address(0xDEAD));
    }

    function testRevertsOnStalePrice() public {
        (ChainlinkPriceFeed feed, MockAggregator agg) = _deployWithBtc(8, 50_000e8, 60);
        // Move forward past the heartbeat without updating the aggregator.
        vm.warp(block.timestamp + 120);
        vm.expectRevert();
        feed.getPriceUsd1e8(WBTC);
        // Refresh and try again -> should succeed.
        agg.setUpdatedAt(block.timestamp);
        assertEq(feed.getPriceUsd1e8(WBTC), 50_000e8);
    }

    function testRevertsOnNonPositivePrice() public {
        (ChainlinkPriceFeed feed, MockAggregator agg) = _deployWithBtc(8, 50_000e8, 3600);
        agg.setAnswer(0);
        vm.expectRevert();
        feed.getPriceUsd1e8(WBTC);
        agg.setAnswer(-1);
        vm.expectRevert();
        feed.getPriceUsd1e8(WBTC);
    }

    function testOwnerCanAddRemoveFeeds() public {
        (ChainlinkPriceFeed feed,) = _deployWithBtc(8, 50_000e8, 3600);
        MockAggregator newAgg = new MockAggregator(8, 2_000e8);
        address weth = address(0x4444);

        feed.setFeed(weth, AggregatorV3Interface(address(newAgg)), 3600);
        assertEq(feed.getPriceUsd1e8(weth), 2_000e8);

        feed.removeFeed(weth);
        vm.expectRevert();
        feed.getPriceUsd1e8(weth);
    }

    function testNonOwnerCannotMutateFeeds() public {
        (ChainlinkPriceFeed feed,) = _deployWithBtc(8, 50_000e8, 3600);
        MockAggregator newAgg = new MockAggregator(8, 1e8);

        vm.prank(address(0xBADC0DE));
        vm.expectRevert();
        feed.setFeed(address(0x9999), AggregatorV3Interface(address(newAgg)), 3600);
    }
}
