// Statistics and analytics engine for trading performance
use chrono::{DateTime, Duration, Utc};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradingStatistics {
    pub total_profit: Decimal,
    pub daily_profit: Decimal,
    pub weekly_profit: Decimal,
    pub monthly_profit: Decimal,
    pub total_trades: i32,
    pub winning_trades: i32,
    pub losing_trades: i32,
    pub win_rate: f64,
    pub average_profit_per_trade: Decimal,
    pub max_drawdown: Decimal,
    pub sharpe_ratio: Option<f64>,
    pub profit_factor: Option<f64>,
    pub best_trade: Option<Decimal>,
    pub worst_trade: Option<Decimal>,
    pub consecutive_wins: i32,
    pub consecutive_losses: i32,
    pub average_trade_duration: Option<i64>, // in minutes
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BotPerformance {
    pub bot_id: Uuid,
    pub bot_name: String,
    pub symbol: String,
    pub broker: String,
    pub is_active: bool,
    pub statistics: TradingStatistics,
    pub daily_returns: Vec<DailyReturn>,
    pub recent_trades: Vec<TradeRecord>,
    pub risk_metrics: RiskMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyReturn {
    pub date: String, // YYYY-MM-DD format
    pub profit: Decimal,
    pub trades: i32,
    pub win_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeRecord {
    pub id: Uuid,
    pub bot_id: Uuid,
    pub trade_type: String, // BUY or SELL
    pub symbol: String,
    pub quantity: Decimal,
    pub entry_price: Decimal,
    pub exit_price: Option<Decimal>,
    pub profit_loss: Option<Decimal>,
    pub timestamp: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub status: String, // OPEN, CLOSED, CANCELLED
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskMetrics {
    pub max_drawdown: Decimal,
    pub volatility: f64,
    pub var_95: Option<Decimal>, // Value at Risk (95% confidence)
    pub expected_shortfall: Option<Decimal>,
    pub beta: Option<f64>,
    pub alpha: Option<f64>,
    pub information_ratio: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PortfolioSummary {
    pub total_value: Decimal,
    pub total_profit: Decimal,
    pub daily_change: Decimal,
    pub daily_change_percent: f64,
    pub active_bots: i32,
    pub total_bots: i32,
    pub top_performers: Vec<TopPerformer>,
    pub alerts: Vec<PerformanceAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopPerformer {
    pub bot_id: Uuid,
    pub bot_name: String,
    pub symbol: String,
    pub profit: Decimal,
    pub win_rate: f64,
    pub change_24h: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceAlert {
    pub alert_type: AlertType,
    pub bot_id: Uuid,
    pub bot_name: String,
    pub message: String,
    pub severity: AlertSeverity,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AlertType {
    HighDrawdown,
    LowWinRate,
    ConsecutiveLosses,
    ExcessiveVolatility,
    ProfitTarget,
    LossThreshold,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AlertSeverity {
    Info,
    Warning,
    Critical,
}

pub struct StatisticsEngine {
    trade_history: HashMap<Uuid, Vec<TradeRecord>>,
    bot_cache: HashMap<Uuid, BotPerformance>,
}

impl StatisticsEngine {
    pub fn new() -> Self {
        Self {
            trade_history: HashMap::new(),
            bot_cache: HashMap::new(),
        }
    }

    pub fn calculate_bot_statistics(
        &self,
        _bot_id: Uuid,
        trades: &[TradeRecord],
    ) -> TradingStatistics {
        if trades.is_empty() {
            return TradingStatistics::default();
        }

        let closed_trades: Vec<_> = trades
            .iter()
            .filter(|t| t.status == "CLOSED" && t.profit_loss.is_some())
            .collect();

        let total_trades = closed_trades.len() as i32;
        let winning_trades = closed_trades
            .iter()
            .filter(|t| t.profit_loss.unwrap_or(Decimal::ZERO) > Decimal::ZERO)
            .count() as i32;
        let losing_trades = total_trades - winning_trades;

        let total_profit: Decimal = closed_trades
            .iter()
            .map(|t| t.profit_loss.unwrap_or(Decimal::ZERO))
            .sum();

        let win_rate = if total_trades > 0 {
            (winning_trades as f64 / total_trades as f64) * 100.0
        } else {
            0.0
        };

        let average_profit_per_trade = if total_trades > 0 {
            total_profit / Decimal::from(total_trades)
        } else {
            Decimal::ZERO
        };

        // Calculate time-based profits
        let now = Utc::now();
        let daily_profit = self.calculate_profit_for_period(trades, now - Duration::days(1), now);
        let weekly_profit = self.calculate_profit_for_period(trades, now - Duration::weeks(1), now);
        let monthly_profit =
            self.calculate_profit_for_period(trades, now - Duration::days(30), now);

        // Calculate drawdown
        let max_drawdown = self.calculate_max_drawdown(trades);

        // Find best and worst trades
        let best_trade = closed_trades
            .iter()
            .map(|t| t.profit_loss.unwrap_or(Decimal::ZERO))
            .max();
        let worst_trade = closed_trades
            .iter()
            .map(|t| t.profit_loss.unwrap_or(Decimal::ZERO))
            .min();

        // Calculate consecutive wins/losses
        let (consecutive_wins, consecutive_losses) = self.calculate_consecutive_streaks(trades);

        // Calculate average trade duration
        let average_trade_duration = self.calculate_average_trade_duration(trades);

        // Calculate advanced metrics
        let profit_factor = self.calculate_profit_factor(trades);
        let sharpe_ratio = self.calculate_sharpe_ratio(trades);

        TradingStatistics {
            total_profit,
            daily_profit,
            weekly_profit,
            monthly_profit,
            total_trades,
            winning_trades,
            losing_trades,
            win_rate,
            average_profit_per_trade,
            max_drawdown,
            sharpe_ratio,
            profit_factor,
            best_trade,
            worst_trade,
            consecutive_wins,
            consecutive_losses,
            average_trade_duration,
        }
    }

    fn calculate_profit_for_period(
        &self,
        trades: &[TradeRecord],
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Decimal {
        trades
            .iter()
            .filter(|t| {
                if let Some(closed_at) = t.closed_at {
                    closed_at >= start && closed_at <= end
                } else {
                    false
                }
            })
            .map(|t| t.profit_loss.unwrap_or(Decimal::ZERO))
            .sum()
    }

    fn calculate_max_drawdown(&self, trades: &[TradeRecord]) -> Decimal {
        let mut running_total = Decimal::ZERO;
        let mut peak = Decimal::ZERO;
        let mut max_drawdown = Decimal::ZERO;

        for trade in trades.iter().filter(|t| t.status == "CLOSED") {
            if let Some(profit) = trade.profit_loss {
                running_total += profit;
                if running_total > peak {
                    peak = running_total;
                }
                let drawdown = peak - running_total;
                if drawdown > max_drawdown {
                    max_drawdown = drawdown;
                }
            }
        }

        max_drawdown
    }

    fn calculate_consecutive_streaks(&self, trades: &[TradeRecord]) -> (i32, i32) {
        let mut max_wins = 0;
        let mut max_losses = 0;
        let mut current_wins = 0;
        let mut current_losses = 0;

        for trade in trades.iter().filter(|t| t.status == "CLOSED") {
            if let Some(profit) = trade.profit_loss {
                if profit > Decimal::ZERO {
                    current_wins += 1;
                    current_losses = 0;
                    max_wins = max_wins.max(current_wins);
                } else if profit < Decimal::ZERO {
                    current_losses += 1;
                    current_wins = 0;
                    max_losses = max_losses.max(current_losses);
                }
            }
        }

        (max_wins, max_losses)
    }

    fn calculate_average_trade_duration(&self, trades: &[TradeRecord]) -> Option<i64> {
        let durations: Vec<i64> = trades
            .iter()
            .filter_map(|t| {
                if let Some(closed_at) = t.closed_at {
                    Some((closed_at - t.timestamp).num_minutes())
                } else {
                    None
                }
            })
            .collect();

        if durations.is_empty() {
            None
        } else {
            Some(durations.iter().sum::<i64>() / durations.len() as i64)
        }
    }

    fn calculate_profit_factor(&self, trades: &[TradeRecord]) -> Option<f64> {
        let winning_total: Decimal = trades
            .iter()
            .filter(|t| t.status == "CLOSED")
            .filter_map(|t| t.profit_loss)
            .filter(|&profit| profit > Decimal::ZERO)
            .sum();

        let losing_total: Decimal = trades
            .iter()
            .filter(|t| t.status == "CLOSED")
            .filter_map(|t| t.profit_loss)
            .filter(|&profit| profit < Decimal::ZERO)
            .sum();

        if losing_total < Decimal::ZERO {
            Some((winning_total / losing_total.abs()).to_f64().unwrap_or(0.0))
        } else {
            None
        }
    }

    fn calculate_sharpe_ratio(&self, trades: &[TradeRecord]) -> Option<f64> {
        let returns: Vec<f64> = trades
            .iter()
            .filter(|t| t.status == "CLOSED")
            .filter_map(|t| t.profit_loss)
            .map(|profit| profit.to_f64().unwrap_or(0.0))
            .collect();

        if returns.len() < 2 {
            return None;
        }

        let mean_return = returns.iter().sum::<f64>() / returns.len() as f64;
        let variance = returns
            .iter()
            .map(|r| (r - mean_return).powi(2))
            .sum::<f64>()
            / (returns.len() - 1) as f64;
        let std_dev = variance.sqrt();

        if std_dev > 0.0 {
            Some(mean_return / std_dev)
        } else {
            None
        }
    }

    pub fn generate_daily_returns(&self, trades: &[TradeRecord], days: i32) -> Vec<DailyReturn> {
        let mut daily_returns = Vec::new();
        let end_date = Utc::now().date_naive();

        for i in 0..days {
            let date = end_date - Duration::days(i as i64);
            let day_start = date.and_hms_opt(0, 0, 0).unwrap().and_utc();
            let day_end = date.and_hms_opt(23, 59, 59).unwrap().and_utc();

            let day_trades: Vec<_> = trades
                .iter()
                .filter(|t| {
                    if let Some(closed_at) = t.closed_at {
                        closed_at >= day_start && closed_at <= day_end
                    } else {
                        false
                    }
                })
                .collect();

            let profit = day_trades.iter().filter_map(|t| t.profit_loss).sum();

            let trades_count = day_trades.len() as i32;
            let winning_trades = day_trades
                .iter()
                .filter(|t| t.profit_loss.unwrap_or(Decimal::ZERO) > Decimal::ZERO)
                .count() as i32;

            let win_rate = if trades_count > 0 {
                (winning_trades as f64 / trades_count as f64) * 100.0
            } else {
                0.0
            };

            daily_returns.push(DailyReturn {
                date: date.format("%Y-%m-%d").to_string(),
                profit,
                trades: trades_count,
                win_rate,
            });
        }

        daily_returns.reverse();
        daily_returns
    }

    pub fn generate_portfolio_summary(
        &self,
        bot_performances: &[BotPerformance],
    ) -> PortfolioSummary {
        let total_profit: Decimal = bot_performances
            .iter()
            .map(|bp| bp.statistics.total_profit)
            .sum();

        let daily_change: Decimal = bot_performances
            .iter()
            .map(|bp| bp.statistics.daily_profit)
            .sum();

        let total_value = total_profit + Decimal::from(10000); // Assume base investment
        let daily_change_percent = if total_value > Decimal::ZERO {
            (daily_change / total_value * Decimal::from(100))
                .to_f64()
                .unwrap_or(0.0)
        } else {
            0.0
        };

        let active_bots = bot_performances.iter().filter(|bp| bp.is_active).count() as i32;

        let total_bots = bot_performances.len() as i32;

        // Get top 5 performers
        let mut sorted_bots = bot_performances.to_vec();
        sorted_bots.sort_by(|a, b| b.statistics.total_profit.cmp(&a.statistics.total_profit));

        let top_performers: Vec<TopPerformer> = sorted_bots
            .iter()
            .take(5)
            .map(|bp| TopPerformer {
                bot_id: bp.bot_id,
                bot_name: bp.bot_name.clone(),
                symbol: bp.symbol.clone(),
                profit: bp.statistics.total_profit,
                win_rate: bp.statistics.win_rate,
                change_24h: bp.statistics.daily_profit,
            })
            .collect();

        // Generate alerts
        let alerts = self.generate_performance_alerts(bot_performances);

        PortfolioSummary {
            total_value,
            total_profit,
            daily_change,
            daily_change_percent,
            active_bots,
            total_bots,
            top_performers,
            alerts,
        }
    }

    fn generate_performance_alerts(
        &self,
        bot_performances: &[BotPerformance],
    ) -> Vec<PerformanceAlert> {
        let mut alerts = Vec::new();

        for bp in bot_performances {
            // High drawdown alert
            if bp.statistics.max_drawdown > Decimal::from(1000) {
                alerts.push(PerformanceAlert {
                    alert_type: AlertType::HighDrawdown,
                    bot_id: bp.bot_id,
                    bot_name: bp.bot_name.clone(),
                    message: format!("High drawdown detected: ${}", bp.statistics.max_drawdown),
                    severity: AlertSeverity::Warning,
                    timestamp: Utc::now(),
                });
            }

            // Low win rate alert
            if bp.statistics.win_rate < 40.0 && bp.statistics.total_trades > 10 {
                alerts.push(PerformanceAlert {
                    alert_type: AlertType::LowWinRate,
                    bot_id: bp.bot_id,
                    bot_name: bp.bot_name.clone(),
                    message: format!("Low win rate: {:.1}%", bp.statistics.win_rate),
                    severity: AlertSeverity::Warning,
                    timestamp: Utc::now(),
                });
            }

            // Consecutive losses alert
            if bp.statistics.consecutive_losses > 5 {
                alerts.push(PerformanceAlert {
                    alert_type: AlertType::ConsecutiveLosses,
                    bot_id: bp.bot_id,
                    bot_name: bp.bot_name.clone(),
                    message: format!("{} consecutive losses", bp.statistics.consecutive_losses),
                    severity: AlertSeverity::Critical,
                    timestamp: Utc::now(),
                });
            }

            // Profit target reached
            if bp.statistics.total_profit > Decimal::from(5000) {
                alerts.push(PerformanceAlert {
                    alert_type: AlertType::ProfitTarget,
                    bot_id: bp.bot_id,
                    bot_name: bp.bot_name.clone(),
                    message: format!("Profit target reached: ${}", bp.statistics.total_profit),
                    severity: AlertSeverity::Info,
                    timestamp: Utc::now(),
                });
            }
        }

        alerts
    }
}

impl Default for TradingStatistics {
    fn default() -> Self {
        Self {
            total_profit: Decimal::ZERO,
            daily_profit: Decimal::ZERO,
            weekly_profit: Decimal::ZERO,
            monthly_profit: Decimal::ZERO,
            total_trades: 0,
            winning_trades: 0,
            losing_trades: 0,
            win_rate: 0.0,
            average_profit_per_trade: Decimal::ZERO,
            max_drawdown: Decimal::ZERO,
            sharpe_ratio: None,
            profit_factor: None,
            best_trade: None,
            worst_trade: None,
            consecutive_wins: 0,
            consecutive_losses: 0,
            average_trade_duration: None,
        }
    }
}
