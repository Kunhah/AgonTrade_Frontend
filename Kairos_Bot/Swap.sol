// THIS CODE IS ONLY FOR EXAMPLE AND CONTEXT, CHANGES ON IT ARE NOT NECESSARY

// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { IERC20Permit } from "@openzeppelin/contracts/token/ERC20/extensions/IERC20Permit.sol";
import { EIP712 } from "@openzeppelin/contracts/utils/cryptography/EIP712.sol";
import { MessageHashUtils } from "@openzeppelin/contracts/utils/cryptography/MessageHashUtils.sol";
import { ECDSA } from "@openzeppelin/contracts/utils/cryptography/ECDSA.sol";
import { SwapTokens } from "./SwapTokens.sol";
import { ISwap } from "./interfaces/ISwap.sol";
import { StarkPayTypes } from "./libs/StarkPayTypes.sol";

contract Swap is ISwap {
   using SafeERC20 for IERC20;

   bytes32 private constant PERMIT_TYPEHASH =
       keccak256("Permit(address owner,address spender,uint256 value,uint256 nonce,uint256 deadline)");

   bytes32 private constant TYPE_HASH =
       keccak256("EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)");

   mapping (address => mapping (uint256 => StarkPayTypes.Payment[])) public PaymentsPercentage;

   mapping(address account => uint256) private _UserNonce;

   uint256 public nonce = 0;

   IERC20 public immutable LAMB;
   //IERC20 public constant LAMB = IERC20(0x0000000000000000000000000000000000000000); // LAMB token address, change it later

   address public constant FallBackAddress = address(0x0000000000000000000000000000000000000000);

   bytes32 private immutable _cachedDomainSeparator;
   uint256 private immutable _cachedChainId;
   address private immutable _cachedThis;

   bytes32 public constant _hashedName = keccak256(bytes("WoolPay"));
   bytes32 public constant _hashedVersion = keccak256(bytes("1"));

   //address public constant relayer = address(0x0000000000000000000000000000000000000000);

   /**
    * @dev Constructor
    * @param _LAMB The LAMB token address
    */
   constructor(address _LAMB) {
       LAMB = IERC20(_LAMB);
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
   function BatchSwap(StarkPayTypes.Swap[] calldata swaps) public {
       bool[] memory success = new bool[](swaps.length);
       for (uint256 i = 0; i < swaps.length; i++) {

           bool _success = _Swap(swaps[i], swaps[i].amount);
           if(_success) {
               CashBack(swaps[i].sender, 10);
           }
           success[i] = _success;
       }
       emit StarkPayTypes.BatchSwap(swaps, success);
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
   function _Swap(StarkPayTypes.Swap calldata swap, uint256 amount) internal returns(bool) {
       if (swap.swapSteps.length == 1) {
           bool success = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(swap.sender, address(this), amount);
           if (!success) {
               return false;
           }
           (success, ) = _SwapTokens(swap.swapSteps[0].tokenIn, swap.swapSteps[0].tokenOut, amount, swap.sender, swap.swapSteps[0].dex, swap.swapSteps[0].data);
           if (!success) {
               bool __transferSuccess = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(address(this), swap.sender, amount);
               if (!__transferSuccess) {
                   IERC20(swap.swapSteps[0].tokenIn).safeTransferFrom(address(this), FallBackAddress, amount);
                   return false;
               }
               return false;
           }
           else {
               uint256 balance = IERC20(swap.swapSteps[0].tokenIn).balanceOf(address(this));
               bool _transferSuccess = IERC20(swap.swapSteps[0].tokenIn).trySafeTransferFrom(address(this), swap.sender, balance);
               if (!_transferSuccess) {
                   IERC20(swap.swapSteps[0].tokenIn).safeTransferFrom(address(this), FallBackAddress, balance);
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
                       IERC20(swap.swapSteps[i].tokenIn).safeTransferFrom(address(this), FallBackAddress, amountIn);
                       return false;
                   }
                   return false;
               }
               else {
                   amountIn = amountOut;
                   uint256 balance = IERC20(swap.swapSteps[i].tokenIn).balanceOf(address(this));
                   bool _transferSuccess = IERC20(swap.swapSteps[i].tokenIn).trySafeTransferFrom(address(this), swap.sender, balance);
                   if (!_transferSuccess) {
                       IERC20(swap.swapSteps[i].tokenIn).safeTransferFrom(address(this), FallBackAddress, balance);
                       return false;
                   }
               }
           }
           //bool transferSuccess = IERC20(transaction.swapSteps[transaction.swapSteps.length - 1].tokenOut).trySafeTransfer(transaction.sender, amountOut); // DOS RIGHT HERE
           //if (!transferSuccess) {
               //IERC20(transaction.swapSteps[transaction.swapSteps.length - 1].tokenOut).safeTransfer(FallBackAddress, amountOut);
               // emit TransferOrSwapFailure(transaction.tokenIn, transaction.tokenOut, transaction.sender, transaction.receiver, amount, true, _nonce);
               //return false;
           //}
           // emit TransferOrSwapSuccess(transaction.tokenIn, transaction.tokenOut, transaction.sender, transaction.receiver, amount, true, _nonce);
           return true;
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
   function _SwapTokens(address tokenIn, address tokenOut, uint256 amountIn, address receiver, StarkPayTypes.DEX dex, bytes calldata extraData) internal returns(bool success, uint256 result) {

       if (dex == StarkPayTypes.DEX.UniswapV3) {
           return SwapTokens.UniswapV3(tokenIn, tokenOut, amountIn, receiver);
       }
       else if (dex == StarkPayTypes.DEX.UniswapV2) {
           return SwapTokens.UniswapV2(tokenIn, tokenOut, amountIn, receiver);
       }
       else if (dex == StarkPayTypes.DEX.Sushiswap) {
           return SwapTokens.Sushiswap(tokenIn, tokenOut, amountIn, receiver);
       }
       else if (dex == StarkPayTypes.DEX.Pancakeswap) {
           return SwapTokens.Pancakeswap(tokenIn, tokenOut, amountIn, receiver);
       }
       else if (dex == StarkPayTypes.DEX.Curve) {
           address pool = abi.decode(extraData, (address));
           return SwapTokens.Curve(pool, tokenIn, tokenOut, amountIn, receiver);
       }
       else {
           revert StarkPayTypes.UnsupportedDEX(dex);
       }
   }

   /**
    * Function to cashback LAMB tokens
    * @param sender The address that will receive the LAMB tokens
    * @param amount The amount that will be given back to the caller of the function
    */
   function CashBack(address sender, uint256 amount) private {
       LAMB.safeTransfer(sender, amount);
       emit StarkPayTypes.CashBackSuccess(amount);
   }
}



// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

library StarkPayTypes {

   struct Transaction {
       SwapStep[] swapSteps;
       address sender;
       address receiver;
       uint256 amount;
   }

   struct Swap {
       SwapStep[] swapSteps;
       address sender;
       uint256 amount;
   }

   struct SwapStep {
       address tokenIn;
       address tokenOut;
       DEX dex;
       bytes data;
   }

   struct Payment {
       address tokenOut;
       uint96 readyTimestamp;
       address receiver;
       uint96 percentage;
   }

   struct MakePayment {
       SwapStep[] swapSteps;
   }

   struct PermitData {
       uint256 value;
       uint256 deadline;
       uint8 v;
       bytes32 r;
       bytes32 s;
   }

   enum DEX {
       UniswapV2,
       UniswapV3,
       Sushiswap,
       Pancakeswap,
       Curve,
       Balancer,
       dYdX,
       ONEinch,
       Compound,
       Aave,
       mStable,
       GMX,
       BinanceDex,
       HuobiDex
   }

   //event Batch(bytes32 hash, uint256 nonce);

   event BatchTransaction(Transaction[] transactions, uint256 indexed nonce, bool[] success);

   event BatchSwap(Swap[] swaps, bool[] success);

   //event TransferOrSwapSuccess(address tokenIn, address tokenOut, address sender, address receiver, uint256 amount, bool swap, uint256 nonce);

   //event TransferOrSwapFailure(address tokenIn, address tokenOut, address sender, address receiver, uint256 amount, bool swap, uint256 nonce);

   event CashBackSuccess(uint256 amount);

   event InvalidSigner(address signer, address sender);

   event ExpiredSignature(uint256 deadline, uint256 now);

   event PermitIsNotEnough(uint256 amount, uint256 permitAmount);

   //event LowLevelCallSuccess(address to, bytes data, bytes returnData);

   //event LowLevelCallFailure(address to, bytes data);

   error UnsupportedDEX(DEX dex);

   error InvalidLength(uint256 length_1, uint256 length_2);

   error InvalidLength3(uint256 length_1, uint256 length_2, uint256 length_3);

   error MakePaymentsIsNotReady(uint96 readyTimestamp, uint256 block_timestamp);
}
