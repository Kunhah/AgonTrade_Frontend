// SPDX-License-Identifier: UNLICENSED
pragma solidity ^0.8.28;

import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import { Ownable } from "@openzeppelin/contracts/access/Ownable.sol";
import { ReentrancyGuard } from "@openzeppelin/contracts/utils/ReentrancyGuard.sol";
import { Pausable } from "@openzeppelin/contracts/utils/Pausable.sol";
import { RouterSwap } from "./libs/RouterSwap.sol";

/// @title ArbitrageExecutor
/// @notice Non-custodial, atomic on-chain arbitrage.
///
/// The custody model is the whole point of this contract. The user keeps their
/// funds in their own wallet; they grant this contract an ERC20 allowance and
/// flip an on-chain authorization switch (`setAuthorization`) — both signed
/// from their own wallet (MetaMask / WalletConnect / etc.). An off-chain
/// operator (`owner`) then submits arbitrage opportunities on their behalf.
///
/// Every execution is a single atomic transaction that:
///   1. pulls `amountIn` of `tokenIn` from the user,
///   2. walks a cycle of swaps across an owner-curated *whitelist* of routers,
///   3. asserts the cycle ended in the same token it started
///      (`tokenIn == tokenOut`) and produced at least `amountIn + minProfit`,
///   4. takes a small platform fee on the traded volume (notional), and
///   5. returns principal + net profit to the user — all before the tx ends.
///
/// The contract therefore never holds user funds between transactions, and the
/// user's downside is provably bounded: if the cycle is not profitable the
/// whole transaction reverts and they keep their tokens (the operator eats the
/// gas). This is what makes it safe to grant the operator a standing
/// authorization.
contract ArbitrageExecutor is Ownable, ReentrancyGuard, Pausable {
    using SafeERC20 for IERC20;
    using RouterSwap for address;

    uint16 public constant MAX_FEE_BPS = 100; // 1% of volume, hard cap
    uint256 private constant FEE_DIVISOR = 10_000;

    /// @notice One hop of an arbitrage cycle.
    /// @param router       Router/pool to route through; must be whitelisted.
    /// @param tokenIn      Token sold this hop.
    /// @param tokenOut     Token bought this hop.
    /// @param minAmountOut Per-hop slippage floor.
    /// @param extra        Kind-specific encoding (see RouterSwap): V3 fee tier
    ///                     or Curve coin indices; empty for V2.
    struct ArbStep {
        address router;
        address tokenIn;
        address tokenOut;
        uint256 minAmountOut;
        bytes extra;
    }

    /// @notice Per-user opt-in. `enabled` is the standing authorization the
    ///         dApp asks the user to sign. `maxAmountPerTrade` is an optional
    ///         extra cap on `amountIn` (in the units of whatever token is being
    ///         traded; 0 = no cap, rely on the ERC20 allowance instead).
    struct Authorization {
        bool enabled;
        uint256 maxAmountPerTrade;
    }

    /// @notice Whitelisted routers and the AMM ABI each one speaks.
    mapping(address => bool) public routerAllowed;
    mapping(address => RouterSwap.Kind) public routerKind;

    /// @notice User opt-ins. Keyed by the user's wallet address.
    mapping(address => Authorization) public authorizations;

    /// @notice Platform fee on traded volume (notional), in basis points.
    uint16 public feeBps;

    /// @notice Where the platform fee is sent.
    address public feeRecipient;

    error ZeroAddress();
    error RouterNotAllowed(address router);
    error NotAuthorized(address user);
    error AmountExceedsUserCap(uint256 amountIn, uint256 cap);
    error NoSteps();
    error NotACycle(address tokenIn, address tokenOut);
    error StepTokenMismatch(uint256 index, address prevTokenOut, address tokenIn);
    error Unprofitable(uint256 grossOut, uint256 required);
    error FeeBpsAboveCap(uint16 feeBps, uint16 cap);

    event RouterSet(address indexed router, RouterSwap.Kind kind, bool allowed);
    event AuthorizationSet(address indexed user, bool enabled, uint256 maxAmountPerTrade);
    event FeeBpsSet(uint16 feeBps);
    event FeeRecipientSet(address indexed feeRecipient);
    event ArbitrageExecuted(
        address indexed user, address indexed token, uint256 amountIn, uint256 grossOut, uint256 profit, uint256 fee
    );
    event TokensRescued(address indexed token, address indexed to, uint256 amount);

    /// @param _owner        Operator that submits arbitrage (and curates the
    ///                      router whitelist).
    /// @param _feeRecipient Where platform fees on the traded volume (notional) accrue.
    /// @param _feeBps       Initial platform fee on the traded volume (notional) (<= MAX_FEE_BPS).
    constructor(address _owner, address _feeRecipient, uint16 _feeBps) Ownable(_owner) {
        if (_feeRecipient == address(0)) revert ZeroAddress();
        if (_feeBps > MAX_FEE_BPS) revert FeeBpsAboveCap(_feeBps, MAX_FEE_BPS);
        feeRecipient = _feeRecipient;
        feeBps = _feeBps;
        emit FeeRecipientSet(_feeRecipient);
        emit FeeBpsSet(_feeBps);
    }

    /* -------------------------------------------------------------------- */
    /*                          User-facing (opt-in)                        */
    /* -------------------------------------------------------------------- */

    /// @notice Called by the user from their own wallet. This is the on-chain
    ///         "approval" the dApp requests (alongside the ERC20 `approve`).
    ///         Setting `enabled = false` instantly revokes the operator.
    /// @param enabled            Whether the operator may arbitrage for the caller.
    /// @param maxAmountPerTrade  Optional per-trade cap on `amountIn` (0 = none).
    function setAuthorization(bool enabled, uint256 maxAmountPerTrade) external {
        authorizations[msg.sender] = Authorization({ enabled: enabled, maxAmountPerTrade: maxAmountPerTrade });
        emit AuthorizationSet(msg.sender, enabled, maxAmountPerTrade);
    }

    /// @notice Convenience revoke. Equivalent to `setAuthorization(false, 0)`.
    function revokeAuthorization() external {
        delete authorizations[msg.sender];
        emit AuthorizationSet(msg.sender, false, 0);
    }

    /* -------------------------------------------------------------------- */
    /*                          Operator: execution                         */
    /* -------------------------------------------------------------------- */

    /// @notice Execute one atomic arbitrage cycle on behalf of `user`.
    /// @dev    onlyOwner: the operator already verified the opportunity
    ///         off-chain. The on-chain guards (cycle check, whitelist,
    ///         `minProfit`) make a malicious or buggy operator unable to lose
    ///         the user's funds — the worst case is a reverted, gas-wasting tx.
    /// @param user      Wallet whose funds are arbitraged (must have authorized
    ///                  and granted an allowance for `steps[0].tokenIn`).
    /// @param steps     The swap cycle. `steps[i].tokenOut` must equal
    ///                  `steps[i+1].tokenIn`, and the first input token must
    ///                  equal the last output token.
    /// @param amountIn  Amount of `steps[0].tokenIn` to deploy.
    /// @param minProfit Minimum profit (in `tokenIn` units) over `amountIn`,
    ///                  required for the tx to succeed.
    function executeArbitrage(address user, ArbStep[] calldata steps, uint256 amountIn, uint256 minProfit)
        external
        onlyOwner
        nonReentrant
        whenNotPaused
        returns (uint256 profit)
    {
        if (steps.length == 0) revert NoSteps();

        Authorization memory auth = authorizations[user];
        if (!auth.enabled) revert NotAuthorized(user);
        if (auth.maxAmountPerTrade != 0 && amountIn > auth.maxAmountPerTrade) {
            revert AmountExceedsUserCap(amountIn, auth.maxAmountPerTrade);
        }

        address tokenIn = steps[0].tokenIn;
        address tokenOut = steps[steps.length - 1].tokenOut;
        if (tokenIn != tokenOut) revert NotACycle(tokenIn, tokenOut);

        // Pull the principal from the user into this contract for the duration
        // of the cycle. It is fully released back below before the tx returns.
        IERC20(tokenIn).safeTransferFrom(user, address(this), amountIn);

        // Walk the cycle. Each hop feeds the next; all output lands here.
        uint256 amount = amountIn;
        for (uint256 i = 0; i < steps.length; i++) {
            ArbStep calldata step = steps[i];
            if (!routerAllowed[step.router]) revert RouterNotAllowed(step.router);
            if (i > 0 && steps[i - 1].tokenOut != step.tokenIn) {
                revert StepTokenMismatch(i, steps[i - 1].tokenOut, step.tokenIn);
            }
            amount = RouterSwap.swap(
                step.router, routerKind[step.router], step.tokenIn, step.tokenOut, amount, step.minAmountOut, step.extra
            );
        }

        uint256 required = amountIn + minProfit;
        if (amount < required) revert Unprofitable(amount, required);

        // Volume-based platform fee on the notional deployed.
        uint256 fee = (amountIn * feeBps) / FEE_DIVISOR;
        // Principal-protection invariant: the user must always receive at least
        // their principal back after the fee. If gross profit cannot cover the
        // volume fee, revert so no principal is ever consumed by the fee.
        if (amount < amountIn + fee) revert Unprofitable(amount, amountIn + fee);

        profit = amount - amountIn; // gross profit, reported in the event
        if (fee > 0) {
            IERC20(tokenIn).safeTransfer(feeRecipient, fee);
        }
        // Principal + net profit straight back to the user, same transaction.
        IERC20(tokenIn).safeTransfer(user, amount - fee);

        emit ArbitrageExecuted(user, tokenIn, amountIn, amount, profit, fee);
    }

    /* -------------------------------------------------------------------- */
    /*                          Owner: configuration                        */
    /* -------------------------------------------------------------------- */

    /// @notice Add/update/remove a router in the whitelist.
    function setRouter(address router, RouterSwap.Kind kind, bool allowed) external onlyOwner {
        if (router == address(0)) revert ZeroAddress();
        routerAllowed[router] = allowed;
        routerKind[router] = kind;
        emit RouterSet(router, kind, allowed);
    }

    /// @notice Batch whitelist setup (e.g. at deploy time).
    function setRouters(address[] calldata routers, RouterSwap.Kind[] calldata kinds, bool allowed) external onlyOwner {
        if (routers.length != kinds.length) revert NoSteps();
        for (uint256 i = 0; i < routers.length; i++) {
            if (routers[i] == address(0)) revert ZeroAddress();
            routerAllowed[routers[i]] = allowed;
            routerKind[routers[i]] = kinds[i];
            emit RouterSet(routers[i], kinds[i], allowed);
        }
    }

    function setFeeBps(uint16 _feeBps) external onlyOwner {
        if (_feeBps > MAX_FEE_BPS) revert FeeBpsAboveCap(_feeBps, MAX_FEE_BPS);
        feeBps = _feeBps;
        emit FeeBpsSet(_feeBps);
    }

    function setFeeRecipient(address _feeRecipient) external onlyOwner {
        if (_feeRecipient == address(0)) revert ZeroAddress();
        feeRecipient = _feeRecipient;
        emit FeeRecipientSet(_feeRecipient);
    }

    function pause() external onlyOwner {
        _pause();
    }

    function unpause() external onlyOwner {
        _unpause();
    }

    /// @notice Sweep dust or tokens accidentally sent to the contract. Cannot
    ///         touch user funds, because none are ever held between txs.
    function rescueTokens(address token, address to, uint256 amount) external onlyOwner {
        if (to == address(0)) revert ZeroAddress();
        IERC20(token).safeTransfer(to, amount);
        emit TokensRescued(token, to, amount);
    }
}
