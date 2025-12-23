use rust_decimal::{Decimal, prelude::{FromPrimitive, ToPrimitive}};
use std::str::FromStr;
use std::collections::VecDeque;

#[derive(Debug, Clone)]
pub struct TechnicalIndicatorCalculator {
    pub prices: VecDeque<Decimal>,
    pub volumes: VecDeque<Decimal>,
    pub highs: VecDeque<Decimal>,
    pub lows: VecDeque<Decimal>,
    pub ema_short: Option<Decimal>,
    pub ema_long: Option<Decimal>,
    pub rsi_values: VecDeque<Decimal>,
    pub macd_history: VecDeque<Decimal>,
    pub signal_history: VecDeque<Decimal>,
    pub max_history: usize,
}

impl Default for TechnicalIndicatorCalculator {
    fn default() -> Self {
        Self {
            prices: VecDeque::new(),
            volumes: VecDeque::new(),
            highs: VecDeque::new(),
            lows: VecDeque::new(),
            ema_short: None,
            ema_long: None,
            rsi_values: VecDeque::new(),
            macd_history: VecDeque::new(),
            signal_history: VecDeque::new(),
            max_history: 2000,
        }
    }
}

impl TechnicalIndicatorCalculator {
    pub fn add_price_data(&mut self, price: Decimal, volume: Decimal, high: Decimal, low: Decimal) {
        self.prices.push_back(price);
        self.volumes.push_back(volume);
        self.highs.push_back(high);
        self.lows.push_back(low);

        // Maintain maximum history
        if self.prices.len() > self.max_history {
            self.prices.pop_front();
            self.volumes.pop_front();
            self.highs.pop_front();
            self.lows.pop_front();
        }
    }

    pub fn calculate_ema(&mut self, period: usize) -> Option<Decimal> {
        if self.prices.len() < period {
            return None;
        }

        let multiplier = Decimal::from(2) / Decimal::from(period + 1);
        
        if self.ema_short.is_none() {
            // Initialize with SMA
            let sum: Decimal = self.prices.iter().rev().take(period).sum();
            self.ema_short = Some(sum / Decimal::from(period));
            return self.ema_short;
        }

        if let Some(current_ema) = self.ema_short {
            let latest_price = *self.prices.back().unwrap();
            let new_ema = ((latest_price - current_ema) * multiplier) + current_ema;
            self.ema_short = Some(new_ema);
            return Some(new_ema);
        }

        None
    }

    pub fn calculate_ema_with_period(&self, period: usize) -> Option<Decimal> {
        if self.prices.len() < period {
            return None;
        }

        let multiplier = Decimal::from(2) / Decimal::from(period + 1);
        
        // Calculate initial SMA
        let sum: Decimal = self.prices.iter().rev().take(period).sum();
        let mut ema = sum / Decimal::from(period);

        // Apply EMA formula to remaining prices
        for &price in self.prices.iter().rev().take(self.prices.len() - period) {
            ema = ((price - ema) * multiplier) + ema;
        }

        Some(ema)
    }

    pub fn calculate_rsi(&mut self, period: usize) -> Option<Decimal> {
        if self.prices.len() < period + 1 {
            return None;
        }

        let mut gains = Vec::new();
        let mut losses = Vec::new();

        for i in 1..=period.min(self.prices.len() - 1) {
            let change = self.prices[self.prices.len() - i] - self.prices[self.prices.len() - i - 1];
            if change > Decimal::ZERO {
                gains.push(change);
                losses.push(Decimal::ZERO);
            } else {
                gains.push(Decimal::ZERO);
                losses.push(change.abs());
            }
        }

        if gains.is_empty() || losses.is_empty() {
            return None;
        }

        let avg_gain: Decimal = gains.iter().sum::<Decimal>() / Decimal::from(gains.len());
        let avg_loss: Decimal = losses.iter().sum::<Decimal>() / Decimal::from(losses.len());

        if avg_loss == Decimal::ZERO {
            return Some(Decimal::from(100));
        }

        let rs = avg_gain / avg_loss;
        let rsi = Decimal::from(100) - (Decimal::from(100) / (Decimal::ONE + rs));
        
        self.rsi_values.push_back(rsi);
        if self.rsi_values.len() > 100 {
            self.rsi_values.pop_front();
        }

        Some(rsi)
    }

    pub fn calculate_bollinger_bands(&self, period: usize, std_dev: f64) -> Option<(Decimal, Decimal, Decimal)> {
        if self.prices.len() < period {
            return None;
        }

        let recent_prices: Vec<Decimal> = self.prices.iter().rev().take(period).cloned().collect();
        let sma: Decimal = recent_prices.iter().sum::<Decimal>() / Decimal::from(period);

        // Calculate standard deviation
        let variance: f64 = recent_prices.iter()
            .map(|price| {
                let diff = (price - sma).to_f64().unwrap_or(0.0);
                diff * diff
            })
            .sum::<f64>() / period as f64;

        let std_deviation = Decimal::from_str(&variance.sqrt().to_string()).unwrap_or(Decimal::ZERO);
        let multiplier = Decimal::from_str(&std_dev.to_string()).unwrap_or(Decimal::from(2));

        let upper_band = sma + (std_deviation * multiplier);
        let lower_band = sma - (std_deviation * multiplier);

        Some((upper_band, lower_band, sma))
    }

    pub fn calculate_macd(&mut self, fast: usize, slow: usize, signal: usize) -> Option<(Decimal, Decimal, Decimal)> {
        let ema_fast = self.calculate_ema_with_period(fast)?;
        let ema_slow = self.calculate_ema_with_period(slow)?;
        
        let macd_line = ema_fast - ema_slow;
        self.macd_history.push_back(macd_line);

        if self.macd_history.len() > self.max_history {
            self.macd_history.pop_front();
        }

        // Calculate signal line (EMA of MACD)
        if self.macd_history.len() >= signal {
            let signal_sum: Decimal = self.macd_history.iter().rev().take(signal).sum();
            let signal_line = signal_sum / Decimal::from(signal);
            self.signal_history.push_back(signal_line);

            if self.signal_history.len() > 100 {
                self.signal_history.pop_front();
            }

            let histogram = macd_line - signal_line;
            return Some((macd_line, signal_line, histogram));
        }

        Some((macd_line, Decimal::ZERO, macd_line))
    }

    pub fn calculate_vwap(&self) -> Option<Decimal> {
        if self.prices.is_empty() || self.volumes.is_empty() {
            return None;
        }

        let total_volume: Decimal = self.volumes.iter().sum();
        if total_volume == Decimal::ZERO {
            return None;
        }

        let volume_weighted_sum: Decimal = self.prices.iter()
            .zip(self.volumes.iter())
            .map(|(price, volume)| price * volume)
            .sum();

        Some(volume_weighted_sum / total_volume)
    }

    // Fixed Ichimoku Cloud calculations
    pub fn calculate_ichimoku_cloud(&self, tenkan: usize, kijun: usize, senkou_b: usize) -> Option<IchimokuCloud> {
        if self.prices.len() < senkou_b.max(kijun).max(tenkan) {
            return None;
        }

        // Tenkan-sen (Conversion Line) = (Highest High + Lowest Low) / 2 over tenkan periods
        let tenkan_sen = self.calculate_midpoint(tenkan)?;

        // Kijun-sen (Base Line) = (Highest High + Lowest Low) / 2 over kijun periods
        let kijun_sen = self.calculate_midpoint(kijun)?;

        // Senkou Span A (Leading Span A) = (Tenkan-sen + Kijun-sen) / 2, plotted 26 periods ahead
        let senkou_span_a = (tenkan_sen + kijun_sen) / Decimal::from(2);

        // Senkou Span B (Leading Span B) = (Highest High + Lowest Low) / 2 over senkou_b periods, plotted 26 periods ahead
        let senkou_span_b = self.calculate_midpoint(senkou_b)?;

        // Chikou Span (Lagging Span) = Current closing price plotted 26 periods behind
        let chikou_span = *self.prices.back()?;

        Some(IchimokuCloud {
            tenkan_sen,
            kijun_sen,
            senkou_span_a,
            senkou_span_b,
            chikou_span,
            cloud_color: if senkou_span_a > senkou_span_b { "green" } else { "red" }.to_string(),
        })
    }

    fn calculate_midpoint(&self, period: usize) -> Option<Decimal> {
        if self.highs.len() < period || self.lows.len() < period {
            return None;
        }

        let recent_highs: Vec<Decimal> = self.highs.iter().rev().take(period).cloned().collect();
        let recent_lows: Vec<Decimal> = self.lows.iter().rev().take(period).cloned().collect();

        let highest_high = recent_highs.iter().max()?;
        let lowest_low = recent_lows.iter().min()?;

        Some((highest_high + lowest_low) / Decimal::from(2))
    }
}

#[derive(Debug, Clone)]
pub struct IchimokuCloud {
    pub tenkan_sen: Decimal,
    pub kijun_sen: Decimal,
    pub senkou_span_a: Decimal,
    pub senkou_span_b: Decimal,
    pub chikou_span: Decimal,
    pub cloud_color: String,
}

impl IchimokuCloud {
    pub fn is_bullish_signal(&self, current_price: Decimal) -> bool {
        // Price above cloud and cloud is green
        current_price > self.senkou_span_a.max(self.senkou_span_b) && self.cloud_color == "green"
    }

    pub fn is_bearish_signal(&self, current_price: Decimal) -> bool {
        // Price below cloud and cloud is red  
        current_price < self.senkou_span_a.min(self.senkou_span_b) && self.cloud_color == "red"
    }

    pub fn get_signal_strength(&self, current_price: Decimal) -> Decimal {
        let cloud_top = self.senkou_span_a.max(self.senkou_span_b);
        let cloud_bottom = self.senkou_span_a.min(self.senkou_span_b);
        let cloud_thickness = cloud_top - cloud_bottom;

        if cloud_thickness == Decimal::ZERO {
            return Decimal::ZERO;
        }

        if current_price > cloud_top {
            // Bullish - strength based on distance above cloud
            let distance = current_price - cloud_top;
            (distance / cloud_thickness).min(Decimal::from(2))
        } else if current_price < cloud_bottom {
            // Bearish - negative strength based on distance below cloud
            let distance = cloud_bottom - current_price;
            -(distance / cloud_thickness).min(Decimal::from(2))
        } else {
            // Inside cloud - neutral with slight bias
            let position_in_cloud = (current_price - cloud_bottom) / cloud_thickness;
            if self.cloud_color == "green" {
                position_in_cloud * Decimal::new(5, 1)
            } else {
                (position_in_cloud - Decimal::ONE) * Decimal::from_f64(0.5).unwrap_or(Decimal::ZERO)
            }
        }
    }
}