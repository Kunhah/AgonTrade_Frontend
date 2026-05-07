// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import "forge-std/Test.sol";
import { Swap } from "../src/SwapPerformance.sol";
import { IPriceFeed } from "../src/interfaces/IPriceFeed.sol";
import { PayTypes } from "../src/libs/PayTypes.sol";
import { MockERC20 } from "./mocks/MockERC20.sol";
import { MockPriceFeed } from "./mocks/MockPriceFeed.sol";

/// @notice Focused tests for the PR2-A SwapPerformance changes:
///         - feeBps[] parametrization (cap, length-mismatch, per-call value)
///         - IPriceFeed injection (constructor-only, used by valuations)
///         - Aggregator DEX variant dispatch
///
/// These avoid the legacy DEX paths that require live Uniswap routers.
contract SwapPerformanceFeeParametrizationTest is Test {
    Swap swap;
    MockPriceFeed priceFeed;

    function setUp() public {
        priceFeed = new MockPriceFeed(address(0), address(0));
        swap = new Swap(IPriceFeed(address(priceFeed)));
    }

    function testPriceFeedIsImmutableConstructorArg() public view {
        assertEq(address(swap.priceFeed()), address(priceFeed));
    }

    function testFeeBpsCapIsTwentyPct() public view {
        // The cap is 2000 bps = 20%. Tightening this is a redeploy.
        assertEq(swap.MAX_FEE_BPS(), 2000);
    }

    function testBatchSwapRevertsWhenFeeBpsArrayLengthMismatches() public {
        PayTypes.Swap[] memory batch = new PayTypes.Swap[](2);
        // empty swap entries; we never reach the inner _Swap because the
        // length-mismatch check fires first.
        uint16[] memory feeBps = new uint16[](1);
        vm.expectRevert(abi.encodeWithSelector(Swap.FeeBpsLengthMismatch.selector, 2, 1));
        swap.BatchSwap(batch, feeBps);
    }

    function testBatchSwapRevertsWhenFeeBpsExceedsCap() public {
        PayTypes.Swap[] memory batch = new PayTypes.Swap[](1);
        PayTypes.SwapStep[] memory steps = new PayTypes.SwapStep[](1);
        steps[0] = PayTypes.SwapStep({
            tokenIn: address(0xDEAD),
            tokenOut: address(0xBEEF),
            dex: PayTypes.DEX.UniswapV2,
            data: bytes("")
        });
        batch[0].swapSteps = steps;
        batch[0].sender = address(this);
        batch[0].amount = 1;

        uint16[] memory feeBps = new uint16[](1);
        feeBps[0] = 2001; // one above cap
        vm.expectRevert(abi.encodeWithSelector(Swap.FeeBpsAboveCap.selector, uint16(2001), uint16(2000)));
        swap.BatchSwap(batch, feeBps);
    }

    function testBatchSwapRejectsCallerOtherThanOwner() public {
        PayTypes.Swap[] memory batch = new PayTypes.Swap[](0);
        uint16[] memory feeBps = new uint16[](0);
        vm.prank(address(0xCAFE));
        vm.expectRevert(); // OwnableUnauthorizedAccount(msg.sender)
        swap.BatchSwap(batch, feeBps);
    }
}

/// @notice Verifies that valuations route through the injected IPriceFeed
///         and that USDT/USDC are treated as $1 sentinels without a feed.
contract SwapPerformanceValuationTest is Test {
    Swap swap;
    MockPriceFeed priceFeed;
    MockERC20 usdc;
    MockERC20 wbtc;

    function setUp() public {
        usdc = new MockERC20("USD Coin", "USDC", 6);
        wbtc = new MockERC20("Wrapped BTC", "WBTC", 8);
        priceFeed = new MockPriceFeed(address(0), address(usdc));
        priceFeed.setPrice(address(wbtc), 100_000 * 1e8); // $100,000
        swap = new Swap(IPriceFeed(address(priceFeed)));
    }

    function testUsdcReturnsOneDollarWithoutFeed() public view {
        // 1 USDC (6 decimals) -> 1e6 (USDT/USDC scale).
        uint256 v = swap.getTokenValue(address(usdc), 1e6);
        assertEq(v, 1e6, "1 USDC should value at $1.00");
    }

    function testWbtcUsesInjectedFeedPrice() public view {
        // 1 WBTC = $100,000 -> 100_000 * 1e6 in USDT scale.
        uint256 v = swap.getTokenValue(address(wbtc), 1e8);
        assertEq(v, 100_000 * 1e6);
    }

    function testTokenAmountFromValueRoundtrips() public view {
        // $50,000 worth of WBTC at $100,000/coin = 0.5 WBTC = 0.5 * 1e8 = 5e7
        uint256 amt = swap.getTokenAmountFromValue(address(wbtc), 50_000 * 1e6);
        assertEq(amt, 5e7);
    }

    function testValuationRevertsForUnconfiguredToken() public {
        MockERC20 random = new MockERC20("Random", "RND", 18);
        vm.expectRevert(); // MockPriceFeed: price not set
        swap.getTokenValue(address(random), 1 ether);
    }
}

/// @notice Pretend external aggregator. Pulls `tokenIn` from the caller and
///         hands back `outAmount` of `tokenOut`, mimicking the in-out balance
///         shape that real 1inch / 0x routers produce.
contract MockAggregatorRouter {
    function swap(address tokenIn, address tokenOut, uint256 amountIn, uint256 outAmount) external {
        MockERC20(tokenIn).burnFrom(msg.sender, amountIn);
        MockERC20(tokenOut).mintTo(msg.sender, outAmount);
    }
}

/// @notice Tests the new `Aggregator` DEX variant. We deploy a `MockAggregatorRouter`
///         inline, encode `(router, minOut, calldata)` into SwapStep.data, and
///         confirm the contract approves+forwards correctly.
contract SwapPerformanceAggregatorTest is Test {
    Swap swap;
    MockPriceFeed priceFeed;
    MockERC20 tokenIn;
    MockERC20 tokenOut;
    MockAggregatorRouter router;

    address user = address(0xCAFE);

    function setUp() public {
        tokenIn = new MockERC20("In", "IN", 18);
        tokenOut = new MockERC20("Out", "OUT", 18);
        priceFeed = new MockPriceFeed(address(0), address(0));
        // Both tokens priced at $1 so amountGained == 0, fee == 0, and the
        // test focuses purely on the aggregator dispatch path.
        priceFeed.setPrice(address(tokenIn), 1e8);
        priceFeed.setPrice(address(tokenOut), 1e8);
        swap = new Swap(IPriceFeed(address(priceFeed)));
        router = new MockAggregatorRouter();

        // SwapPerformance assumes tokens were deposited via enterVault. The
        // user mints, approves, and enters with their full balance so the
        // BatchSwap call has both real tokens to swap and the matching
        // internal vault accounting.
        tokenIn.mint(user, 1_000 ether);
        vm.startPrank(user);
        tokenIn.approve(address(swap), type(uint256).max);
        address[] memory vaultTokens = new address[](1);
        vaultTokens[0] = address(tokenIn);
        uint256[] memory vaultAmounts = new uint256[](1);
        vaultAmounts[0] = 1_000 ether;
        swap.enterVault(vaultTokens, vaultAmounts);
        vm.stopPrank();
    }

    function testAggregatorDispatchForwardsToRouterAndDeliversOutput() public {
        uint256 amountIn = 100 ether;
        uint256 expectedOut = 99 ether; // pretend 1% slippage
        bytes memory routerCalldata = abi.encodeWithSelector(
            MockAggregatorRouter.swap.selector,
            address(tokenIn),
            address(tokenOut),
            amountIn,
            expectedOut
        );
        bytes memory stepData = abi.encode(address(router), expectedOut, routerCalldata);

        PayTypes.SwapStep[] memory steps = new PayTypes.SwapStep[](1);
        steps[0] = PayTypes.SwapStep({
            tokenIn: address(tokenIn),
            tokenOut: address(tokenOut),
            dex: PayTypes.DEX.Aggregator,
            data: stepData
        });

        PayTypes.Swap[] memory batch = new PayTypes.Swap[](1);
        batch[0].swapSteps = steps;
        batch[0].sender = user;
        batch[0].amount = amountIn;

        uint16[] memory feeBps = new uint16[](1);
        feeBps[0] = 1000; // 10% — exercised but profit is 0 so charged fee is 0

        swap.BatchSwap(batch, feeBps);

        // Output lands on the contract; user's claim is tracked in the vault
        // and only released on exitVault.
        assertEq(tokenIn.balanceOf(user), 0,           "user still has 0 tokenIn (deposited)");
        assertEq(tokenOut.balanceOf(user), 0,          "user has 0 tokenOut until exitVault");
        assertEq(tokenIn.balanceOf(address(swap)),  900 ether, "contract holds 900 tokenIn (1000 - 100 swapped)");
        assertEq(tokenOut.balanceOf(address(swap)), expectedOut, "contract holds tokenOut produced by aggregator");
        assertEq(swap.inVaultTokens(user, address(tokenIn)),  900 ether,   "vault tracks 900 tokenIn for user");
        assertEq(swap.inVaultTokens(user, address(tokenOut)), expectedOut, "vault tracks 99 tokenOut for user");
    }

    function testAggregatorRevertsBelowMinOut() public {
        uint256 amountIn = 100 ether;
        uint256 expectedOut = 99 ether;
        uint256 minRequested = 100 ether; // strictly more than actual
        bytes memory routerCalldata = abi.encodeWithSelector(
            MockAggregatorRouter.swap.selector,
            address(tokenIn),
            address(tokenOut),
            amountIn,
            expectedOut
        );
        bytes memory stepData = abi.encode(address(router), minRequested, routerCalldata);

        PayTypes.SwapStep[] memory steps = new PayTypes.SwapStep[](1);
        steps[0] = PayTypes.SwapStep({
            tokenIn: address(tokenIn),
            tokenOut: address(tokenOut),
            dex: PayTypes.DEX.Aggregator,
            data: stepData
        });

        PayTypes.Swap[] memory batch = new PayTypes.Swap[](1);
        batch[0].swapSteps = steps;
        batch[0].sender = user;
        batch[0].amount = amountIn;

        uint16[] memory feeBps = new uint16[](1);

        vm.expectRevert(); // SwapTokens.AggregatorOutputBelowMinimum
        swap.BatchSwap(batch, feeBps);
    }
}
