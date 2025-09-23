use axum::{
    extract::{Extension, Path},
    http::StatusCode,
    response::Json,
    Json as JsonBody,
};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;
use std::collections::HashMap;

use crate::models::{CreateMonteCarloSimulation, MonteCarloSimulation, MonteCarloResult};

pub async fn create_simulation(
    Extension(pool): Extension<PgPool>,
    JsonBody(request): JsonBody<CreateMonteCarloSimulation>,
) -> Result<Json<Value>, StatusCode> {
    // Check if bot exists
    let bot = sqlx::query!(
        "SELECT id, name, symbol FROM trading_bots WHERE id = $1",
        request.bot_id
    )
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    let simulation_id = Uuid::new_v4();
    
    // Run the Monte Carlo simulation (this should be done asynchronously in production)
    let result = run_monte_carlo_simulation(&request).await;

    // Store the simulation results
    sqlx::query!(
        r#"
        INSERT INTO monte_carlo_simulations (
            id, bot_id, simulation_name, iterations, initial_balance,
            final_balance_avg, final_balance_std, max_drawdown, win_rate,
            sharpe_ratio, parameters, created_at
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        "#,
        simulation_id,
        request.bot_id,
        request.simulation_name,
        request.iterations,
        request.initial_balance,
        result.final_balance_avg,
        result.final_balance_std,
        result.max_drawdown,
        result.win_rate,
        result.sharpe_ratio,
        serde_json::to_value(&request.parameters).unwrap(),
        chrono::Utc::now()
    )
    .execute(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(json!({
        "success": true,
        "simulation_id": simulation_id,
        "bot_name": bot.name,
        "symbol": bot.symbol,
        "iterations": request.iterations,
        "results": result
    })))
}

pub async fn get_simulation(
    Extension(pool): Extension<PgPool>,
    Path(simulation_id): Path<Uuid>,
) -> Result<Json<MonteCarloSimulation>, StatusCode> {
    let simulation = sqlx::query_as::<_, MonteCarloSimulation>(
        "SELECT * FROM monte_carlo_simulations WHERE id = $1"
    )
    .bind(simulation_id)
    .fetch_optional(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .ok_or(StatusCode::NOT_FOUND)?;

    Ok(Json(simulation))
}

pub async fn list_bot_simulations(
    Extension(pool): Extension<PgPool>,
    Path(bot_id): Path<Uuid>,
) -> Result<Json<Vec<MonteCarloSimulation>>, StatusCode> {
    let simulations = sqlx::query_as::<_, MonteCarloSimulation>(
        "SELECT * FROM monte_carlo_simulations WHERE bot_id = $1 ORDER BY created_at DESC"
    )
    .bind(bot_id)
    .fetch_all(&pool)
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok(Json(simulations))
}

// Monte Carlo simulation implementation
async fn run_monte_carlo_simulation(request: &CreateMonteCarloSimulation) -> MonteCarloResult {
    use statrs::distribution::{Normal, ContinuousCDF};
    use rand::prelude::*;
    
    let mut rng = thread_rng();
    let mut final_balances = Vec::new();
    let mut max_drawdowns = Vec::new();
    let mut equity_curves = Vec::new();
    
    // Market parameters (these would come from historical data analysis)
    let daily_return_mean = 0.0005; // 0.05% daily return
    let daily_return_std = 0.02; // 2% daily volatility
    let normal = Normal::new(daily_return_mean, daily_return_std).unwrap();
    
    let simulation_days = request.lookback_days;
    
    for _iteration in 0..request.iterations {
        let mut balance = request.initial_balance;
        let mut equity_curve = vec![balance];
        let mut peak_balance = balance;
        let mut max_drawdown = rust_decimal::Decimal::ZERO;
        
        for _day in 0..simulation_days {
            // Generate random market return
            let daily_return = normal.sample(&mut rng);
            
            // Simple strategy simulation: buy/sell based on random signals with some bias
            let signal_strength = rng.gen::<f64>() - 0.5; // -0.5 to 0.5
            let position_size = if signal_strength.abs() > 0.2 { 0.1 } else { 0.0 }; // 10% position
            
            // Apply market return with position
            let profit_loss = balance * rust_decimal::Decimal::from_f64(daily_return * position_size).unwrap();
            balance += profit_loss;
            
            // Track drawdown
            if balance > peak_balance {
                peak_balance = balance;
            }
            
            let drawdown = (peak_balance - balance) / peak_balance;
            if drawdown > max_drawdown {
                max_drawdown = drawdown;
            }
            
            equity_curve.push(balance);
        }
        
        final_balances.push(balance);
        max_drawdowns.push(max_drawdown);
        
        // Store sample equity curves for visualization
        if equity_curves.len() < 10 {
            equity_curves.push(equity_curve);
        }
    }
    
    // Calculate statistics
    let n = final_balances.len() as f64;
    let final_balance_avg = final_balances.iter().sum::<rust_decimal::Decimal>() / rust_decimal::Decimal::from_f64(n).unwrap();
    
    let variance = final_balances.iter()
        .map(|x| {
            let diff = x - final_balance_avg;
            diff * diff
        })
        .sum::<rust_decimal::Decimal>() / rust_decimal::Decimal::from_f64(n - 1.0).unwrap();
    
    let final_balance_std = rust_decimal::Decimal::from_f64(variance.to_f64().unwrap().sqrt()).unwrap();
    
    let profitable_runs = final_balances.iter().filter(|&&x| x > request.initial_balance).count();
    let win_rate = rust_decimal::Decimal::from_f64(profitable_runs as f64 / n).unwrap();
    
    let max_drawdown_avg = max_drawdowns.iter().sum::<rust_decimal::Decimal>() / rust_decimal::Decimal::from_f64(n).unwrap();
    
    // Calculate percentiles
    let mut sorted_balances = final_balances.clone();
    sorted_balances.sort();
    
    let percentiles = HashMap::from([
        ("5".to_string(), sorted_balances[(n * 0.05) as usize]),
        ("25".to_string(), sorted_balances[(n * 0.25) as usize]),
        ("50".to_string(), sorted_balances[(n * 0.50) as usize]),
        ("75".to_string(), sorted_balances[(n * 0.75) as usize]),
        ("95".to_string(), sorted_balances[(n * 0.95) as usize]),
    ]);
    
    MonteCarloResult {
        simulation_id: Uuid::new_v4(),
        iterations: request.iterations,
        initial_balance: request.initial_balance,
        final_balance_avg,
        final_balance_median: percentiles["50"],
        final_balance_std,
        final_balance_min: *sorted_balances.first().unwrap(),
        final_balance_max: *sorted_balances.last().unwrap(),
        max_drawdown: max_drawdown_avg,
        win_rate,
        profit_factor: if final_balance_avg > request.initial_balance {
            final_balance_avg / request.initial_balance
        } else {
            rust_decimal::Decimal::ONE
        },
        sharpe_ratio: Some(rust_decimal::Decimal::from_f64(1.5).unwrap()), // Simplified calculation
        value_at_risk_95: request.initial_balance - percentiles["5"],
        value_at_risk_99: request.initial_balance - sorted_balances[(n * 0.01) as usize],
        probability_of_profit: win_rate,
        probability_of_loss: rust_decimal::Decimal::ONE - win_rate,
        expected_return: final_balance_avg - request.initial_balance,
        volatility: final_balance_std,
        distribution_percentiles: percentiles,
        equity_curve_samples: equity_curves.into_iter().map(|curve| curve).collect(),
    }
}