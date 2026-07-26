// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { Test } from "forge-std/Test.sol";
import { ArbitrageExecutor } from "../src/ArbitrageExecutor.sol";
import { RouterSwap } from "../src/libs/RouterSwap.sol";
import { MockERC20 } from "./mocks/MockERC20.sol";
import { Ownable } from "@openzeppelin/contracts/access/Ownable.sol";
import { Pausable } from "@openzeppelin/contracts/utils/Pausable.sol";

/// @notice Minimal Uniswap-V2-style router for tests. Pulls `tokenIn` from the
///         caller and mints `tokenOut` to `to` at a configurable rate, so we
///         can model both profitable and lossy hops deterministically.
contract MockV2Router {
    /// rate scaled 1e18: amountOut = amountIn * rate / 1e18 (tokens are 18-dec).
    uint256 public rate;

    constructor(uint256 _rate) {
        rate = _rate;
    }

    function setRate(uint256 _rate) external {
        rate = _rate;
    }

    function swapExactTokensForTokens(
        uint256 amountIn,
        uint256 amountOutMin,
        address[] calldata path,
        address to,
        uint256 /* deadline */
    ) external returns (uint256[] memory amounts) {
        MockERC20(path[0]).transferFrom(msg.sender, address(this), amountIn);
        uint256 amountOut = (amountIn * rate) / 1e18;
        require(amountOut >= amountOutMin, "MockV2Router: INSUFFICIENT_OUTPUT");
        MockERC20(path[path.length - 1]).mint(to, amountOut);

        amounts = new uint256[](2);
        amounts[0] = amountIn;
        amounts[1] = amountOut;
    }
}

contract ArbitrageExecutorTest is Test {
    ArbitrageExecutor internal executor;
    MockERC20 internal tokenA; // principal token (the cycle start/end)
    MockERC20 internal tokenB; // intermediate
    MockV2Router internal routerBuy; // A -> B
    MockV2Router internal routerSell; // B -> A

    address internal operator = address(this);
    address internal user = makeAddr("user");
    address internal feeRecipient = makeAddr("feeRecipient");

    uint16 internal constant FEE_BPS = 25; // 0.25% of volume (<= MAX_FEE_BPS = 100)
    uint256 internal constant PRINCIPAL = 1_000 ether;

    function setUp() public {
        tokenA = new MockERC20("TokenA", "A", 18);
        tokenB = new MockERC20("TokenB", "B", 18);

        // Buy 1 A -> 2 B, sell 1 B -> 0.6 A  => round trip 1 A -> 1.2 A (+20%).
        routerBuy = new MockV2Router(2 ether);
        routerSell = new MockV2Router(0.6 ether);

        executor = new ArbitrageExecutor(operator, feeRecipient, FEE_BPS);
        executor.setRouter(address(routerBuy), RouterSwap.Kind.UniswapV2, true);
        executor.setRouter(address(routerSell), RouterSwap.Kind.UniswapV2, true);

        tokenA.mint(user, PRINCIPAL);
        vm.startPrank(user);
        tokenA.approve(address(executor), type(uint256).max);
        executor.setAuthorization(true, 0);
        vm.stopPrank();
    }

    function _cycle() internal view returns (ArbitrageExecutor.ArbStep[] memory steps) {
        steps = new ArbitrageExecutor.ArbStep[](2);
        steps[0] = ArbitrageExecutor.ArbStep({
            router: address(routerBuy),
            tokenIn: address(tokenA),
            tokenOut: address(tokenB),
            minAmountOut: 0,
            extra: ""
        });
        steps[1] = ArbitrageExecutor.ArbStep({
            router: address(routerSell),
            tokenIn: address(tokenB),
            tokenOut: address(tokenA),
            minAmountOut: 0,
            extra: ""
        });
    }

    function test_ProfitableArbitrage_ReturnsPrincipalPlusNetProfitToUser() public {
        uint256 profit = executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);

        // Gross out = 1.2x principal => profit 200. Volume fee = amountIn * 0.25%
        // = 2.5 ether, taken on the notional (not the profit). Net to user = 197.5.
        uint256 expectedProfit = (PRINCIPAL * 12) / 10 - PRINCIPAL; // 200 ether
        uint256 expectedFee = (PRINCIPAL * FEE_BPS) / 10_000; // 2.5 ether (volume)

        assertEq(profit, expectedProfit, "profit");
        assertEq(tokenA.balanceOf(user), PRINCIPAL + expectedProfit - expectedFee, "user balance");
        assertEq(tokenA.balanceOf(feeRecipient), expectedFee, "fee recipient");
    }

    function test_NoFundsHeldBetweenTransactions() public {
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
        assertEq(tokenA.balanceOf(address(executor)), 0, "no tokenA stuck");
        assertEq(tokenB.balanceOf(address(executor)), 0, "no tokenB stuck");
    }

    function test_RevertWhen_Unprofitable() public {
        // Sell side collapses: round trip now < principal.
        routerSell.setRate(0.4 ether); // 1 -> 2 -> 0.8 A, a loss
        vm.expectRevert(abi.encodeWithSelector(ArbitrageExecutor.Unprofitable.selector, 800 ether, PRINCIPAL + 1));
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_RevertWhen_MinProfitNotMet() public {
        // Profitable (+200) but operator demands +300.
        vm.expectRevert(
            abi.encodeWithSelector(ArbitrageExecutor.Unprofitable.selector, 1200 ether, PRINCIPAL + 300 ether)
        );
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 300 ether);
    }

    function test_RevertWhen_NotAuthorized() public {
        address other = makeAddr("other");
        tokenA.mint(other, PRINCIPAL);
        vm.prank(other);
        tokenA.approve(address(executor), type(uint256).max);

        vm.expectRevert(abi.encodeWithSelector(ArbitrageExecutor.NotAuthorized.selector, other));
        executor.executeArbitrage(other, _cycle(), PRINCIPAL, 1);
    }

    function test_RevokeAuthorization_BlocksExecution() public {
        vm.prank(user);
        executor.revokeAuthorization();

        vm.expectRevert(abi.encodeWithSelector(ArbitrageExecutor.NotAuthorized.selector, user));
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_RevertWhen_AmountExceedsUserCap() public {
        vm.prank(user);
        executor.setAuthorization(true, 500 ether);

        vm.expectRevert(
            abi.encodeWithSelector(ArbitrageExecutor.AmountExceedsUserCap.selector, PRINCIPAL, 500 ether)
        );
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_RevertWhen_NotACycle() public {
        ArbitrageExecutor.ArbStep[] memory steps = new ArbitrageExecutor.ArbStep[](1);
        steps[0] = ArbitrageExecutor.ArbStep({
            router: address(routerBuy),
            tokenIn: address(tokenA),
            tokenOut: address(tokenB), // ends in B, not A
            minAmountOut: 0,
            extra: ""
        });
        vm.expectRevert(
            abi.encodeWithSelector(ArbitrageExecutor.NotACycle.selector, address(tokenA), address(tokenB))
        );
        executor.executeArbitrage(user, steps, PRINCIPAL, 0);
    }

    function test_RevertWhen_RouterNotWhitelisted() public {
        MockV2Router rogue = new MockV2Router(2 ether);
        ArbitrageExecutor.ArbStep[] memory steps = _cycle();
        steps[0].router = address(rogue);
        vm.expectRevert(abi.encodeWithSelector(ArbitrageExecutor.RouterNotAllowed.selector, address(rogue)));
        executor.executeArbitrage(user, steps, PRINCIPAL, 1);
    }

    function test_RevertWhen_StepTokenMismatch() public {
        ArbitrageExecutor.ArbStep[] memory steps = _cycle();
        steps[1].tokenIn = address(tokenA); // should be tokenB to chain from step 0
        vm.expectRevert(
            abi.encodeWithSelector(
                ArbitrageExecutor.StepTokenMismatch.selector, uint256(1), address(tokenB), address(tokenA)
            )
        );
        executor.executeArbitrage(user, steps, PRINCIPAL, 0);
    }

    function test_RevertWhen_CallerNotOwner() public {
        address attacker = makeAddr("attacker");
        vm.prank(attacker);
        vm.expectRevert(abi.encodeWithSelector(Ownable.OwnableUnauthorizedAccount.selector, attacker));
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_RevertWhen_Paused() public {
        executor.pause();
        vm.expectRevert(Pausable.EnforcedPause.selector);
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_SetFeeBps_RevertsAboveCap() public {
        uint16 cap = executor.MAX_FEE_BPS();
        vm.expectRevert(abi.encodeWithSelector(ArbitrageExecutor.FeeBpsAboveCap.selector, cap + 1, cap));
        executor.setFeeBps(cap + 1);
    }

    function test_RescueTokens() public {
        tokenB.mint(address(executor), 5 ether);
        executor.rescueTokens(address(tokenB), feeRecipient, 5 ether);
        assertEq(tokenB.balanceOf(feeRecipient), 5 ether);
    }

    function test_RevertWhen_ProfitSmallerThanVolumeFee() public {
        // Barely profitable: round trip 1.001x => gross profit 1 ether, which is
        // smaller than the 2.5 ether volume fee. The principal-protection
        // invariant (amount >= amountIn + fee) must revert so the user never
        // loses principal to the fee.
        // 1 A -> 2 B (routerBuy 2e18), 2 B -> 1.001 A (routerSell 0.5005e18).
        routerSell.setRate(0.5005 ether);
        uint256 grossOut = (PRINCIPAL * 10_010) / 10_000; // 1001 ether
        uint256 fee = (PRINCIPAL * FEE_BPS) / 10_000; // 2.5 ether
        vm.expectRevert(
            abi.encodeWithSelector(ArbitrageExecutor.Unprofitable.selector, grossOut, PRINCIPAL + fee)
        );
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
    }

    function test_ZeroFee_AllProfitToUser() public {
        executor.setFeeBps(0);
        executor.executeArbitrage(user, _cycle(), PRINCIPAL, 1);
        assertEq(tokenA.balanceOf(user), (PRINCIPAL * 12) / 10, "user gets full 1.2x");
        assertEq(tokenA.balanceOf(feeRecipient), 0, "no fee");
    }
}
