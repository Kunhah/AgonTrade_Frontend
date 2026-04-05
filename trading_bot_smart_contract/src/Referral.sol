// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import { Ownable } from "@openzeppelin/contracts/access/Ownable.sol";
import { IERC20 } from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import { SafeERC20 } from "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";

abstract contract ReferralSystem is Ownable {
    using SafeERC20 for IERC20;

    mapping(address => bool) public approvedSeller;
    mapping(address => address) public referrals;

    event ReferralRegistered(address indexed user, address indexed referrer);
    event ReferralPaid(address indexed referrer, uint256 amount, uint8 level);

    error NotAnApprovedSeller(address seller);
    error CircularReferral();
    error SellerCanNotSetReferrer(address seller);
    error SelfReferral(address account);
    error ReferralAlreadyRegistered(address account, address currentReferrer);
    error ZeroAmount();

    uint256 constant TOTAL_PERCENTAGE = 1_000_000; // 100%

    constructor() Ownable(msg.sender) {}

    function registerReferral(address _referral, address _referrer) external onlyOwner {
        _setReferral(_referral, _referrer);

        emit ReferralRegistered(_referral, _referrer);
    }

    function registerReferral(address _referrer) external {
        _setReferral(msg.sender, _referrer);

        emit ReferralRegistered(msg.sender, _referrer);
    }

    /// @notice Distribute referral rewards up to 3 levels
    function distributeReferralRewards(address user, address token, uint256 amount) internal returns (uint256 distributedAmount) {
        
        require(amount != 0, ZeroAmount());
        uint256 remaining = amount;
        address current = referrals[user];
        uint24[5] memory levelPercentages = getPercentages();

        for (uint8 i = 0; i < 3 && current != address(0); i++) {
            uint256 reward = (amount * levelPercentages[i]) / TOTAL_PERCENTAGE;
            distributedAmount += reward;
            if (reward > 0) {
                IERC20(token).safeTransfer(current, reward);
                emit ReferralPaid(current, reward, i + 1);
                remaining -= reward;
            }
            current = referrals[current];
        }
    }

    function getReferrer(address user) external view returns (address) {
        return referrals[user];
    }

    function modifySeller(address _seller, bool _approved) external onlyOwner {
        approvedSeller[_seller] = _approved;
    }
    
    function getPercentages() public pure returns (uint24[5] memory) {
        return [600_000, 100_000, 50_000, 0, 0]; // 3 active levels, 2 reserved slots
    }

    function _setReferral(address account, address referrer) internal {
        if (!approvedSeller[referrer]) {
            revert NotAnApprovedSeller(referrer);
        }
        if (approvedSeller[account]) {
            revert SellerCanNotSetReferrer(account);
        }
        if (account == referrer) {
            revert SelfReferral(account);
        }
        if (referrals[account] != address(0)) {
            revert ReferralAlreadyRegistered(account, referrals[account]);
        }

        referrals[account] = referrer;
        _assertNoCircularReferral(account);
    }

    function _assertNoCircularReferral(address origin) internal view {
        address current = origin;
        for (uint256 depth = 0; depth < 4 && current != address(0); depth++) {
            current = referrals[current];
            if (current == origin) {
                revert CircularReferral();
            }
        }
    }
}
