use ammonia::Builder;
use dioxus::prelude::*;

use crate::i18n::{language_from_path, Language};

pub use legacy::TradingBotData;

const DASHBOARD_BODY_HTML_EN: &str = r###"\
<header class="header">
        <nav class="nav container">
            <div class="nav-brand">
                <img src="/images/EpochalQuantLogoV2.svg" alt="EpochalQuant Trading Bot" style="height: 40px; width: auto;">
                <span style="margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);">EpochalQuant</span>
            </div>
            <ul class="nav-links">
                <li><a href="/">Home</a></li>
                <li><a href="/dashboard" class="active">Dashboard</a></li>
                <li><a href="/analytics">Analytics</a></li>
                <li><a href="/blog">Blog</a></li>
                <li id="user-menu" class="hidden">
                    <span id="username"></span>
                    <button class="btn btn-secondary" onclick="logout()">Logout</button>
                </li>
                <li id="login-link">
                    <button class="btn btn-primary" onclick="showLogin()">Login</button>
                </li>
            </ul>
        </nav>
    </header>

    <main class="main-content">
        <div class="container">
            <!-- Authentication Form -->
            <div id="auth-section" class="hidden">
                <div class="auth-form">
                    <h2 style="color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;">Login to Dashboard</h2>
                    <form id="login-form">
                        <div class="form-group">
                            <label class="form-label" for="username">Username</label>
                            <input type="text" id="username" name="username" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <label class="form-label" for="password">Password</label>
                            <input type="password" id="password" name="password" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <button type="submit" class="btn btn-primary" style="width: 100%;">Login</button>
                        </div>
                        <div id="auth-error" class="error-message hidden"></div>
                    </form>
                </div>
            </div>

            <!-- Dashboard Content -->
            <div id="dashboard-content" class="hidden">
                <!-- Overall Statistics -->
                <div class="stats-overview">
                    <div class="stat-card">
                        <span class="stat-number" id="total-bots">0</span>
                        <span class="stat-label">Total Bots</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="active-bots">0</span>
                        <span class="stat-label">Active Bots</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="total-profit">$0.00</span>
                        <span class="stat-label">Total Profit</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="win-rate">0%</span>
                        <span class="stat-label">Win Rate</span>
                    </div>
                </div>

                <div class="dashboard-grid">
                    <div class="main-panel">
                        <!-- Trading Bots List -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Trading Bots</h3>
                                <button class="btn btn-primary">+ New Bot</button>
                            </div>
                            <div id="bot-list" class="bot-list">
                                <div class="loading">Loading trading bots...</div>
                            </div>
                        </div>

                        <!-- Real-time Market Data -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Real-time Market Data</h3>
                            </div>
                            <div id="market-data" class="real-time-data">
                                <div class="loading">Connecting to market data...</div>
                            </div>
                        </div>
                    </div>

                    <div class="sidebar">
                        <!-- Live Trading Indicators -->
                        <div class="card-header">
                            <h3 class="card-title">Live Indicators</h3>
                        </div>
                        <div id="live-indicators">
                            <div class="indicator-grid">
                                <div class="indicator">
                                    <div class="indicator-label">RSI</div>
                                    <div class="indicator-value" id="rsi-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">MACD</div>
                                    <div class="indicator-value" id="macd-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">EMA</div>
                                    <div class="indicator-value" id="ema-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">VWAP</div>
                                    <div class="indicator-value" id="vwap-value">--</div>
                                </div>
                            </div>
                        </div>

                        <!-- Recent Trade Activity -->
                        <div style="margin-top: 2rem;">
                            <div class="card-header">
                                <h3 class="card-title">Recent Trades</h3>
                            </div>
                            <div id="recent-trades">
                                <div class="loading">Loading recent trades...</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </main>

    <script>
        let authToken = null;
        let websockets = new Map(); // Store WebSocket connections for each bot
        
        // Check for existing authentication on page load
        document.addEventListener('DOMContentLoaded', function() {
            authToken = localStorage.getItem('epochalquant_auth_token');
            if (authToken) {
                showDashboard();
                loadDashboardData();
            } else {
                showLogin();
            }
        });

        // Authentication functions
        function showLogin() {
            document.getElementById('auth-section').classList.remove('hidden');
            document.getElementById('dashboard-content').classList.add('hidden');
            document.getElementById('login-link').classList.remove('hidden');
            document.getElementById('user-menu').classList.add('hidden');
        }

        function showDashboard() {
            document.getElementById('auth-section').classList.add('hidden');
            document.getElementById('dashboard-content').classList.remove('hidden');
            document.getElementById('login-link').classList.add('hidden');
            document.getElementById('user-menu').classList.remove('hidden');
        }

        function logout() {
            localStorage.removeItem('epochalquant_auth_token');
            authToken = null;
            // Close all WebSocket connections
            websockets.forEach(ws => ws.close());
            websockets.clear();
            showLogin();
        }

        // Login form submission
        document.getElementById('login-form').addEventListener('submit', async function(e) {
            e.preventDefault();
            
            const username = document.getElementById('username').value;
            const password = document.getElementById('password').value;
            const errorElement = document.getElementById('auth-error');
            
            try {
                const response = await fetch('/api/auth/login', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json'
                    },
                    body: JSON.stringify({ username, password })
                });

                if (response.ok) {
                    const data = await response.json();
                    authToken = data.access_token;
                    localStorage.setItem('epochalquant_auth_token', authToken);
                    document.getElementById('username').textContent = data.username;
                    
                    errorElement.classList.add('hidden');
                    showDashboard();
                    loadDashboardData();
                } else {
                    const error = await response.json();
                    errorElement.textContent = error.message || 'Invalid credentials';
                    errorElement.classList.remove('hidden');
                }
            } catch (error) {
                errorElement.textContent = 'Connection error. Please try again.';
                errorElement.classList.remove('hidden');
            }
        });

        // Load dashboard data
        async function loadDashboardData() {
            if (!authToken) return;

            try {
                // Load trading bots
                await loadTradingBots();
                
                // Load overall statistics
                await loadStatistics();
                
            } catch (error) {
                console.error('Error loading dashboard data:', error);
                if (error.message.includes('401')) {
                    logout(); // Token expired
                }
            }
        }

        // Load trading bots
        async function loadTradingBots() {
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    displayTradingBots(bots);
                    
                    // Connect to WebSockets for active bots
                    bots.filter(bot => bot.is_active).forEach(bot => {
                        connectBotWebSocket(bot.id);
                    });
                } else {
                    throw new Error(`HTTP ${response.status}`);
                }
            } catch (error) {
                document.getElementById('bot-list').innerHTML = '<div class="error-message">Error loading bots</div>';
                throw error;
            }
        }

        // Display trading bots
        function displayTradingBots(bots) {
            const botList = document.getElementById('bot-list');
            
            if (bots.length === 0) {
                botList.innerHTML = '<div class="loading">No trading bots found. Create your first bot!</div>';
                return;
            }

            botList.innerHTML = bots.map(bot => `
                <div class="bot-item">
                    <div class="bot-info">
                        <div class="bot-name">${bot.name}</div>
                        <div class="bot-symbol">${bot.symbol} • ${bot.broker}</div>
                        <div style="font-size: 0.8rem; color: var(--text-muted); margin-top: 0.25rem;">
                            Profit: $${bot.profit || '0.00'} • Trades: ${bot.total_trades || 0}
                        </div>
                    </div>
                    <div class="bot-status">
                        <div class="status-indicator ${bot.is_active ? 'status-active' : 'status-inactive'}"></div>
                        <span style="font-size: 0.9rem; margin-right: 1rem;">${bot.is_active ? 'Active' : 'Inactive'}</span>
                        <div class="bot-controls">
                            ${bot.is_active 
                                ? `<button class="btn btn-danger" onclick="stopBot('${bot.id}')">Stop</button>`
                                : `<button class="btn btn-success" onclick="startBot('${bot.id}')">Start</button>`
                            }
                            <button class="btn btn-secondary" onclick="viewBotDetails('${bot.id}')">Details</button>
                        </div>
                    </div>
                </div>
            `).join('');
        }

        // Load overall statistics
        async function loadStatistics() {
            // This would typically call a summary endpoint
            // For now, we'll calculate from the bots data
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    
                    const totalBots = bots.length;
                    const activeBots = bots.filter(bot => bot.is_active).length;
                    const totalProfit = bots.reduce((sum, bot) => sum + parseFloat(bot.profit || 0), 0);
                    const totalTrades = bots.reduce((sum, bot) => sum + (bot.total_trades || 0), 0);
                    const winningTrades = bots.reduce((sum, bot) => sum + (bot.winning_trades || 0), 0);
                    const winRate = totalTrades > 0 ? (winningTrades / totalTrades * 100) : 0;

                    document.getElementById('total-bots').textContent = totalBots;
                    document.getElementById('active-bots').textContent = activeBots;
                    document.getElementById('total-profit').textContent = `$${totalProfit.toFixed(2)}`;
                    document.getElementById('win-rate').textContent = `${winRate.toFixed(1)}%`;
                }
            } catch (error) {
                console.error('Error loading statistics:', error);
            }
        }

        // WebSocket connection for real-time data
        function connectBotWebSocket(botId) {
            if (websockets.has(botId)) return; // Already connected

            const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
            const ws = new WebSocket(`${protocol}//${window.location.host}/ws/${botId}`);
            
            ws.onopen = function() {
                console.log(`Connected to bot ${botId} WebSocket`);
            };
            
            ws.onmessage = function(event) {
                try {
                    const data = JSON.parse(event.data);
                    handleWebSocketMessage(botId, data);
                } catch (error) {
                    console.error('Error parsing WebSocket message:', error);
                }
            };
            
            ws.onclose = function() {
                console.log(`Disconnected from bot ${botId} WebSocket`);
                websockets.delete(botId);
                // Attempt to reconnect after 5 seconds
                setTimeout(() => connectBotWebSocket(botId), 5000);
            };
            
            ws.onerror = function(error) {
                console.error(`WebSocket error for bot ${botId}:`, error);
            };
            
            websockets.set(botId, ws);
        }

        // Handle WebSocket messages
        function handleWebSocketMessage(botId, data) {
            switch (data.type) {
                case 'technical_indicators':
                    updateTechnicalIndicators(data.data);
                    break;
                case 'market_data':
                    updateMarketData(data.data);
                    break;
                case 'trade_execution':
                    updateTradeExecution(data.data);
                    break;
                case 'welcome':
                    console.log(`Welcome message from bot ${data.bot_name}`);
                    break;
            }
        }

        // Update technical indicators display
        function updateTechnicalIndicators(data) {
            if (data.rsi) document.getElementById('rsi-value').textContent = parseFloat(data.rsi).toFixed(2);
            if (data.macd) document.getElementById('macd-value').textContent = parseFloat(data.macd).toFixed(4);
            if (data.ema_short) document.getElementById('ema-value').textContent = parseFloat(data.ema_short).toFixed(2);
            if (data.vwap) document.getElementById('vwap-value').textContent = parseFloat(data.vwap).toFixed(2);
        }

        // Update market data display
        function updateMarketData(data) {
            const marketDataDiv = document.getElementById('market-data');
            marketDataDiv.innerHTML = `
                <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 1rem;">
                    <div class="indicator">
                        <div class="indicator-label">Price</div>
                        <div class="indicator-value">$${parseFloat(data.price).toFixed(2)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">Volume</div>
                        <div class="indicator-value">${parseFloat(data.volume).toFixed(0)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">24h Change</div>
                        <div class="indicator-value" style="color: ${data.change_percent_24h >= 0 ? 'var(--success-color)' : 'var(--warning-color)'}">
                            ${data.change_percent_24h ? parseFloat(data.change_percent_24h).toFixed(2) + '%' : '--'}
                        </div>
                    </div>
                </div>
            `;
        }

        // Update trade execution display
        function updateTradeExecution(data) {
            // Add to recent trades
            console.log('Trade executed:', data);
            // Refresh statistics
            loadStatistics();
        }

        // Bot control functions
        async function startBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/start`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    connectBotWebSocket(botId); // Connect to WebSocket
                }
            } catch (error) {
                console.error('Error starting bot:', error);
            }
        }

        async function stopBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/stop`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    // Close WebSocket connection
                    if (websockets.has(botId)) {
                        websockets.get(botId).close();
                        websockets.delete(botId);
                    }
                }
            } catch (error) {
                console.error('Error stopping bot:', error);
            }
        }

        function viewBotDetails(botId) {
            // This would open a detailed view/modal for the bot
            alert(`Bot details for ${botId} - Feature coming soon!`);
        }

        // Ping WebSocket connections periodically
        setInterval(() => {
            websockets.forEach((ws, botId) => {
                if (ws.readyState === WebSocket.OPEN) {
                    ws.send('ping');
                }
            });
        }, 30000); // Ping every 30 seconds
    </script>
"###;

const DASHBOARD_BODY_HTML_PT: &str = r###"\
<header class="header">
        <nav class="nav container">
            <div class="nav-brand">
                <img src="/images/EpochalQuantLogoV2.svg" alt="EpochalQuant Trading Bot" style="height: 40px; width: auto;">
                <span style="margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);">EpochalQuant</span>
            </div>
            <ul class="nav-links">
                <li><a href="/">Início</a></li>
                <li><a href="/dashboard" class="active">Dashboard</a></li>
                <li><a href="/analytics">Analytics</a></li>
                <li><a href="/blog">Blog</a></li>
                <li id="user-menu" class="hidden">
                    <span id="username"></span>
                    <button class="btn btn-secondary" onclick="logout()">Logout</button>
                </li>
                <li id="login-link">
                    <button class="btn btn-primary" onclick="showEntrar()">Entrar</button>
                </li>
            </ul>
        </nav>
    </header>

    <main class="main-content">
        <div class="container">
            <!-- Authentication Form -->
            <div id="auth-section" class="hidden">
                <div class="auth-form">
                    <h2 style="color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;">Entrar to Dashboard</h2>
                    <form id="login-form">
                        <div class="form-group">
                            <label class="form-label" for="username">Usuário</label>
                            <input type="text" id="username" name="username" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <label class="form-label" for="password">Senha</label>
                            <input type="password" id="password" name="password" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <button type="submit" class="btn btn-primary" style="width: 100%;">Entrar</button>
                        </div>
                        <div id="auth-error" class="error-message hidden"></div>
                    </form>
                </div>
            </div>

            <!-- Dashboard Content -->
            <div id="dashboard-content" class="hidden">
                <!-- Overall Statistics -->
                <div class="stats-overview">
                    <div class="stat-card">
                        <span class="stat-number" id="total-bots">0</span>
                        <span class="stat-label">Total de Bots</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="active-bots">0</span>
                        <span class="stat-label">Bots Ativos</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="total-profit">$0.00</span>
                        <span class="stat-label">Lucro Total</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="win-rate">0%</span>
                        <span class="stat-label">Taxa de Acerto</span>
                    </div>
                </div>

                <div class="dashboard-grid">
                    <div class="main-panel">
                        <!-- Bots de Trading List -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Bots de Trading</h3>
                                <button class="btn btn-primary">+ Novo Bot</button>
                            </div>
                            <div id="bot-list" class="bot-list">
                                <div class="loading">Loading trading bots...</div>
                            </div>
                        </div>

                        <!-- Dados de Mercado em Tempo Real -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Dados de Mercado em Tempo Real</h3>
                            </div>
                            <div id="market-data" class="real-time-data">
                                <div class="loading">Connecting to market data...</div>
                            </div>
                        </div>
                    </div>

                    <div class="sidebar">
                        <!-- Live Trading Indicators -->
                        <div class="card-header">
                            <h3 class="card-title">Indicadores ao Vivo</h3>
                        </div>
                        <div id="live-indicators">
                            <div class="indicator-grid">
                                <div class="indicator">
                                    <div class="indicator-label">RSI</div>
                                    <div class="indicator-value" id="rsi-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">MACD</div>
                                    <div class="indicator-value" id="macd-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">EMA</div>
                                    <div class="indicator-value" id="ema-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">VWAP</div>
                                    <div class="indicator-value" id="vwap-value">--</div>
                                </div>
                            </div>
                        </div>

                        <!-- Recent Trade Activity -->
                        <div style="margin-top: 2rem;">
                            <div class="card-header">
                                <h3 class="card-title">Trades Recentes</h3>
                            </div>
                            <div id="recent-trades">
                                <div class="loading">Loading recent trades...</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </main>

    <script>
        let authToken = null;
        let websockets = new Map(); // Store WebSocket connections for each bot
        
        // Check for existing authentication on page load
        document.addEventListener('DOMContentLoaded', function() {
            authToken = localStorage.getItem('epochalquant_auth_token');
            if (authToken) {
                showDashboard();
                loadDashboardData();
            } else {
                showEntrar();
            }
        });

        // Authentication functions
        function showEntrar() {
            document.getElementById('auth-section').classList.remove('hidden');
            document.getElementById('dashboard-content').classList.add('hidden');
            document.getElementById('login-link').classList.remove('hidden');
            document.getElementById('user-menu').classList.add('hidden');
        }

        function showDashboard() {
            document.getElementById('auth-section').classList.add('hidden');
            document.getElementById('dashboard-content').classList.remove('hidden');
            document.getElementById('login-link').classList.add('hidden');
            document.getElementById('user-menu').classList.remove('hidden');
        }

        function logout() {
            localStorage.removeItem('epochalquant_auth_token');
            authToken = null;
            // Close all WebSocket connections
            websockets.forEach(ws => ws.close());
            websockets.clear();
            showEntrar();
        }

        // Entrar form submission
        document.getElementById('login-form').addEventListener('submit', async function(e) {
            e.preventDefault();
            
            const username = document.getElementById('username').value;
            const password = document.getElementById('password').value;
            const errorElement = document.getElementById('auth-error');
            
            try {
                const response = await fetch('/api/auth/login', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json'
                    },
                    body: JSON.stringify({ username, password })
                });

                if (response.ok) {
                    const data = await response.json();
                    authToken = data.access_token;
                    localStorage.setItem('epochalquant_auth_token', authToken);
                    document.getElementById('username').textContent = data.username;
                    
                    errorElement.classList.add('hidden');
                    showDashboard();
                    loadDashboardData();
                } else {
                    const error = await response.json();
                    errorElement.textContent = error.message || 'Invalid credentials';
                    errorElement.classList.remove('hidden');
                }
            } catch (error) {
                errorElement.textContent = 'Connection error. Please try again.';
                errorElement.classList.remove('hidden');
            }
        });

        // Load dashboard data
        async function loadDashboardData() {
            if (!authToken) return;

            try {
                // Load trading bots
                await loadTradingBots();
                
                // Load overall statistics
                await loadStatistics();
                
            } catch (error) {
                console.error('Error loading dashboard data:', error);
                if (error.message.includes('401')) {
                    logout(); // Token expired
                }
            }
        }

        // Load trading bots
        async function loadTradingBots() {
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    displayTradingBots(bots);
                    
                    // Connect to WebSockets for active bots
                    bots.filter(bot => bot.is_active).forEach(bot => {
                        connectBotWebSocket(bot.id);
                    });
                } else {
                    throw new Error(`HTTP ${response.status}`);
                }
            } catch (error) {
                document.getElementById('bot-list').innerHTML = '<div class="error-message">Error loading bots</div>';
                throw error;
            }
        }

        // Display trading bots
        function displayTradingBots(bots) {
            const botList = document.getElementById('bot-list');
            
            if (bots.length === 0) {
                botList.innerHTML = '<div class="loading">No trading bots found. Create your first bot!</div>';
                return;
            }

            botList.innerHTML = bots.map(bot => `
                <div class="bot-item">
                    <div class="bot-info">
                        <div class="bot-name">${bot.name}</div>
                        <div class="bot-symbol">${bot.symbol} • ${bot.broker}</div>
                        <div style="font-size: 0.8rem; color: var(--text-muted); margin-top: 0.25rem;">
                            Profit: $${bot.profit || '0.00'} • Trades: ${bot.total_trades || 0}
                        </div>
                    </div>
                    <div class="bot-status">
                        <div class="status-indicator ${bot.is_active ? 'status-active' : 'status-inactive'}"></div>
                        <span style="font-size: 0.9rem; margin-right: 1rem;">${bot.is_active ? 'Active' : 'Inactive'}</span>
                        <div class="bot-controls">
                            ${bot.is_active 
                                ? `<button class="btn btn-danger" onclick="stopBot('${bot.id}')">Stop</button>`
                                : `<button class="btn btn-success" onclick="startBot('${bot.id}')">Start</button>`
                            }
                            <button class="btn btn-secondary" onclick="viewBotDetails('${bot.id}')">Details</button>
                        </div>
                    </div>
                </div>
            `).join('');
        }

        // Load overall statistics
        async function loadStatistics() {
            // This would typically call a summary endpoint
            // For now, we'll calculate from the bots data
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    
                    const totalBots = bots.length;
                    const activeBots = bots.filter(bot => bot.is_active).length;
                    const totalProfit = bots.reduce((sum, bot) => sum + parseFloat(bot.profit || 0), 0);
                    const totalTrades = bots.reduce((sum, bot) => sum + (bot.total_trades || 0), 0);
                    const winningTrades = bots.reduce((sum, bot) => sum + (bot.winning_trades || 0), 0);
                    const winRate = totalTrades > 0 ? (winningTrades / totalTrades * 100) : 0;

                    document.getElementById('total-bots').textContent = totalBots;
                    document.getElementById('active-bots').textContent = activeBots;
                    document.getElementById('total-profit').textContent = `$${totalProfit.toFixed(2)}`;
                    document.getElementById('win-rate').textContent = `${winRate.toFixed(1)}%`;
                }
            } catch (error) {
                console.error('Error loading statistics:', error);
            }
        }

        // WebSocket connection for real-time data
        function connectBotWebSocket(botId) {
            if (websockets.has(botId)) return; // Already connected

            const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
            const ws = new WebSocket(`${protocol}//${window.location.host}/ws/${botId}`);
            
            ws.onopen = function() {
                console.log(`Connected to bot ${botId} WebSocket`);
            };
            
            ws.onmessage = function(event) {
                try {
                    const data = JSON.parse(event.data);
                    handleWebSocketMessage(botId, data);
                } catch (error) {
                    console.error('Error parsing WebSocket message:', error);
                }
            };
            
            ws.onclose = function() {
                console.log(`Disconnected from bot ${botId} WebSocket`);
                websockets.delete(botId);
                // Attempt to reconnect after 5 seconds
                setTimeout(() => connectBotWebSocket(botId), 5000);
            };
            
            ws.onerror = function(error) {
                console.error(`WebSocket error for bot ${botId}:`, error);
            };
            
            websockets.set(botId, ws);
        }

        // Handle WebSocket messages
        function handleWebSocketMessage(botId, data) {
            switch (data.type) {
                case 'technical_indicators':
                    updateTechnicalIndicators(data.data);
                    break;
                case 'market_data':
                    updateMarketData(data.data);
                    break;
                case 'trade_execution':
                    updateTradeExecution(data.data);
                    break;
                case 'welcome':
                    console.log(`Welcome message from bot ${data.bot_name}`);
                    break;
            }
        }

        // Update technical indicators display
        function updateTechnicalIndicators(data) {
            if (data.rsi) document.getElementById('rsi-value').textContent = parseFloat(data.rsi).toFixed(2);
            if (data.macd) document.getElementById('macd-value').textContent = parseFloat(data.macd).toFixed(4);
            if (data.ema_short) document.getElementById('ema-value').textContent = parseFloat(data.ema_short).toFixed(2);
            if (data.vwap) document.getElementById('vwap-value').textContent = parseFloat(data.vwap).toFixed(2);
        }

        // Update market data display
        function updateMarketData(data) {
            const marketDataDiv = document.getElementById('market-data');
            marketDataDiv.innerHTML = `
                <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 1rem;">
                    <div class="indicator">
                        <div class="indicator-label">Price</div>
                        <div class="indicator-value">$${parseFloat(data.price).toFixed(2)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">Volume</div>
                        <div class="indicator-value">${parseFloat(data.volume).toFixed(0)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">24h Change</div>
                        <div class="indicator-value" style="color: ${data.change_percent_24h >= 0 ? 'var(--success-color)' : 'var(--warning-color)'}">
                            ${data.change_percent_24h ? parseFloat(data.change_percent_24h).toFixed(2) + '%' : '--'}
                        </div>
                    </div>
                </div>
            `;
        }

        // Update trade execution display
        function updateTradeExecution(data) {
            // Add to recent trades
            console.log('Trade executed:', data);
            // Refresh statistics
            loadStatistics();
        }

        // Bot control functions
        async function startBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/start`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    connectBotWebSocket(botId); // Connect to WebSocket
                }
            } catch (error) {
                console.error('Error starting bot:', error);
            }
        }

        async function stopBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/stop`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    // Close WebSocket connection
                    if (websockets.has(botId)) {
                        websockets.get(botId).close();
                        websockets.delete(botId);
                    }
                }
            } catch (error) {
                console.error('Error stopping bot:', error);
            }
        }

        function viewBotDetails(botId) {
            // This would open a detailed view/modal for the bot
            alert(`Bot details for ${botId} - Feature coming soon!`);
        }

        // Ping WebSocket connections periodically
        setInterval(() => {
            websockets.forEach((ws, botId) => {
                if (ws.readyState === WebSocket.OPEN) {
                    ws.send('ping');
                }
            });
        }, 30000); // Ping every 30 seconds
    </script>
"###;

const DASHBOARD_BODY_HTML_ES: &str = r###"\
<header class="header">
        <nav class="nav container">
            <div class="nav-brand">
                <img src="/images/EpochalQuantLogoV2.svg" alt="EpochalQuant Trading Bot" style="height: 40px; width: auto;">
                <span style="margin-left: 12px; font-size: 1.5rem; font-weight: 700; color: var(--accent-green);">EpochalQuant</span>
            </div>
            <ul class="nav-links">
                <li><a href="/">Inicio</a></li>
                <li><a href="/dashboard" class="active">Panel</a></li>
                <li><a href="/analytics">Analíticas</a></li>
                <li><a href="/blog">Blog</a></li>
                <li id="user-menu" class="hidden">
                    <span id="username"></span>
                    <button class="btn btn-secondary" onclick="logout()">Logout</button>
                </li>
                <li id="login-link">
                    <button class="btn btn-primary" onclick="showIniciar Sesión()">Iniciar Sesión</button>
                </li>
            </ul>
        </nav>
    </header>

    <main class="main-content">
        <div class="container">
            <!-- Authentication Form -->
            <div id="auth-section" class="hidden">
                <div class="auth-form">
                    <h2 style="color: var(--accent-green); margin-bottom: 1.5rem; text-align: center;">Iniciar Sesión to Panel</h2>
                    <form id="login-form">
                        <div class="form-group">
                            <label class="form-label" for="username">Usuario</label>
                            <input type="text" id="username" name="username" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <label class="form-label" for="password">Contraseña</label>
                            <input type="password" id="password" name="password" class="form-input" required>
                        </div>
                        <div class="form-group">
                            <button type="submit" class="btn btn-primary" style="width: 100%;">Iniciar Sesión</button>
                        </div>
                        <div id="auth-error" class="error-message hidden"></div>
                    </form>
                </div>
            </div>

            <!-- Panel Content -->
            <div id="dashboard-content" class="hidden">
                <!-- Overall Statistics -->
                <div class="stats-overview">
                    <div class="stat-card">
                        <span class="stat-number" id="total-bots">0</span>
                        <span class="stat-label">Bots Totales</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="active-bots">0</span>
                        <span class="stat-label">Bots Activos</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="total-profit">$0.00</span>
                        <span class="stat-label">Ganancia Total</span>
                    </div>
                    <div class="stat-card">
                        <span class="stat-number" id="win-rate">0%</span>
                        <span class="stat-label">Tasa de Éxito</span>
                    </div>
                </div>

                <div class="dashboard-grid">
                    <div class="main-panel">
                        <!-- Bots de Trading List -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Bots de Trading</h3>
                                <button class="btn btn-primary">+ Nuevo Bot</button>
                            </div>
                            <div id="bot-list" class="bot-list">
                                <div class="loading">Loading trading bots...</div>
                            </div>
                        </div>

                        <!-- Datos de Mercado en Tiempo Real -->
                        <div class="card">
                            <div class="card-header">
                                <h3 class="card-title">Datos de Mercado en Tiempo Real</h3>
                            </div>
                            <div id="market-data" class="real-time-data">
                                <div class="loading">Connecting to market data...</div>
                            </div>
                        </div>
                    </div>

                    <div class="sidebar">
                        <!-- Live Trading Indicators -->
                        <div class="card-header">
                            <h3 class="card-title">Indicadores en Vivo</h3>
                        </div>
                        <div id="live-indicators">
                            <div class="indicator-grid">
                                <div class="indicator">
                                    <div class="indicator-label">RSI</div>
                                    <div class="indicator-value" id="rsi-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">MACD</div>
                                    <div class="indicator-value" id="macd-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">EMA</div>
                                    <div class="indicator-value" id="ema-value">--</div>
                                </div>
                                <div class="indicator">
                                    <div class="indicator-label">VWAP</div>
                                    <div class="indicator-value" id="vwap-value">--</div>
                                </div>
                            </div>
                        </div>

                        <!-- Recent Trade Activity -->
                        <div style="margin-top: 2rem;">
                            <div class="card-header">
                                <h3 class="card-title">Operaciones Recientes</h3>
                            </div>
                            <div id="recent-trades">
                                <div class="loading">Loading recent trades...</div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </main>

    <script>
        let authToken = null;
        let websockets = new Map(); // Store WebSocket connections for each bot
        
        // Check for existing authentication on page load
        document.addEventListener('DOMContentLoaded', function() {
            authToken = localStorage.getItem('epochalquant_auth_token');
            if (authToken) {
                showPanel();
                loadPanelData();
            } else {
                showIniciar Sesión();
            }
        });

        // Authentication functions
        function showIniciar Sesión() {
            document.getElementById('auth-section').classList.remove('hidden');
            document.getElementById('dashboard-content').classList.add('hidden');
            document.getElementById('login-link').classList.remove('hidden');
            document.getElementById('user-menu').classList.add('hidden');
        }

        function showPanel() {
            document.getElementById('auth-section').classList.add('hidden');
            document.getElementById('dashboard-content').classList.remove('hidden');
            document.getElementById('login-link').classList.add('hidden');
            document.getElementById('user-menu').classList.remove('hidden');
        }

        function logout() {
            localStorage.removeItem('epochalquant_auth_token');
            authToken = null;
            // Close all WebSocket connections
            websockets.forEach(ws => ws.close());
            websockets.clear();
            showIniciar Sesión();
        }

        // Iniciar Sesión form submission
        document.getElementById('login-form').addEventListener('submit', async function(e) {
            e.preventDefault();
            
            const username = document.getElementById('username').value;
            const password = document.getElementById('password').value;
            const errorElement = document.getElementById('auth-error');
            
            try {
                const response = await fetch('/api/auth/login', {
                    method: 'POST',
                    headers: {
                        'Content-Type': 'application/json'
                    },
                    body: JSON.stringify({ username, password })
                });

                if (response.ok) {
                    const data = await response.json();
                    authToken = data.access_token;
                    localStorage.setItem('epochalquant_auth_token', authToken);
                    document.getElementById('username').textContent = data.username;
                    
                    errorElement.classList.add('hidden');
                    showPanel();
                    loadPanelData();
                } else {
                    const error = await response.json();
                    errorElement.textContent = error.message || 'Invalid credentials';
                    errorElement.classList.remove('hidden');
                }
            } catch (error) {
                errorElement.textContent = 'Connection error. Please try again.';
                errorElement.classList.remove('hidden');
            }
        });

        // Load dashboard data
        async function loadPanelData() {
            if (!authToken) return;

            try {
                // Load trading bots
                await loadTradingBots();
                
                // Load overall statistics
                await loadStatistics();
                
            } catch (error) {
                console.error('Error loading dashboard data:', error);
                if (error.message.includes('401')) {
                    logout(); // Token expired
                }
            }
        }

        // Load trading bots
        async function loadTradingBots() {
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    displayTradingBots(bots);
                    
                    // Connect to WebSockets for active bots
                    bots.filter(bot => bot.is_active).forEach(bot => {
                        connectBotWebSocket(bot.id);
                    });
                } else {
                    throw new Error(`HTTP ${response.status}`);
                }
            } catch (error) {
                document.getElementById('bot-list').innerHTML = '<div class="error-message">Error loading bots</div>';
                throw error;
            }
        }

        // Display trading bots
        function displayTradingBots(bots) {
            const botList = document.getElementById('bot-list');
            
            if (bots.length === 0) {
                botList.innerHTML = '<div class="loading">No trading bots found. Create your first bot!</div>';
                return;
            }

            botList.innerHTML = bots.map(bot => `
                <div class="bot-item">
                    <div class="bot-info">
                        <div class="bot-name">${bot.name}</div>
                        <div class="bot-symbol">${bot.symbol} • ${bot.broker}</div>
                        <div style="font-size: 0.8rem; color: var(--text-muted); margin-top: 0.25rem;">
                            Profit: $${bot.profit || '0.00'} • Trades: ${bot.total_trades || 0}
                        </div>
                    </div>
                    <div class="bot-status">
                        <div class="status-indicator ${bot.is_active ? 'status-active' : 'status-inactive'}"></div>
                        <span style="font-size: 0.9rem; margin-right: 1rem;">${bot.is_active ? 'Active' : 'Inactive'}</span>
                        <div class="bot-controls">
                            ${bot.is_active 
                                ? `<button class="btn btn-danger" onclick="stopBot('${bot.id}')">Stop</button>`
                                : `<button class="btn btn-success" onclick="startBot('${bot.id}')">Start</button>`
                            }
                            <button class="btn btn-secondary" onclick="viewBotDetails('${bot.id}')">Details</button>
                        </div>
                    </div>
                </div>
            `).join('');
        }

        // Load overall statistics
        async function loadStatistics() {
            // This would typically call a summary endpoint
            // For now, we'll calculate from the bots data
            try {
                const response = await fetch('/api/bots', {
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });

                if (response.ok) {
                    const bots = await response.json();
                    
                    const totalBots = bots.length;
                    const activeBots = bots.filter(bot => bot.is_active).length;
                    const totalProfit = bots.reduce((sum, bot) => sum + parseFloat(bot.profit || 0), 0);
                    const totalTrades = bots.reduce((sum, bot) => sum + (bot.total_trades || 0), 0);
                    const winningTrades = bots.reduce((sum, bot) => sum + (bot.winning_trades || 0), 0);
                    const winRate = totalTrades > 0 ? (winningTrades / totalTrades * 100) : 0;

                    document.getElementById('total-bots').textContent = totalBots;
                    document.getElementById('active-bots').textContent = activeBots;
                    document.getElementById('total-profit').textContent = `$${totalProfit.toFixed(2)}`;
                    document.getElementById('win-rate').textContent = `${winRate.toFixed(1)}%`;
                }
            } catch (error) {
                console.error('Error loading statistics:', error);
            }
        }

        // WebSocket connection for real-time data
        function connectBotWebSocket(botId) {
            if (websockets.has(botId)) return; // Already connected

            const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
            const ws = new WebSocket(`${protocol}//${window.location.host}/ws/${botId}`);
            
            ws.onopen = function() {
                console.log(`Connected to bot ${botId} WebSocket`);
            };
            
            ws.onmessage = function(event) {
                try {
                    const data = JSON.parse(event.data);
                    handleWebSocketMessage(botId, data);
                } catch (error) {
                    console.error('Error parsing WebSocket message:', error);
                }
            };
            
            ws.onclose = function() {
                console.log(`Disconnected from bot ${botId} WebSocket`);
                websockets.delete(botId);
                // Attempt to reconnect after 5 seconds
                setTimeout(() => connectBotWebSocket(botId), 5000);
            };
            
            ws.onerror = function(error) {
                console.error(`WebSocket error for bot ${botId}:`, error);
            };
            
            websockets.set(botId, ws);
        }

        // Handle WebSocket messages
        function handleWebSocketMessage(botId, data) {
            switch (data.type) {
                case 'technical_indicators':
                    updateTechnicalIndicators(data.data);
                    break;
                case 'market_data':
                    updateMarketData(data.data);
                    break;
                case 'trade_execution':
                    updateTradeExecution(data.data);
                    break;
                case 'welcome':
                    console.log(`Welcome message from bot ${data.bot_name}`);
                    break;
            }
        }

        // Update technical indicators display
        function updateTechnicalIndicators(data) {
            if (data.rsi) document.getElementById('rsi-value').textContent = parseFloat(data.rsi).toFixed(2);
            if (data.macd) document.getElementById('macd-value').textContent = parseFloat(data.macd).toFixed(4);
            if (data.ema_short) document.getElementById('ema-value').textContent = parseFloat(data.ema_short).toFixed(2);
            if (data.vwap) document.getElementById('vwap-value').textContent = parseFloat(data.vwap).toFixed(2);
        }

        // Update market data display
        function updateMarketData(data) {
            const marketDataDiv = document.getElementById('market-data');
            marketDataDiv.innerHTML = `
                <div style="display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: 1rem;">
                    <div class="indicator">
                        <div class="indicator-label">Price</div>
                        <div class="indicator-value">$${parseFloat(data.price).toFixed(2)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">Volume</div>
                        <div class="indicator-value">${parseFloat(data.volume).toFixed(0)}</div>
                    </div>
                    <div class="indicator">
                        <div class="indicator-label">24h Change</div>
                        <div class="indicator-value" style="color: ${data.change_percent_24h >= 0 ? 'var(--success-color)' : 'var(--warning-color)'}">
                            ${data.change_percent_24h ? parseFloat(data.change_percent_24h).toFixed(2) + '%' : '--'}
                        </div>
                    </div>
                </div>
            `;
        }

        // Update trade execution display
        function updateTradeExecution(data) {
            // Add to recent trades
            console.log('Trade executed:', data);
            // Refresh statistics
            loadStatistics();
        }

        // Bot control functions
        async function startBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/start`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    connectBotWebSocket(botId); // Connect to WebSocket
                }
            } catch (error) {
                console.error('Error starting bot:', error);
            }
        }

        async function stopBot(botId) {
            try {
                const response = await fetch(`/api/bots/${botId}/stop`, {
                    method: 'POST',
                    headers: {
                        'Authorization': `Bearer ${authToken}`
                    }
                });
                
                if (response.ok) {
                    await loadTradingBots(); // Refresh the list
                    // Close WebSocket connection
                    if (websockets.has(botId)) {
                        websockets.get(botId).close();
                        websockets.delete(botId);
                    }
                }
            } catch (error) {
                console.error('Error stopping bot:', error);
            }
        }

        function viewBotDetails(botId) {
            // This would open a detailed view/modal for the bot
            alert(`Bot details for ${botId} - Feature coming soon!`);
        }

        // Ping WebSocket connections periodically
        setInterval(() => {
            websockets.forEach((ws, botId) => {
                if (ws.readyState === WebSocket.OPEN) {
                    ws.send('ping');
                }
            });
        }, 30000); // Ping every 30 seconds
    </script>
"###;

fn dashboard_html_for(lang: Language) -> &'static str {
    match lang {
        Language::EnUs => DASHBOARD_BODY_HTML_EN,
        Language::PtBr => DASHBOARD_BODY_HTML_PT,
        Language::Es => DASHBOARD_BODY_HTML_ES,
    }
}

fn localized_dashboard_html(lang: Language) -> String {
    let lang_path = lang.as_path();
    let mut html = dashboard_html_for(lang).to_string();

    let replacements = [
        (r#"href=\"/dashboard\""#, format!(r#"href=\"/{}/dashboard\""#, lang_path)),
        (r#"href=\"/analytics\""#, format!(r#"href=\"/{}/analytics\""#, lang_path)),
        (r#"href=\"/blog\""#, format!(r#"href=\"/{}/blog\""#, lang_path)),
        (r#"href=\"/\""#, format!(r#"href=\"/{}\""#, lang_path)),
    ];

    for (from, to) in replacements {
        html = html.replace(from, &to);
    }

    html
}

#[component]
pub fn DashboardPage(lang: String) -> Element {
    let language = language_from_path(&lang);
    let body_html = localized_dashboard_html(language);
    let safe_html = sanitize_html(&body_html);

    rsx! {
        div { class: "dashboard-page",
            div { dangerous_inner_html: "{safe_html}" }
        }
    }
}

fn sanitize_html(raw: &str) -> String {
    Builder::default().clean(raw).to_string()
}

pub mod legacy {
    use crate::components::bot_form::BotForm;
    use crate::components::market_data::MarketDataWidget;
    use crate::components::strategy_forms::{DCAFormCard, LimitOrderFormCard};
    use crate::components::trading_bot::TradingBotCard;
    use crate::i18n::{language_from_path, t};
    use dioxus::prelude::*;

    #[derive(Clone, Debug, PartialEq)]
    pub struct IndicatorDescriptor {
        pub name: &'static str,
        pub category: &'static str,
        pub description: &'static str,
    }

    #[derive(Clone, Debug, PartialEq)]
    pub struct TradingBotData {
        pub id: String,
        pub name: String,
        pub symbol: String,
        pub is_active: bool,
        pub profit: f64,
        pub total_trades: i32,
        pub win_rate: f64,
    }

    #[component]
    pub fn LegacyDashboardPage(lang: String) -> Element {
        let language = language_from_path(&lang);
        let mut bots = use_signal(|| Vec::<TradingBotData>::new());
        let mut is_loading = use_signal(|| true);
        let mut selected_bot = use_signal(|| None::<String>);
        let indicators: Vec<IndicatorDescriptor> = available_indicators();

        use_effect(move || {
            spawn(async move {
                let mock_bots = vec![
                    TradingBotData {
                        id: "bot-1".to_string(),
                        name: "BTC/USDT Bot".to_string(),
                        symbol: "BTCUSDT".to_string(),
                        is_active: true,
                        profit: 125.50,
                        total_trades: 45,
                        win_rate: 78.2,
                    },
                    TradingBotData {
                        id: "bot-2".to_string(),
                        name: "ETH/USDT Bot".to_string(),
                        symbol: "ETHUSDT".to_string(),
                        is_active: false,
                        profit: -23.10,
                        total_trades: 12,
                        win_rate: 41.7,
                    },
                ];
                bots.set(mock_bots);
                is_loading.set(false);
            });
        });

        rsx! {
            div { class: "container",
                style: "padding: 2rem 0;",

                div {
                    style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 2rem;",
                    h1 {
                        style: "color: var(--text-light); font-size: 2.5rem; font-weight: 700;",
                        { t(language, "dashboard.title") }
                    }
                    button {
                        class: "btn-primary",
                        onclick: move |_| {},
                        { t(language, "dashboard.create_new_bot") }
                    }
                }

                div { class: "stats-grid",
                    style: "margin-bottom: 3rem;",
                    div { class: "stat-card",
                        span { class: "stat-number", "2" }
                        span { class: "stat-label", { t(language, "dashboard.stat.active_bots") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "$102.40" }
                        span { class: "stat-label", { t(language, "dashboard.stat.total_profit") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "57" }
                        span { class: "stat-label", { t(language, "dashboard.stat.total_trades") } }
                    }
                    div { class: "stat-card",
                        span { class: "stat-number", "68.4%" }
                        span { class: "stat-label", { t(language, "dashboard.stat.win_rate") } }
                    }
                }

                div {
                    style: "display: grid; grid-template-columns: 1fr 300px; gap: 2rem;",

                    div {
                        h2 {
                            style: "color: var(--accent-green); margin-bottom: 1.5rem; font-size: 1.8rem;",
                            { t(language, "dashboard.your_bots") }
                        }

                        if is_loading.read().clone() {
                            div {
                                style: "text-align: center; padding: 3rem; color: var(--text-muted);",
                                { t(language, "dashboard.loading") }
                            }
                        } else if bots.read().is_empty() {
                            div { class: "card",
                                style: "text-align: center; padding: 3rem;",
                                h3 {
                                    style: "color: var(--text-muted); margin-bottom: 1rem;",
                                    { t(language, "dashboard.no_bots") }
                                }
                                p {
                                    style: "color: var(--text-muted); margin-bottom: 2rem;",
                                    { t(language, "dashboard.no_bots_helper") }
                                }
                                button {
                                    class: "btn-primary",
                                    { t(language, "dashboard.create_first_bot") }
                                }
                            }
                        } else {
                            div {
                                for bot in bots.read().iter() {
                                    TradingBotCard {
                                        bot: bot.clone(),
                                        on_select: move |bot_id: String| {
                                            selected_bot.set(Some(bot_id));
                                        }
                                    }
                                }
                            }
                        }
                    }

                    div {
                        MarketDataWidget {}

                        div { class: "card",
                            style: "margin-top: 1rem;",
                            h3 {
                                style: "color: var(--accent-green); margin-bottom: 1rem;",
                                { t(language, "dashboard.quick_actions") }
                            }
                            div {
                                style: "display: flex; flex-direction: column; gap: 0.5rem;",
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; justify-content: center;",
                                    { t(language, "dashboard.quick.view_analytics") }
                                }
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                    { t(language, "dashboard.quick.download_reports") }
                                }
                                button {
                                    class: "btn-primary",
                                    style: "width: 100%; background-color: transparent; border: 1px solid var(--accent-green);",
                                    { t(language, "dashboard.quick.api_docs") }
                                }
                            }
                        }

                        div { class: "card",
                            style: "margin-top: 1rem;",
                            h3 {
                                style: "color: var(--accent-green); margin-bottom: 1rem;",
                                { t(language, "dashboard.supported_indicators") }
                            }
                            for ind in indicators.iter() {
                                div { class: "indicator-row",
                                    style: "margin-bottom: 0.75rem;",
                                    div { style: "font-weight: 600; color: var(--text-light);", "{ind.name}" }
                                    div { style: "color: var(--text-muted); font-size: 0.9rem;", "{ind.category} · {ind.description}" }
                                }
                            }
                        }

                        div { class: "card", style: "margin-top: 1rem;",
                            BotForm {}
                        }

                        LimitOrderFormCard {}

                        DCAFormCard { token: String::new() }
                    }
                }
            }
        }
    }

    pub fn available_indicators() -> Vec<IndicatorDescriptor> {
        vec![
            IndicatorDescriptor { name: "SMA", category: "Trend", description: "Simple Moving Average" },
            IndicatorDescriptor { name: "EMA", category: "Trend", description: "Exponential Moving Average" },
            IndicatorDescriptor { name: "WMA", category: "Trend", description: "Weighted Moving Average" },
            IndicatorDescriptor { name: "HMA", category: "Trend", description: "Hull Moving Average" },
            IndicatorDescriptor { name: "VWMA", category: "Trend", description: "Volume Weighted Moving Average" },
            IndicatorDescriptor { name: "MACD", category: "Trend", description: "Moving Average Convergence Divergence" },
            IndicatorDescriptor { name: "ADX/DMI", category: "Trend", description: "Average Directional Index / Directional Movement" },
            IndicatorDescriptor { name: "Parabolic SAR", category: "Trend", description: "Stop and Reverse" },
            IndicatorDescriptor { name: "Ichimoku Cloud", category: "Trend", description: "Multi-line cloud indicator" },
            IndicatorDescriptor { name: "Supertrend", category: "Trend", description: "ATR-based trailing bands" },
            IndicatorDescriptor { name: "RSI", category: "Momentum", description: "Relative Strength Index" },
            IndicatorDescriptor { name: "Stochastic RSI", category: "Momentum", description: "Stochastically scaled RSI" },
            IndicatorDescriptor { name: "MFI", category: "Momentum", description: "Money Flow Index" },
            IndicatorDescriptor { name: "CCI", category: "Momentum", description: "Commodity Channel Index" },
            IndicatorDescriptor { name: "MOM", category: "Momentum", description: "Momentum change" },
            IndicatorDescriptor { name: "ROC", category: "Momentum", description: "Rate of Change" },
            IndicatorDescriptor { name: "Bollinger Bands", category: "Volatility", description: "SMA ± StdDev bands" },
            IndicatorDescriptor { name: "ATR", category: "Volatility", description: "Average True Range" },
            IndicatorDescriptor { name: "Keltner Channels", category: "Volatility", description: "EMA ± ATR bands" },
            IndicatorDescriptor { name: "Donchian Channels", category: "Volatility", description: "High/Low channel" },
            IndicatorDescriptor { name: "OBV", category: "Volume", description: "On-Balance Volume" },
            IndicatorDescriptor { name: "VWAP", category: "Volume", description: "Volume Weighted Average Price" },
            IndicatorDescriptor { name: "Volume Oscillator", category: "Volume", description: "Short vs long volume" },
            IndicatorDescriptor { name: "Chaikin Money Flow", category: "Volume", description: "Accumulation/distribution flow" },
            IndicatorDescriptor { name: "Support/Resistance", category: "Market Structure", description: "Auto-detected levels" },
            IndicatorDescriptor { name: "Pivot Points", category: "Market Structure", description: "Classic floor pivots" },
            IndicatorDescriptor { name: "Fibonacci Retracements", category: "Market Structure", description: "Fib retracement levels" },
            IndicatorDescriptor { name: "Candle Patterns", category: "Market Structure", description: "Engulfing, hammer-like patterns" },
        ]
    }
}
