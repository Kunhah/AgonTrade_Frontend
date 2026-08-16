// SPDX-License-Identifier: MIT
pragma solidity ^0.8.18;

import "@openzeppelin/contracts/token/ERC20/ERC20.sol";

/// @notice Test ERC20 with configurable decimals plus mint/burn helpers.
///         The third constructor argument is interpreted as `decimals` (the
///         legacy "initialSupply" interpretation has been replaced; existing
///         tests that passed `18` continue to work because that's already the
///         default OpenZeppelin decimal value).
contract MockERC20 is ERC20 {
    uint8 private immutable _customDecimals;

    constructor(string memory name_, string memory symbol_, uint8 decimals_) ERC20(name_, symbol_) {
        _customDecimals = decimals_;
    }

    function decimals() public view override returns (uint8) {
        return _customDecimals;
    }

    function mint(address to, uint256 amount) external {
        _mint(to, amount);
    }

    /// @dev Convenience alias used by aggregator-router mocks.
    function mintTo(address to, uint256 amount) external {
        _mint(to, amount);
    }

    function burn(address from, uint256 amount) external {
        _burn(from, amount);
    }

    /// @dev Convenience alias used by aggregator-router mocks.
    function burnFrom(address from, uint256 amount) external {
        _burn(from, amount);
    }
}
