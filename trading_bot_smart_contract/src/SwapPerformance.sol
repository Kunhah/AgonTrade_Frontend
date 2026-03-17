// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { IERC20Metadata } from "@openzeppelin/contracts/token/ERC20/extensions/IERC20Metadata.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { Math } from "@openzeppelin/contracts/utils/math/Math.sol";
import { IERC20Permit } from "@openzeppelin/contracts/token/ERC20/extensions/IERC20Permit.sol";
import { EIP712 } from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";
import { MessageHashUtils } from "@openzeppelin/contracts/utils/cryptography/MessageHashUtils.sol";
import { ECDSA } from "@openzeppelin/contracts/utils/cryptography/ECDSA.sol";
import { SwapTokens } from "./libs/SwapTokens.sol";
import { PayTypes } from "./libs/PayTypes.sol";
import { ReferralSystem } from "./Referral.sol";
import { PolygonChainlink } from "./PolygonChainlink.sol";
import { AggregatorV3Interface } from "./interfaces/AggregatorV3Interface.sol";

contract Swap is ReferralSystem {
    using SafeERC20 for IERC20;

    address public constant ProtocolAddress = address(0x0000000000000000000000000000000000000000);

    uint256 public constant PERFORMANCE_BPS = 1_970_000; // 19.7%
    uint256 public constant PERFORMANCE_DIVISOR = 10_000_000; // divisor for performance fee calculation
    uint256 private constant CHAINLINK_DECIMALS = 1e8;
    uint256 private constant USDT_DECIMALS = 1e6;

    //mapping(address => mapping(address => uint256)) unclaimedFee; // user => token => amount
    mapping(address => mapping(address => uint256)) public referralRewards; // another which would be that the referrer address gets stored
    mapping(address => mapping (address => uint256)) public inVaultValue;
    mapping(address => uint256) public highWaterMark;

    error InvalidOraclePrice(address token, address aggregator, int256 answer);
    error OracleRoundIncomplete(address token, address aggregator, uint80 roundId, uint80 answeredInRound);
    error OracleTimestampInvalid(address token, address aggregator, uint256 updatedAt);
    error OracleHeartbeatMissing(address aggregator);
    error OraclePriceStale(address token, address aggregator, uint256 updatedAt, uint256 heartbeat);
    error UnsupportedOracleDecimals(address aggregator, uint8 decimals);
    error AlreadyInVault(address user);
    error NotInVault(address user);

    event VaultEntered(address indexed user, uint256 baselineValue);
    event VaultExited(address indexed user, uint256 finalValue);
    event PerformanceFeeSettled(address indexed user, uint256 currentValue, uint256 profit, uint256 fee);

    /**
    * @dev Constructor
    */
    constructor() {}

    /**
    * @dev Returns the portfolio value normalized to USDT 6 decimals.
    * @param user Wallet to value.
    * @param tokens Supported tokens to include in the valuation.
    */
    function getPortfolioValue(address user, address[] calldata tokens) public view returns (uint256 totalValue) {
        for (uint256 i = 0; i < tokens.length; i++) {
            uint256 balance = IERC20(tokens[i]).balanceOf(user);
            if (balance == 0) continue;

            uint8 tokenDecimals = IERC20Metadata(tokens[i]).decimals();
            uint256 price = _getPriceInUsd1e8(tokens[i]);
            uint256 normalizedTokenValue = Math.mulDiv(balance, price, 10 ** tokenDecimals);

            totalValue += Math.mulDiv(normalizedTokenValue, USDT_DECIMALS, CHAINLINK_DECIMALS);
        }
    }

    function enterVault(address[] calldata tokens) external {
        if (inVault[msg.sender]) {
            revert AlreadyInVault(msg.sender);
        }

        IERC20(PolygonChainlink.ADDRESS_USDT).safeTransferFrom(msg.sender, address(this), 0); // Check for approval and token existence

        (uint256 currentValue,) = _settlePerformanceFee(msg.sender, tokens);
        highWaterMark[msg.sender] = currentValue;
        inVault[msg.sender] = true;

        emit VaultEntered(msg.sender, currentValue);
    }

    function exitVault(address[] calldata tokens) external {
        if (!inVault[msg.sender]) {
            revert NotInVault(msg.sender);
        }



        (uint256 currentValue,) = _settlePerformanceFee(msg.sender, tokens);
        inVault[msg.sender] = false;
        highWaterMark[msg.sender] = 0;

        emit VaultExited(msg.sender, currentValue);
    }

    /**
    * @dev Settles performance fee in USDT when current value is above the high-water mark.
    * @param tokens Supported tokens to include in the valuation.
    */
    function settlePerformanceFee(address[] calldata tokens) external {
        _settlePerformanceFee(msg.sender, tokens);
    }

    /**
    * @dev Makes swaps in batch
    * @param swaps The swaps, they are divided in tokenIn, tokenOut, sender, amount, and dex
    * @notice tokenIn The token address that will be inputed for the payment
    * @notice tokensOut The token address that will be outputed for the payment
    * @notice sender The address that will swap
    * @notice dex The descentralized exchange that will be used for the swap
    * @notice amounts The amount that will be paid
    */
    function BatchSwap(PayTypes.Swap[] calldata swaps) public {
        bool[] memory success = new bool[](swaps.length);
        for (uint256 i = 0; i < swaps.length; i++) {
            if (!inVault[swaps[i].sender]) {
                revert NotInVault(swaps[i].sender);
            }

            bool _success = _Swap(swaps[i], swaps[i].amount);
            success[i] = _success;
        }
        emit PayTypes.BatchSwap(swaps, success);
    }

    /**
    * @dev This function swaps and transfer to the address, or simply transfer if the tokens are the same
    * @param swap The transaction, they are divided in tokenIn, tokenOut, sender, receiver, ande dex
    * @notice tokenIn The token address that will be inputed for the payment
    * @notice tokensOut The token address that will be outputed for the payment
    * @notice sender The senders of the payment
    * @notice receiver The receivers of the payment
    * @notice dex The descentralized exchange that will be used for the swap
    * @notice amount The amount of tokens to transfer
    */
    function _Swap(PayTypes.Swap calldata swap, uint256 amount) internal returns(bool) {

        if (swap.swapSteps.length == 1) {
            bool success = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(swap.sender, address(this), amount);
            if (!success) {
                return false;
            }
            (success, ) = _SwapTokens(swap.swapSteps[0].tokenIn, swap.swapSteps[0].tokenOut, amount, swap.sender, swap.swapSteps[0].dex, swap.swapSteps[0].data);
            if (!success) {
                bool __transferSuccess = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(address(this), swap.sender, amount);
                if (!__transferSuccess) {
                    IERC20(swap.swapSteps[0].tokenIn).safeTransferFrom(address(this), ProtocolAddress, amount);
                    emit PayTypes.ProtocolReceived(amount, swap.sender, swap.swapSteps[0].tokenIn);
                    return false;
                }
                return false;
            }
            else {
                uint256 balance = IERC20(swap.swapSteps[0].tokenIn).balanceOf(address(this));
                bool _transferSuccess = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(address(this), swap.sender, balance);
                if (!_transferSuccess) {
                    IERC20(swap.swapSteps[0].tokenIn).safeTransferFrom(address(this), ProtocolAddress, balance);
                    emit PayTypes.ProtocolReceived(amount, swap.sender, swap.swapSteps[0].tokenIn);
                    return false;
                }

                
            }
        } else {
            bool success = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(swap.sender, address(this), amount);
            if (!success) {
                return false;
            }
            uint256 amountIn = amount;
            uint256 amountOut;
            for (uint256 i = 0; i < swap.swapSteps.length; ++i) {   
                (success, amountOut) = _SwapTokens(swap.swapSteps[i].tokenIn, swap.swapSteps[i].tokenOut, amountIn, i == swap.swapSteps.length - 1 ? swap.sender : address(this), swap.swapSteps[i].dex, swap.swapSteps[i].data);
                if (!success) {
                    bool __transferSuccess = IERC20(swap.swapSteps[i].tokenIn).trySafeTransferFrom(address(this), swap.sender, amountIn);
                    if (!__transferSuccess) {
                        IERC20(swap.swapSteps[i].tokenIn).safeTransferFrom(address(this), ProtocolAddress, amountIn);
                        emit PayTypes.ProtocolReceived(amount, swap.sender, swap.swapSteps[0].tokenIn);
                        return false;
                    }
                    return false;
                }
                else {
                    amountIn = amountOut;
                    uint256 balance = IERC20(swap.swapSteps[i].tokenIn).balanceOf(address(this));
                    bool _transferSuccess = IERC20(swap.swapSteps[i].tokenIn).trySafeTransferFrom(address(this), swap.sender, balance);
                    if (!_transferSuccess) {
                        IERC20(swap.swapSteps[i].tokenIn).safeTransferFrom(address(this), ProtocolAddress, balance);
                        emit PayTypes.ProtocolReceived(amount, swap.sender, swap.swapSteps[0].tokenIn);
                        return false;
                    }
                }
            }

        }
        return true;
    }

    function convertReferralRewardsToUSDT(address user, address[] calldata tokens) external returns (uint256 distributedAmount) {
        address usdt = PolygonChainlink.ADDRESS_USDT;

        for (uint256 i = 0; i < tokens.length; i++) {
            uint256 rewardAmount = referralRewards[user][tokens[i]];
            if (rewardAmount == 0) continue;

            IERC20(tokens[i]).safeTransferFrom(ProtocolAddress, address(this), rewardAmount);

            if (tokens[i] == usdt) {
                distributedAmount += distributeReferralRewards(user, usdt, rewardAmount);
            }
            else {
                (, uint256 amountOut) = SwapTokens.UniswapV3(tokens[i], usdt, rewardAmount, ProtocolAddress, 1);
                if (amountOut > 0) {
                    distributedAmount += distributeReferralRewards(user, usdt, amountOut);
                }
            }

            referralRewards[user][tokens[i]] = 0;
        }

        uint256 usdtBalance = IERC20(usdt).balanceOf(address(this));
        if (usdtBalance > 0) {
            IERC20(usdt).safeTransfer(ProtocolAddress, usdtBalance);
        }
    }

    /**
    * @notice Swaps `amountIn` of `tokenIn` for `tokenOut` using Uniswap V3 and sends to `receiver`.
    * @dev Uses `exactInputSingle` for single-hop swaps. Assumes tokens are already transferred to this contract.
    * @param tokenIn The address of the input ERC20 token.
    * @param tokenOut The address of the output ERC20 token.
    * @param amountIn The amount of input tokens to swap.
    * @param receiver The recipient address for the output tokens.
    */
    function _SwapTokens(address tokenIn, address tokenOut, uint256 amountIn, address receiver, PayTypes.DEX dex, bytes calldata extraData) internal returns(bool success, uint256 result) {
        // For non-Curve routes, extraData can optionally encode uint256 minAmountOut.
        uint256 minAmountOut = 1;
        if (extraData.length >= 32 && dex != PayTypes.DEX.Curve) {
            minAmountOut = abi.decode(extraData, (uint256));
        }

        if (dex == PayTypes.DEX.UniswapV3) {
            return SwapTokens.UniswapV3(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.UniswapV2) {
            return SwapTokens.UniswapV2(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Sushiswap) {
            return SwapTokens.Sushiswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.QuickSwap) {
            return SwapTokens.Quickswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Pancakeswap) {
            return SwapTokens.Pancakeswap(tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Curve) {
            return _swapCurve(tokenIn, tokenOut, amountIn, receiver, extraData);
        }
        else {
            revert PayTypes.UnsupportedDEX(dex);
        }
    }

    function _getPriceInUsd1e8(address token) internal view returns (uint256) {
        if (token == PolygonChainlink.ADDRESS_USDT || token == PolygonChainlink.ADDRESS_USDC) {
            return CHAINLINK_DECIMALS;
        }

        AggregatorV3Interface aggregator = PolygonChainlink.getPriceFeedAddress(token, PolygonChainlink.ADDRESS_USDC);
        (uint80 roundId, int256 answer,, uint256 updatedAt, uint80 answeredInRound) = aggregator.latestRoundData();

        if (answer <= 0) {
            revert InvalidOraclePrice(token, address(aggregator), answer);
        }
        if (updatedAt == 0 || updatedAt > block.timestamp) {
            revert OracleTimestampInvalid(token, address(aggregator), updatedAt);
        }
        if (answeredInRound < roundId) {
            revert OracleRoundIncomplete(token, address(aggregator), roundId, answeredInRound);
        }

        uint32 heartbeat = PolygonChainlink.getHeartbeat(aggregator);
        if (heartbeat == 0) {
            revert OracleHeartbeatMissing(address(aggregator));
        }
        if (block.timestamp - updatedAt > heartbeat) {
            revert OraclePriceStale(token, address(aggregator), updatedAt, heartbeat);
        }

        uint8 feedDecimals = aggregator.decimals();
        if (feedDecimals > 18) {
            revert UnsupportedOracleDecimals(address(aggregator), feedDecimals);
        }

        return _scalePriceTo1e8(uint256(answer), feedDecimals);
    }

    function _scalePriceTo1e8(uint256 price, uint8 decimals) internal pure returns (uint256) {
        if (decimals == 8) return price;
        if (decimals < 8) return price * (10 ** (8 - decimals));
        return price / (10 ** (decimals - 8));
    }

    function _settlePerformanceFee(address user, address[] calldata tokens) internal returns (uint256 currentValue, uint256 fee) {
        currentValue = getPortfolioValue(user, tokens);
        uint256 hwm = highWaterMark[user];

        if (hwm == 0 || currentValue <= hwm) {
            if (hwm == 0) {
                highWaterMark[user] = currentValue;
            }
            emit PerformanceFeeSettled(user, currentValue, 0, 0);
            return (currentValue, 0);
        }

        uint256 profit = currentValue - hwm;
        fee = (profit * PERFORMANCE_BPS) / PERFORMANCE_DIVISOR;

        if (referrals[user] != address(0)) {
            // Referral payout is accounted from protocol revenue (same model as historical fee flow).
            referralRewards[user][PolygonChainlink.ADDRESS_USDT] += fee;
        }

        IERC20(PolygonChainlink.ADDRESS_USDT).safeTransferFrom(user, ProtocolAddress, fee);
        highWaterMark[user] = currentValue;

        emit PerformanceFeeSettled(user, currentValue, profit, fee);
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
}

