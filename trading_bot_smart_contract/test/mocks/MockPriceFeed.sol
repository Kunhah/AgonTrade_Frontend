// SPDX-License-Identifier: MIT
pragma solidity ^0.8.28;

import { IPriceFeed } from "../../src/interfaces/IPriceFeed.sol";

/// @notice Test stub for `IPriceFeed`. Returns whatever the test fixture
///         sets via `setPrice`, with USDT/USDC accessors exposed for the
///         referral-conversion path. Skips all the staleness / round-id
///         guards that real adapters perform.
contract MockPriceFeed is IPriceFeed {
    address public override usdt;
    address public override usdc;
    mapping(address => uint256) public price1e8; // token => price in 1e8

    constructor(address _usdt, address _usdc) {
        usdt = _usdt;
        usdc = _usdc;
    }

    function setPrice(address token, uint256 newPrice1e8) external {
        price1e8[token] = newPrice1e8;
    }

    function setStables(address _usdt, address _usdc) external {
        usdt = _usdt;
        usdc = _usdc;
    }

    function getPriceUsd1e8(address token) external view returns (uint256) {
        if (token == usdc || (usdt != address(0) && token == usdt)) {
            return 1e8;
        }
        uint256 p = price1e8[token];
        require(p != 0, "MockPriceFeed: price not set");
        return p;
    }
}
