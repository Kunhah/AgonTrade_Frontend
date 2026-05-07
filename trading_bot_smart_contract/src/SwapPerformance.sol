// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { IERC20Metadata } from "@openzeppelin/contracts/token/ERC20/extensions/IERC20Metadata.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { Math } from "@openzeppelin/contracts/utils/math/Math.sol";
import { SwapTokens } from "./libs/SwapTokens.sol";
import { PayTypes } from "./libs/PayTypes.sol";
import { ReferralSystem } from "./Referral.sol";
import { IPriceFeed } from "./interfaces/IPriceFeed.sol";

/// @title Swap (Performance-fee variant)
/// @notice Performance-fee swap router. Each batch entry carries its own
///         `feeBps`, so the off-chain router can charge per-user tiers without
///         needing on-chain state. Prices are read from an injectable
///         `IPriceFeed`, so the same contract code deploys to every EVM chain
///         we support.
///
/// Fee sourcing model: trades are submitted by an off-chain operator
/// (`onlyOwner`), which already knows the user's tier. The owner passes the
/// resolved fee bps alongside each swap, signed implicitly by the operator's
/// private key. Capping `feeBps` at `MAX_FEE_BPS` prevents an over-zealous (or
/// compromised) operator from siphoning a user's whole gain.
contract Swap is ReferralSystem {
    using SafeERC20 for IERC20;

    /// @notice Hard cap on the per-swap fee, expressed in basis points.
    ///         2000 bps = 20%, a few bps above the inverted Starter tier
    ///         (19.9%). Tightening this is a redeploy.
    uint16 public constant MAX_FEE_BPS = 2000;

    /// @notice Where protocol fees and dust accrue.
    address public constant ProtocolAddress = address(0x0000000000000000000000000000000000000000);

    uint256 private constant CHAINLINK_DECIMALS = 1e8;
    uint256 private constant USDT_DECIMALS = 1e6;
    uint256 private constant FEE_DIVISOR = 10_000;

    /// @notice Per-chain price oracle. Set at construction; replaceable only
    ///         by re-deploying the swap contract so users can audit the
    ///         oracle they're trusting.
    IPriceFeed public immutable priceFeed;

    mapping(address => mapping(address => uint256)) public referralRewards; // user => token => amount
    mapping(address => mapping(address => uint256)) public inVaultTokens;   // user => token => amount
    mapping(address => address[]) public userTokens;                        // user => tokens in vault
    mapping(address => uint256) public highWaterMark;

    error AlreadyInVault(address user, address[] token);
    error NotInVault(address user, address token);
    error FeeBpsAboveCap(uint16 feeBps, uint16 cap);
    error FeeBpsLengthMismatch(uint256 swapsLength, uint256 feeBpsLength);

    event VaultEntered(address indexed user, uint256 baselineValue);
    event VaultExited(address indexed user, uint256 finalValue);
    event PerformanceFeeSettled(address indexed user, uint256 currentValue, uint256 profit, uint256 fee);

    constructor(IPriceFeed _priceFeed) {
        priceFeed = _priceFeed;
    }

    /* -------------------------------------------------------------------- */
    /*                          Portfolio valuation                         */
    /* -------------------------------------------------------------------- */

    /// @dev Returns the portfolio value normalized to USDT 6 decimals.
    function getPortfolioValue(address[] memory tokens, uint256[] memory amounts) public view returns (uint256 totalValue) {
        for (uint256 i = 0; i < tokens.length; i++) {
            uint256 tokenScale = 10 ** IERC20Metadata(tokens[i]).decimals();
            uint256 priceInUsd1e8 = priceFeed.getPriceUsd1e8(tokens[i]);
            totalValue += _tokenAmountToUsd6(amounts[i], tokenScale, priceInUsd1e8);
        }
    }

    /// @dev Returns the USD value of a token amount, scaled to USDT's 6 decimals.
    function getTokenValue(address token, uint256 amount) public view returns (uint256) {
        uint256 tokenScale = 10 ** IERC20Metadata(token).decimals();
        uint256 priceInUsd1e8 = priceFeed.getPriceUsd1e8(token);
        return _tokenAmountToUsd6(amount, tokenScale, priceInUsd1e8);
    }

    /// @dev Returns the token amount needed to match a USD value scaled to 6 decimals.
    function getTokenAmountFromValue(address token, uint256 value) public view returns (uint256) {
        uint256 tokenScale = 10 ** IERC20Metadata(token).decimals();
        uint256 priceInUsd1e8 = priceFeed.getPriceUsd1e8(token);
        return _usd6ToTokenAmount(value, tokenScale, priceInUsd1e8);
    }

    /* -------------------------------------------------------------------- */
    /*                           Vault enter / exit                         */
    /* -------------------------------------------------------------------- */

    function enterVault(address[] calldata tokens, uint256[] calldata amounts) external {
        if (highWaterMark[msg.sender] != 0) {
            address[] memory existingTokens = userTokens[msg.sender];
            revert AlreadyInVault(msg.sender, existingTokens);
        }

        for (uint256 i = 0; i < tokens.length; i++) {
            IERC20(tokens[i]).safeTransferFrom(msg.sender, address(this), amounts[i]);
            inVaultTokens[msg.sender][tokens[i]] = amounts[i];
            userTokens[msg.sender].push(tokens[i]);
        }

        // Use the cap (`MAX_FEE_BPS`) as a sentinel here: vault entry is a
        // valuation snapshot, not a billable event, so the actual feeBps on
        // settlement is supplied per-swap and cannot exceed the cap anyway.
        (uint256 currentValue,) = _settlePerformanceFee(msg.sender, tokens, 0);
        highWaterMark[msg.sender] = currentValue;

        emit VaultEntered(msg.sender, currentValue);
    }

    /// @param paymentTokens Tokens used to settle the accrued performance fee.
    /// @param percentages   Allocation across paymentTokens, in 1e8-scaled basis.
    /// @param feeBps        Per-user performance fee in bps (resolved off-chain).
    function exitVault(
        address[] calldata paymentTokens,
        uint256[] calldata percentages,
        uint16 feeBps
    ) external {
        if (feeBps > MAX_FEE_BPS) {
            revert FeeBpsAboveCap(feeBps, MAX_FEE_BPS);
        }

        address[] memory tokens = userTokens[msg.sender];
        (uint256 currentValue, uint256 fee) = _settlePerformanceFee(msg.sender, tokens, feeBps);
        if (fee > 0) {
            _payFee(fee, msg.sender, paymentTokens, percentages);
        }

        for (uint256 i = 0; i < tokens.length; i++) {
            uint256 inVaultToken_ = inVaultTokens[msg.sender][tokens[i]];
            uint256 vaultBalance = IERC20(tokens[i]).balanceOf(address(this));

            if (inVaultToken_ == 0) {
                revert NotInVault(msg.sender, tokens[i]);
            }

            assembly ("memory-safe") {
                inVaultToken_ := add(
                    mul(iszero(lt(inVaultToken_, vaultBalance)), vaultBalance),
                    mul(lt(inVaultToken_, vaultBalance), inVaultToken_)
                )
            }

            inVaultTokens[msg.sender][tokens[i]] -= inVaultToken_;
            IERC20(tokens[i]).safeTransfer(msg.sender, inVaultToken_);
        }

        highWaterMark[msg.sender] = 0;
        userTokens[msg.sender] = new address[](0);

        emit VaultExited(msg.sender, currentValue);
    }

    /* -------------------------------------------------------------------- */
    /*                                BatchSwap                             */
    /* -------------------------------------------------------------------- */

    /// @notice Executes a batch of user swaps with per-swap fee bps.
    /// @param swaps        Swap definitions (steps, sender, amount).
    /// @param feeBpsPerSwap Per-swap performance fee in basis points,
    ///                      resolved off-chain from the caller's tier. Must
    ///                      have the same length as `swaps`.
    function BatchSwap(PayTypes.Swap[] calldata swaps, uint16[] calldata feeBpsPerSwap) public onlyOwner {
        if (swaps.length != feeBpsPerSwap.length) {
            revert FeeBpsLengthMismatch(swaps.length, feeBpsPerSwap.length);
        }

        bool[] memory success = new bool[](swaps.length);
        for (uint256 i = 0; i < swaps.length; i++) {
            uint16 feeBps = feeBpsPerSwap[i];
            if (feeBps > MAX_FEE_BPS) {
                revert FeeBpsAboveCap(feeBps, MAX_FEE_BPS);
            }
            success[i] = _Swap(swaps[i], swaps[i].amount, feeBps);
        }
        emit PayTypes.BatchSwap(swaps, success);
    }

    function _Swap(PayTypes.Swap calldata swap, uint256 amount, uint16 feeBps) internal returns (bool) {
        address sender = swap.sender;
        PayTypes.SwapStep calldata firstStep = swap.swapSteps[0];
        PayTypes.SwapStep calldata lastStep = swap.swapSteps[swap.swapSteps.length - 1];
        uint256 amountOut;

        // All swap output must land on this contract, not on `sender`. The
        // user's claim is tracked in `inVaultTokens` and released only on
        // `exitVault`, so any direct transfer to `sender` here would
        // double-count tokens (one in `inVaultTokens`, one in their wallet)
        // and would also mean the fee transfer below cannot succeed because
        // the user no longer holds the post-swap output.
        if (swap.swapSteps.length == 1) {
            (, amountOut) = _SwapTokens(firstStep.tokenIn, firstStep.tokenOut, amount, address(this), firstStep.dex, firstStep.data);
        } else {
            uint256 amountIn = amount;
            for (uint256 i = 0; i < swap.swapSteps.length; ++i) {
                (, amountOut) = _SwapTokens(
                    swap.swapSteps[i].tokenIn,
                    swap.swapSteps[i].tokenOut,
                    amountIn,
                    address(this),
                    swap.swapSteps[i].dex,
                    swap.swapSteps[i].data
                );
                amountIn = amountOut;
            }
        }

        uint256 valueOut = getTokenValue(lastStep.tokenOut, amountOut);
        uint256 valueIn = getTokenValue(firstStep.tokenIn, amount);
        uint256 amountGained = valueOut > valueIn ? valueOut - valueIn : 0;
        uint256 tokensGained = getTokenAmountFromValue(lastStep.tokenOut, amountGained);
        uint256 fee = (tokensGained * feeBps) / FEE_DIVISOR;

        if (referrals[sender] != address(0)) {
            referralRewards[sender][lastStep.tokenOut] += fee;
        }

        if (fee > 0) {
            // Fee comes out of the contract's post-swap balance, not the
            // user's wallet (the user already paid by depositing).
            IERC20(lastStep.tokenOut).safeTransfer(ProtocolAddress, fee);
        }

        inVaultTokens[sender][firstStep.tokenIn] -= amount;
        inVaultTokens[sender][lastStep.tokenOut] += amountOut - fee;

        return true;
    }

    /* -------------------------------------------------------------------- */
    /*                          Referral conversion                         */
    /* -------------------------------------------------------------------- */

    /// @notice Convert a user's accrued referral rewards into the chain's
    ///         USDT (or USDC, when USDT is unavailable) and distribute up the
    ///         referral chain.
    function convertReferralRewardsToUSDT(address user, address[] calldata tokens) external returns (uint256 distributedAmount) {
        // Fall back to USDC when the chain does not have a native USDT.
        address usdStable = priceFeed.usdt();
        if (usdStable == address(0)) {
            usdStable = priceFeed.usdc();
        }

        for (uint256 i = 0; i < tokens.length; i++) {
            uint256 rewardAmount = referralRewards[user][tokens[i]];
            if (rewardAmount == 0) continue;

            IERC20(tokens[i]).safeTransferFrom(ProtocolAddress, address(this), rewardAmount);

            if (tokens[i] == usdStable) {
                distributedAmount += distributeReferralRewards(user, usdStable, rewardAmount);
            } else {
                (, uint256 amountOut) = SwapTokens.UniswapV3(tokens[i], usdStable, rewardAmount, ProtocolAddress, 1);
                if (amountOut > 0) {
                    distributedAmount += distributeReferralRewards(user, usdStable, amountOut);
                }
            }

            referralRewards[user][tokens[i]] = 0;
        }

        uint256 stableBalance = IERC20(usdStable).balanceOf(address(this));
        if (stableBalance > 0) {
            IERC20(usdStable).safeTransfer(ProtocolAddress, stableBalance);
        }
    }

    /* -------------------------------------------------------------------- */
    /*                          DEX dispatch                                */
    /* -------------------------------------------------------------------- */

    function _SwapTokens(
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        PayTypes.DEX dex,
        bytes calldata extraData
    ) internal returns (bool success, uint256 result) {
        // Aggregator routes carry their own (router, minAmountOut, calldata)
        // and bypass the simple minAmountOut decode below.
        if (dex == PayTypes.DEX.Aggregator) {
            return SwapTokens.Aggregator(tokenIn, tokenOut, amountIn, receiver, extraData);
        }

        uint256 minAmountOut = 1;
        if (extraData.length >= 32 && dex != PayTypes.DEX.Curve) {
            minAmountOut = abi.decode(extraData, (uint256));
        }

        if (dex == PayTypes.DEX.UniswapV3) {
            return SwapTokens.UniswapV3(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        if (dex == PayTypes.DEX.UniswapV2) {
            return SwapTokens.UniswapV2(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        if (dex == PayTypes.DEX.Sushiswap) {
            return SwapTokens.Sushiswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        if (dex == PayTypes.DEX.QuickSwap) {
            return SwapTokens.Quickswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        if (dex == PayTypes.DEX.Pancakeswap) {
            return SwapTokens.Pancakeswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        if (dex == PayTypes.DEX.Curve) {
            return _swapCurve(tokenIn, tokenOut, amountIn, receiver, extraData);
        }
        revert PayTypes.UnsupportedDEX(dex);
    }

    function _swapCurve(
        address tokenIn,
        address tokenOut,
        uint256 amountIn,
        address receiver,
        bytes calldata extraData
    ) internal returns (bool success, uint256 result) {
        uint256 minAmountOut = 1;
        int128 i;
        int128 j;
        address pool;

        // Backward-compatible decoding:
        // - old format: abi.encode(int128 i, int128 j, address pool)
        // - new format: abi.encode(uint256 minAmountOut, int128 i, int128 j, address pool)
        if (extraData.length >= 128) {
            (minAmountOut, i, j, pool) = abi.decode(extraData, (uint256, int128, int128, address));
        } else {
            (i, j, pool) = abi.decode(extraData, (int128, int128, address));
        }

        return SwapTokens.Curve(i, j, pool, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
    }

    /* -------------------------------------------------------------------- */
    /*                          Math helpers                                */
    /* -------------------------------------------------------------------- */

    function _tokenAmountToUsd6(
        uint256 amount,
        uint256 tokenScale,
        uint256 priceInUsd1e8
    ) internal pure returns (uint256) {
        uint256 valueInUsd1e8 = Math.mulDiv(amount, priceInUsd1e8, tokenScale);
        return Math.mulDiv(valueInUsd1e8, USDT_DECIMALS, CHAINLINK_DECIMALS);
    }

    function _usd6ToTokenAmount(
        uint256 valueInUsd6,
        uint256 tokenScale,
        uint256 priceInUsd1e8
    ) internal pure returns (uint256) {
        uint256 valueInUsd1e8 = Math.mulDiv(valueInUsd6, CHAINLINK_DECIMALS, USDT_DECIMALS);
        return Math.mulDiv(valueInUsd1e8, tokenScale, priceInUsd1e8);
    }

    function _settlePerformanceFee(
        address user,
        address[] memory tokens,
        uint16 feeBps
    ) internal returns (uint256 currentValue, uint256 fee) {
        uint256[] memory amounts = new uint256[](tokens.length);
        for (uint256 i = 0; i < tokens.length; i++) {
            amounts[i] = inVaultTokens[user][tokens[i]];
        }
        currentValue = getPortfolioValue(tokens, amounts);
        uint256 hwm = highWaterMark[user];

        if (hwm == 0 || currentValue <= hwm) {
            if (hwm == 0) {
                highWaterMark[user] = currentValue;
            }
            emit PerformanceFeeSettled(user, currentValue, 0, 0);
            return (currentValue, 0);
        }

        uint256 profit = currentValue - hwm;
        fee = (profit * feeBps) / FEE_DIVISOR;

        if (fee > 0 && referrals[user] != address(0)) {
            // Referral payout is accounted from protocol revenue (same model
            // as the historical fee flow). Use whichever stable the chain has.
            address usdStable = priceFeed.usdt();
            if (usdStable == address(0)) {
                usdStable = priceFeed.usdc();
            }
            referralRewards[user][usdStable] += fee;
        }

        highWaterMark[user] = currentValue;

        emit PerformanceFeeSettled(user, currentValue, profit, fee);
    }

    function _payFee(uint256 fee, address user, address[] calldata paymentTokens, uint256[] calldata percentages) internal {
        for (uint256 i = 0; i < paymentTokens.length; i++) {
            uint256 feeShare = Math.mulDiv(fee, percentages[i], 100_000_000);
            uint256 tokenAmount = getTokenAmountFromValue(paymentTokens[i], feeShare);
            IERC20(paymentTokens[i]).safeTransferFrom(user, address(this), tokenAmount);
        }
    }
}
