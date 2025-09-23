use rust_decimal::{Decimal, prelude::FromPrimitive};
use crate::trading::indicators::{TechnicalIndicatorCalculator, IchimokuCloud};
use crate::models::TradingBot;

#[derive(Debug, Clone)]
pub struct TradingSignal {
    pub buy_strength: Decimal,
    pub sell_strength: Decimal,
    pub recommendation: String,
    pub confidence: Decimal,
    pub reasons: Vec<String>,
}

impl TradingSignal {
    pub fn new() -> Self {
        Self {
            buy_strength: Decimal::ZERO,
            sell_strength: Decimal::ZERO,
            recommendation: "HOLD".to_string(),
            confidence: Decimal::ZERO,
            reasons: Vec::new(),
        }
    }

    pub fn add_buy_signal(&mut self, strength: Decimal, reason: &str) {
        self.buy_strength += strength;
        self.reasons.push(format!("BUY: {}", reason));
    }

    pub fn add_sell_signal(&mut self, strength: Decimal, reason: &str) {
        self.sell_strength += strength;
        self.reasons.push(format!("SELL: {}", reason));
    }

    pub fn finalize(&mut self, sensitivity_buy: Decimal, sensitivity_sell: Decimal) {
        self.buy_strength *= sensitivity_buy;
        self.sell_strength *= sensitivity_sell;

        if self.buy_strength > self.sell_strength {
            let difference = self.buy_strength - self.sell_strength;
            if difference > Decimal::from_f64(1.5).unwrap() {
                self.recommendation = "STRONG_BUY".to_string();
                self.confidence = difference.min(Decimal::from(10));
            } else if difference > Decimal::from_f64(0.5).unwrap() {
                self.recommendation = "BUY".to_string();
                self.confidence = difference;
            } else {
                self.recommendation = "WEAK_BUY".to_string();
                self.confidence = difference;
            }
        } else if self.sell_strength > self.buy_strength {
            let difference = self.sell_strength - self.buy_strength;
            if difference > Decimal::from_f64(1.5).unwrap() {
                self.recommendation = "STRONG_SELL".to_string();
                self.confidence = difference.min(Decimal::from(10));
            } else if difference > Decimal::from_f64(0.5).unwrap() {
                self.recommendation = "SELL".to_string();
                self.confidence = difference;
            } else {
                self.recommendation = "WEAK_SELL".to_string();
                self.confidence = difference;
            }
        } else {
            self.recommendation = "HOLD".to_string();
            self.confidence = Decimal::ZERO;
        }
    }
}

pub struct EnhancedTradingStrategy {
    pub calculator: TechnicalIndicatorCalculator,
}

impl EnhancedTradingStrategy {
    pub fn new() -> Self {
        Self {
            calculator: TechnicalIndicatorCalculator::default(),
        }
    }

    pub fn analyze(&mut self, 
                   bot: &TradingBot, 
                   current_price: Decimal, 
                   volume: Decimal, 
                   high: Decimal, 
                   low: Decimal) -> TradingSignal {
        
        // Add new price data
        self.calculator.add_price_data(current_price, volume, high, low);

        let mut signal = TradingSignal::new();

        // EMA Strategy
        if let Some(ema_signal) = self.calculate_ema_strategy(bot, current_price) {
            signal.buy_strength += ema_signal.0 * bot.ema_exponent;
            signal.sell_strength += ema_signal.1 * bot.ema_exponent;
            if ema_signal.0 > Decimal::ZERO {
                signal.reasons.push("EMA crossover bullish".to_string());
            }
            if ema_signal.1 > Decimal::ZERO {
                signal.reasons.push("EMA crossover bearish".to_string());
            }
        }

        // Bollinger Bands Strategy
        if let Some(bb_signal) = self.calculate_bollinger_strategy(bot, current_price) {
            signal.buy_strength += bb_signal.0 * bot.bollinger_exponent;
            signal.sell_strength += bb_signal.1 * bot.bollinger_exponent;
            if bb_signal.0 > Decimal::ZERO {
                signal.reasons.push("Bollinger Bands oversold".to_string());
            }
            if bb_signal.1 > Decimal::ZERO {
                signal.reasons.push("Bollinger Bands overbought".to_string());
            }
        }

        // MACD Strategy
        if let Some(macd_signal) = self.calculate_macd_strategy(bot) {
            signal.buy_strength += macd_signal.0 * bot.macd_exponent;
            signal.sell_strength += macd_signal.1 * bot.macd_exponent;
            if macd_signal.0 > Decimal::ZERO {
                signal.reasons.push("MACD bullish crossover".to_string());
            }
            if macd_signal.1 > Decimal::ZERO {
                signal.reasons.push("MACD bearish crossover".to_string());
            }
        }

        // RSI Strategy
        if let Some(rsi_signal) = self.calculate_rsi_strategy(bot) {
            signal.buy_strength += rsi_signal.0 * bot.rsi_exponent;
            signal.sell_strength += rsi_signal.1 * bot.rsi_exponent;
            if rsi_signal.0 > Decimal::ZERO {
                signal.reasons.push("RSI oversold".to_string());
            }
            if rsi_signal.1 > Decimal::ZERO {
                signal.reasons.push("RSI overbought".to_string());
            }
        }

        // VWAP Strategy
        if let Some(vwap_signal) = self.calculate_vwap_strategy(bot, current_price) {
            signal.buy_strength += vwap_signal.0 * bot.vwap_exponent;
            signal.sell_strength += vwap_signal.1 * bot.vwap_exponent;
            if vwap_signal.0 > Decimal::ZERO {
                signal.reasons.push("Price above VWAP".to_string());
            }
            if vwap_signal.1 > Decimal::ZERO {
                signal.reasons.push("Price below VWAP".to_string());
            }
        }

        // Enhanced Ichimoku Cloud Strategy (Fixed)
        if let Some(ichimoku_signal) = self.calculate_ichimoku_strategy(bot, current_price) {
            signal.buy_strength += ichimoku_signal.0 * bot.ichimoku_exponent;
            signal.sell_strength += ichimoku_signal.1 * bot.ichimoku_exponent;
            if ichimoku_signal.0 > Decimal::ZERO {
                signal.reasons.push("Ichimoku bullish signal".to_string());
            }
            if ichimoku_signal.1 > Decimal::ZERO {
                signal.reasons.push("Ichimoku bearish signal".to_string());
            }
        }

        // Mean Reversion Strategy (New)
        if let Some(mr_signal) = self.calculate_mean_reversion_strategy(current_price) {
            signal.buy_strength += mr_signal.0;
            signal.sell_strength += mr_signal.1;
            if mr_signal.0 > Decimal::ZERO {
                signal.reasons.push("Mean reversion buy opportunity".to_string());
            }
            if mr_signal.1 > Decimal::ZERO {
                signal.reasons.push("Mean reversion sell opportunity".to_string());
            }
        }

        // Momentum Strategy (New)
        if let Some(momentum_signal) = self.calculate_momentum_strategy(current_price) {
            signal.buy_strength += momentum_signal.0;
            signal.sell_strength += momentum_signal.1;
            if momentum_signal.0 > Decimal::ZERO {
                signal.reasons.push("Positive momentum".to_string());
            }
            if momentum_signal.1 > Decimal::ZERO {
                signal.reasons.push("Negative momentum".to_string());
            }
        }

        // Finalize signal with bot sensitivity
        signal.finalize(bot.sensitivity_buy, bot.sensitivity_sell);
        
        signal
    }

    // EMA Strategy
    fn calculate_ema_strategy(&mut self, bot: &TradingBot, current_price: Decimal) -> Option<(Decimal, Decimal)> {
        let ema_short = self.calculator.calculate_ema_with_period(bot.ema_short_period as usize)?;
        let ema_long = self.calculator.calculate_ema_with_period(bot.ema_long_period as usize)?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        // Golden Cross / Death Cross
        if ema_short > ema_long {
            let strength = ((ema_short - ema_long) / ema_long) * Decimal::from(100);
            buy_signal += strength.min(Decimal::from(3));
        } else if ema_long > ema_short {
            let strength = ((ema_long - ema_short) / ema_short) * Decimal::from(100);
            sell_signal += strength.min(Decimal::from(3));
        }

        // Price relative to EMAs
        if current_price > ema_short && current_price > ema_long {
            buy_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        } else if current_price < ema_short && current_price < ema_long {
            sell_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        }

        Some((buy_signal, sell_signal))
    }

    // Bollinger Bands Strategy
    fn calculate_bollinger_strategy(&self, bot: &TradingBot, current_price: Decimal) -> Option<(Decimal, Decimal)> {
        let (upper_band, lower_band, middle_band) = self.calculator.calculate_bollinger_bands(
            bot.bollinger_period as usize, 
            2.0
        )?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        let band_width = upper_band - lower_band;
        if band_width > Decimal::ZERO {
            // Buy when price touches or goes below lower band
            if current_price <= lower_band {
                let distance = (lower_band - current_price) / band_width;
                buy_signal += Decimal::from(2) + distance;
            }
            
            // Sell when price touches or goes above upper band
            if current_price >= upper_band {
                let distance = (current_price - upper_band) / band_width;
                sell_signal += Decimal::from(2) + distance;
            }

            // Additional signals based on position within bands
            let position = (current_price - lower_band) / band_width;
            if position < Decimal::from_f64(0.2).unwrap() {
                buy_signal += Decimal::ONE;
            } else if position > Decimal::from_f64(0.8).unwrap() {
                sell_signal += Decimal::ONE;
            }
        }

        Some((buy_signal, sell_signal))
    }

    // MACD Strategy
    fn calculate_macd_strategy(&mut self, bot: &TradingBot) -> Option<(Decimal, Decimal)> {
        let (macd_line, signal_line, histogram) = self.calculator.calculate_macd(12, 26, bot.signal_period as usize)?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        // MACD line above signal line is bullish
        if macd_line > signal_line {
            let strength = ((macd_line - signal_line) / signal_line.abs()).min(Decimal::from(2));
            buy_signal += strength;
        } else if signal_line > macd_line {
            let strength = ((signal_line - macd_line) / macd_line.abs()).min(Decimal::from(2));
            sell_signal += strength;
        }

        // Histogram growing is additional confirmation
        if histogram > Decimal::ZERO {
            buy_signal += histogram.min(Decimal::ONE);
        } else if histogram < Decimal::ZERO {
            sell_signal += histogram.abs().min(Decimal::ONE);
        }

        Some((buy_signal, sell_signal))
    }

    // RSI Strategy
    fn calculate_rsi_strategy(&mut self, bot: &TradingBot) -> Option<(Decimal, Decimal)> {
        let rsi = self.calculator.calculate_rsi(14)?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        // Traditional RSI levels
        if rsi < Decimal::from(30) {
            buy_signal += (Decimal::from(30) - rsi) / Decimal::from(10);
        } else if rsi > Decimal::from(70) {
            sell_signal += (rsi - Decimal::from(70)) / Decimal::from(10);
        }

        // Dynamic RSI levels for more sensitive trading
        if rsi < Decimal::from(40) {
            buy_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        } else if rsi > Decimal::from(60) {
            sell_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        }

        Some((buy_signal, sell_signal))
    }

    // VWAP Strategy
    fn calculate_vwap_strategy(&self, _bot: &TradingBot, current_price: Decimal) -> Option<(Decimal, Decimal)> {
        let vwap = self.calculator.calculate_vwap()?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        let price_deviation = ((current_price - vwap) / vwap * Decimal::from(100)).abs();

        // Price above VWAP is generally bullish
        if current_price > vwap {
            let strength = price_deviation.min(Decimal::from(5)) / Decimal::from(5);
            buy_signal += strength;
        } else if current_price < vwap {
            let strength = price_deviation.min(Decimal::from(5)) / Decimal::from(5);
            sell_signal += strength;
        }

        Some((buy_signal, sell_signal))
    }

    // Enhanced Ichimoku Cloud Strategy (Fixed calculations)
    fn calculate_ichimoku_strategy(&self, bot: &TradingBot, current_price: Decimal) -> Option<(Decimal, Decimal)> {
        let ichimoku = self.calculator.calculate_ichimoku_cloud(
            bot.tenkan_period as usize,
            bot.kijun_period as usize, 
            bot.senkou_span_b_period as usize
        )?;

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        // Get signal strength from the improved calculation
        let signal_strength = ichimoku.get_signal_strength(current_price);

        if signal_strength > Decimal::ZERO {
            buy_signal += signal_strength;
        } else if signal_strength < Decimal::ZERO {
            sell_signal += signal_strength.abs();
        }

        // Additional Ichimoku signals
        if current_price > ichimoku.tenkan_sen && current_price > ichimoku.kijun_sen {
            buy_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        } else if current_price < ichimoku.tenkan_sen && current_price < ichimoku.kijun_sen {
            sell_signal += Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO);
        }

        // TK Cross signal
        if ichimoku.tenkan_sen > ichimoku.kijun_sen {
            buy_signal += Decimal::from_f64(0.3).unwrap_or(Decimal::ZERO);
        } else if ichimoku.kijun_sen > ichimoku.tenkan_sen {
            sell_signal += Decimal::from_f64(0.3).unwrap_or(Decimal::ZERO);
        }

        Some((buy_signal, sell_signal))
    }

    // Mean Reversion Strategy
    fn calculate_mean_reversion_strategy(&self, current_price: Decimal) -> Option<(Decimal, Decimal)> {
        if self.calculator.prices.len() < 20 {
            return None;
        }

        let recent_prices: Vec<Decimal> = self.calculator.prices.iter().rev().take(20).cloned().collect();
        let mean_price = recent_prices.iter().sum::<Decimal>() / Decimal::from(recent_prices.len());
        
        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        let deviation = (current_price - mean_price) / mean_price * Decimal::from(100);

        // If price deviates significantly from mean, expect reversion
        if deviation < Decimal::from(-2) {
            buy_signal += deviation.abs() / Decimal::from(2);
        } else if deviation > Decimal::from(2) {
            sell_signal += deviation / Decimal::from(2);
        }

        Some((buy_signal, sell_signal))
    }

    // Momentum Strategy
    fn calculate_momentum_strategy(&self, _current_price: Decimal) -> Option<(Decimal, Decimal)> {
        if self.calculator.prices.len() < 5 {
            return None;
        }

        let prices: Vec<Decimal> = self.calculator.prices.iter().rev().take(5).cloned().collect();
        let mut momentum_score = Decimal::ZERO;

        // Calculate momentum based on recent price changes
        for i in 1..prices.len() {
            let change = (prices[i-1] - prices[i]) / prices[i] * Decimal::from(100);
            momentum_score += change;
        }

        let mut buy_signal = Decimal::ZERO;
        let mut sell_signal = Decimal::ZERO;

        if momentum_score > Decimal::ZERO {
            buy_signal += momentum_score.min(Decimal::from(2));
        } else if momentum_score < Decimal::ZERO {
            sell_signal += momentum_score.abs().min(Decimal::from(2));
        }

        Some((buy_signal, sell_signal))
    }

    pub fn should_execute_trade(&self, signal: &TradingSignal, bot: &TradingBot) -> bool {
        match signal.recommendation.as_str() {
            "STRONG_BUY" | "BUY" => signal.confidence > bot.threshold,
            "STRONG_SELL" | "SELL" => signal.confidence > bot.threshold,
            _ => false,
        }
    }
}