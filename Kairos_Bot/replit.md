# Overview

This is a Rust-based cryptocurrency trading bot designed for automated trading on exchanges like Binance. The bot supports multiple trading pairs simultaneously through multi-threading, implements various stop-loss and take-profit strategies, and can operate in both simulation and live trading modes. The system includes backtesting capabilities, a coordination server for instance management, and comprehensive trading analytics.

# User Preferences

Preferred communication style: Simple, everyday language.

# System Architecture

## Core Trading Engine
- **Multi-threaded Design**: Each trading pair runs in its own thread, allowing concurrent trading across multiple cryptocurrencies
- **Configurable Parameters**: Extensive command-line argument system supporting sensitivity factors, thresholds, stop-loss levels, and take-profit settings
- **Modular Broker Support**: Abstract broker interface allows integration with different exchanges (currently supporting Binance)

## Trading Strategy Components
- **Sensitivity-based Decision Making**: Separate sensitivity factors for buy and sell decisions with exponential scaling
- **Multiple Stop-loss Mechanisms**: Partial stop-loss, lower-half average stop-loss, and last-price stop-loss protection
- **Adaptive Threshold System**: Dynamic threshold adjustment based on market conditions and price movements
- **Take-profit Strategies**: Configurable partial and full take-profit levels

## Market Data Integration
- **WebSocket Connections**: Real-time market data streaming from exchange APIs
- **REST API Integration**: Order execution and account management through exchange REST APIs
- **Data Processing Pipeline**: Real-time price analysis and trading signal generation

## Instance Coordination
- **Coordination Server**: Python-based TCP server for managing multiple bot instances
- **Resource Management**: Prevents conflicts between multiple trading instances
- **Instance Tracking**: Centralized coordination for distributed trading operations

## Backtesting Framework
- **Historical Data Processing**: CSV-based historical data analysis
- **Strategy Validation**: Performance testing of trading strategies against historical data
- **Risk Assessment**: Comprehensive analysis of strategy performance metrics

## Configuration Management
- **Environment Variables**: Secure API key and configuration management through .env files
- **Command-line Interface**: Extensive parameter configuration for fine-tuning trading behavior
- **Multi-asset Support**: Simultaneous trading across different cryptocurrency pairs

## Utilities and Support Tools
- **Hash Generation**: Cryptographic utilities for secure operations
- **Clear Screen Functionality**: Terminal management for better user experience
- **Logging and Monitoring**: Comprehensive logging system for trade execution and system events

# External Dependencies

## Cryptocurrency Exchange APIs
- **Binance API**: Primary exchange integration for market data and trade execution
- **WebSocket Streams**: Real-time price feeds and order book updates
- **REST Endpoints**: Account management, order placement, and trade history

## Development and Build Tools
- **Rust Ecosystem**: Core language with extensive crate dependencies including tokio for async operations, serde for serialization, and reqwest for HTTP clients
- **Python Coordination Server**: TCP-based instance management system
- **AWS Security**: AWS-LC cryptographic library for secure operations

## Data Processing Libraries
- **CSV Processing**: Historical data analysis and backtesting capabilities
- **HTTP/WebSocket Clients**: Network communication with exchange APIs
- **Serialization**: JSON and binary data processing for API communication

## System Dependencies
- **Cross-platform Support**: Windows, Linux, and macOS compatibility
- **Async Runtime**: Tokio-based asynchronous execution for high-performance trading
- **Cryptographic Libraries**: Secure handling of API credentials and trading data