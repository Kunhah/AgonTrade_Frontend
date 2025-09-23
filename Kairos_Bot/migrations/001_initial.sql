-- Kairos Trading Bot Platform Database Schema
-- Fortune's Right Moment

-- Users table with authentication
CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username VARCHAR(255) UNIQUE NOT NULL,
    password_hash VARCHAR(64) NOT NULL, -- Keccak256 hash
    email VARCHAR(255),
    tier INTEGER NOT NULL DEFAULT 0, -- 0: Free, 1: Pro, 2: Advanced, 3: VIP
    max_active_bots INTEGER NOT NULL DEFAULT 1,
    max_active_bots_full INTEGER NOT NULL DEFAULT 0,
    amount_tradeable DECIMAL(15,2) NOT NULL DEFAULT 2000.00,
    amount_traded DECIMAL(15,2) NOT NULL DEFAULT 0.00,
    max_online_backtests INTEGER NOT NULL DEFAULT 0,
    amount_online_backtests INTEGER NOT NULL DEFAULT 0,
    reset_timestamp TIMESTAMP WITH TIME ZONE DEFAULT NOW() + INTERVAL '30 days',
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Trading bots table
CREATE TABLE IF NOT EXISTS trading_bots (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    broker VARCHAR(50) NOT NULL DEFAULT 'binance',
    symbol VARCHAR(20) NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    is_minimal BOOLEAN NOT NULL DEFAULT true,
    simulation_mode BOOLEAN NOT NULL DEFAULT true,
    
    -- Trading parameters
    sensitivity_buy DECIMAL(10,6) NOT NULL DEFAULT 1.0,
    sensitivity_sell DECIMAL(10,6) NOT NULL DEFAULT 1.0,
    threshold DECIMAL(10,6) NOT NULL DEFAULT 0.95,
    quantity DECIMAL(15,8) NOT NULL,
    
    -- Stop loss parameters
    stop_loss_partial DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    stop_loss_lower_half_average DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    stop_loss_last DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    stop_loss_trailing_start DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    stop_loss_trailing_end DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    
    -- Take profit parameters
    take_profit_partial DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    take_profit_lower_half_average DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    take_profit_last DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    take_profit_trailing_start DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    take_profit_trailing_end DECIMAL(10,6) NOT NULL DEFAULT 0.05,
    
    -- Technical indicators periods
    ema_short_period INTEGER NOT NULL DEFAULT 200,
    ema_long_period INTEGER NOT NULL DEFAULT 1000,
    bollinger_period INTEGER NOT NULL DEFAULT 250,
    signal_period INTEGER NOT NULL DEFAULT 180,
    tenkan_period INTEGER NOT NULL DEFAULT 9,
    kijun_period INTEGER NOT NULL DEFAULT 26,
    senkou_span_b_period INTEGER NOT NULL DEFAULT 52,
    chikou_span_period INTEGER NOT NULL DEFAULT 26,
    
    -- Strategy exponents
    ema_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.5,
    bollinger_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.15,
    macd_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.25,
    rsi_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.15,
    vwap_exponent DECIMAL(10,6) NOT NULL DEFAULT 3.0,
    ichimoku_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.2,
    selling_exponent DECIMAL(10,6) NOT NULL DEFAULT 1.0,
    
    -- API credentials (encrypted)
    api_key_encrypted TEXT,
    secret_key_encrypted TEXT,
    
    -- Performance metrics
    profit DECIMAL(15,8) NOT NULL DEFAULT 0.0,
    total_trades INTEGER NOT NULL DEFAULT 0,
    winning_trades INTEGER NOT NULL DEFAULT 0,
    
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    updated_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Trading history table
CREATE TABLE IF NOT EXISTS trading_history (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bot_id UUID NOT NULL REFERENCES trading_bots(id) ON DELETE CASCADE,
    order_type VARCHAR(10) NOT NULL, -- BUY, SELL
    quantity DECIMAL(15,8) NOT NULL,
    price DECIMAL(15,8) NOT NULL,
    total_amount DECIMAL(15,8) NOT NULL,
    profit_loss DECIMAL(15,8),
    timestamp TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Technical indicators data table
CREATE TABLE IF NOT EXISTS technical_indicators (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bot_id UUID NOT NULL REFERENCES trading_bots(id) ON DELETE CASCADE,
    timestamp TIMESTAMP WITH TIME ZONE DEFAULT NOW(),
    
    -- Price data
    price DECIMAL(15,8) NOT NULL,
    volume DECIMAL(20,8) NOT NULL,
    
    -- EMA indicators
    short_ema DECIMAL(15,8),
    long_ema DECIMAL(15,8),
    
    -- Bollinger Bands
    upper_band DECIMAL(15,8),
    lower_band DECIMAL(15,8),
    middle_band DECIMAL(15,8),
    
    -- MACD
    macd DECIMAL(15,8),
    signal DECIMAL(15,8),
    histogram DECIMAL(15,8),
    
    -- RSI
    rsi DECIMAL(10,6),
    
    -- VWAP
    vwap DECIMAL(15,8),
    
    -- Ichimoku Cloud
    tenkan_sen DECIMAL(15,8),
    kijun_sen DECIMAL(15,8),
    senkou_span_a DECIMAL(15,8),
    senkou_span_b DECIMAL(15,8),
    chikou_span DECIMAL(15,8)
);

-- Monte Carlo simulation results
CREATE TABLE IF NOT EXISTS monte_carlo_simulations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    bot_id UUID NOT NULL REFERENCES trading_bots(id) ON DELETE CASCADE,
    simulation_name VARCHAR(255) NOT NULL,
    iterations INTEGER NOT NULL,
    initial_balance DECIMAL(15,8) NOT NULL,
    final_balance_avg DECIMAL(15,8) NOT NULL,
    final_balance_std DECIMAL(15,8) NOT NULL,
    max_drawdown DECIMAL(15,8) NOT NULL,
    win_rate DECIMAL(10,6) NOT NULL,
    sharpe_ratio DECIMAL(10,6),
    parameters JSONB NOT NULL,
    created_at TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

-- Indexes for performance
CREATE INDEX IF NOT EXISTS idx_trading_bots_user_id ON trading_bots(user_id);
CREATE INDEX IF NOT EXISTS idx_trading_bots_symbol ON trading_bots(symbol);
CREATE INDEX IF NOT EXISTS idx_trading_history_bot_id ON trading_history(bot_id);
CREATE INDEX IF NOT EXISTS idx_trading_history_timestamp ON trading_history(timestamp);
CREATE INDEX IF NOT EXISTS idx_technical_indicators_bot_id ON technical_indicators(bot_id);
CREATE INDEX IF NOT EXISTS idx_technical_indicators_timestamp ON technical_indicators(timestamp);