// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { Ownable } from "@openzeppelin/contracts/access/Ownable.sol";
import { IERC20Permit } from "@openzeppelin/contracts/token/ERC20/extensions/IERC20Permit.sol";
import { EIP712 } from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";
import { MessageHashUtils } from "@openzeppelin/contracts/utils/cryptography/MessageHashUtils.sol";
import { ECDSA } from "@openzeppelin/contracts/utils/cryptography/ECDSA.sol";
import { SwapTokens } from "./libs/SwapTokens.sol";
import { PayTypes } from "./libs/PayTypes.sol";
import { AggregatorV3Interface } from "./interfaces/AggregatorV3Interface.sol";

contract SwapNoFee is Ownable {
    using SafeERC20 for IERC20;

    address public constant ProtocolAddress = address(0x9034249726000ac1DF25636bE95c6FfFB8228712);

    /// @notice Per-chain DEX routers, set once at deploy. The same bytecode runs
    ///         on any EVM chain — only these addresses differ per deployment.
    ///         A router left as `address(0)` means that DEX isn't available on
    ///         this chain and any swap routed to it reverts (RouterNotConfigured).
    ///         Curve (pool in calldata) and Aggregator (router in calldata) need
    ///         no preconfigured router, so they work on every chain regardless.
    address public immutable uniswapV3Router;
    address public immutable uniswapV2Router;
    address public immutable sushiswapRouter;
    address public immutable quickswapRouter;
    address public immutable pancakeswapRouter;

    /**
    * @dev Constructor. Pass the chain's router addresses (use address(0) for any
    *      DEX not deployed on the target chain).
    * @param _uniswapV3Router   Uniswap V3 SwapRouter
    * @param _uniswapV2Router   Uniswap V2 router
    * @param _sushiswapRouter   SushiSwap (V2-style) router
    * @param _quickswapRouter   QuickSwap (V2-style) router
    * @param _pancakeswapRouter PancakeSwap (V2-style) router
    */
    constructor(
        address _uniswapV3Router,
        address _uniswapV2Router,
        address _sushiswapRouter,
        address _quickswapRouter,
        address _pancakeswapRouter
    ) Ownable(msg.sender) {
        uniswapV3Router = _uniswapV3Router;
        uniswapV2Router = _uniswapV2Router;
        sushiswapRouter = _sushiswapRouter;
        quickswapRouter = _quickswapRouter;
        pancakeswapRouter = _pancakeswapRouter;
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
    function BatchSwap(PayTypes.Swap[] calldata swaps) public onlyOwner {
        bool[] memory success = new bool[](swaps.length);
        for (uint256 i = 0; i < swaps.length; i++) {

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

    /**
    * @notice Swaps `amountIn` of `tokenIn` for `tokenOut` using Uniswap V3 and sends to `receiver`.
    * @dev Uses `exactInputSingle` for single-hop swaps. Assumes tokens are already transferred to this contract.
    * @param tokenIn The address of the input ERC20 token.
    * @param tokenOut The address of the output ERC20 token.
    * @param amountIn The amount of input tokens to swap.
    * @param receiver The recipient address for the output tokens.
    */
    function _SwapTokens(address tokenIn, address tokenOut, uint256 amountIn, address receiver, PayTypes.DEX dex, bytes calldata extraData) internal returns(bool success, uint256 result) {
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
            return SwapTokens.UniswapV3(uniswapV3Router, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.UniswapV2) {
            return SwapTokens.UniswapV2(uniswapV2Router, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Sushiswap) {
            return SwapTokens.UniswapV2(sushiswapRouter, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.QuickSwap) {
            return SwapTokens.UniswapV2(quickswapRouter, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Pancakeswap) {
            return SwapTokens.UniswapV2(pancakeswapRouter, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else if (dex == PayTypes.DEX.Curve) {
            int128 i;
            int128 j;
            address pool;
            if (extraData.length >= 128) {
                (minAmountOut, i, j, pool) = abi.decode(extraData, (uint256, int128, int128, address));
            } else {
                (i, j, pool) = abi.decode(extraData, (int128, int128, address));
            }
            return SwapTokens.Curve(i, j, pool, tokenIn, tokenOut, amountIn, receiver, minAmountOut);
        }
        else {
            revert PayTypes.UnsupportedDEX(dex);
        }
    }

    /// @notice Sweep any stray balance to `ProtocolAddress`. A correct swap
    ///         leaves this contract holding nothing, so this only ever recovers
    ///         accidental dust. `token == address(0)` sweeps the native coin.
    event TokensRescued(address indexed token, address indexed to, uint256 amount);

    function rescueTokens(address token) external onlyOwner {
        uint256 amount;
        if (token == address(0)) {
            amount = address(this).balance;
            (bool ok, ) = ProtocolAddress.call{value: amount}("");
            require(ok, "native rescue failed");
        } else {
            amount = IERC20(token).balanceOf(address(this));
            IERC20(token).safeTransfer(ProtocolAddress, amount);
        }
        emit TokensRescued(token, ProtocolAddress, amount);
    }
}
