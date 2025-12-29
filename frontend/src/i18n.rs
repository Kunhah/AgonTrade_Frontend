#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Language {
    EnUs,
    PtBr,
    Es,
}

pub fn available_languages() -> &'static [Language] {
    &[Language::EnUs, Language::PtBr, Language::Es]
}

impl Language {
    pub fn as_path(&self) -> &'static str {
        match self {
            Language::EnUs => "en-us",
            Language::PtBr => "pt-br",
            Language::Es => "es",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Language::EnUs => "English",
            Language::PtBr => "Português (BR)",
            Language::Es => "Español",
        }
    }

    pub fn hreflang(&self) -> &'static str {
        match self {
            Language::EnUs => "en-US",
            Language::PtBr => "pt-BR",
            Language::Es => "es-ES",
        }
    }
}

pub fn language_from_path(value: &str) -> Language {
    match_supported_language(value).unwrap_or(Language::EnUs)
}

pub fn match_supported_language(value: &str) -> Option<Language> {
    match value.to_lowercase().as_str() {
        "pt-br" | "pt" | "pt_pt" => Some(Language::PtBr),
        "es" | "es-es" | "es_mx" => Some(Language::Es),
        "en-us" | "en" | "en_gb" | "en-au" | "" => Some(Language::EnUs),
        _ => None,
    }
}

pub fn t(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::PtBr => translate_pt_br(key).unwrap_or_else(|| translate_en_us(key)),
        Language::Es => translate_es(key).unwrap_or_else(|| translate_en_us(key)),
        Language::EnUs => translate_en_us(key),
    }
}

pub fn detect_preferred_language() -> Option<Language> {
    detect_preferred_language_impl()
}

#[cfg(target_arch = "wasm32")]
fn detect_preferred_language_impl() -> Option<Language> {

    let navigator = web_sys::window()?.navigator();
    let mut candidates: Vec<String> = Vec::new();

    let languages = navigator.languages();
    for lang in languages.iter() {
        if let Some(lang) = lang.as_string() {
            candidates.push(lang);
        }
    }

    if let Some(primary) = navigator.language() {
        candidates.push(primary);
    }

    candidates
        .iter()
        .filter_map(|l| match_supported_language(l))
        .next()
}

#[cfg(not(target_arch = "wasm32"))]
fn detect_preferred_language_impl() -> Option<Language> {
    None
}

fn translate_en_us(key: &'static str) -> &'static str {
    match key {
        "brand.name" => "Kairos",
        "nav.about" => "About",
        "nav.home" => "Home",
        "nav.blog" => "Blog",
        "nav.login" => "Login",
        "nav.language" => "Language",
        "meta.home.title" => "Kairos Trading | Automated Crypto Trading Bots",
        "meta.home.description" => "Automate cryptocurrency trading with multilingual dashboards, analytics, and bot controls that work across desktop, web, and mobile.",
        "meta.analytics.title" => "Trading Analytics | Kairos",
        "meta.analytics.description" => "Monitor crypto bot performance with real-time profit and loss, win rates, risk metrics, and market insights from Kairos Trading.",
        "meta.dashboard.title" => "Trading Dashboard | Kairos",
        "meta.dashboard.description" => "Manage crypto trading bots, adjust strategies, and review performance from a unified Kairos dashboard.",
        "meta.blog.title" => "Kairos Trading Blog | Automation Insights",
        "meta.blog.description" => "Guides and updates on crypto trading bots, automation strategies, and market analysis from the Kairos team.",
        "home.eyebrow" => "Kairos Trading",
        "home.title.line1" => "Trade...",
        "home.title.line2" => "while sleeping",
        "home.subtitle" => "Automated crypto trading with clear analytics and smart bots.",
        "analytics.title" => "Trading Analytics",
        "analytics.stat.total_profit" => "Total Profit (30d)",
        "analytics.stat.total_trades" => "Total Trades",
        "analytics.stat.win_rate" => "Win Rate",
        "analytics.stat.sharpe" => "Sharpe Ratio",
        "analytics.chart_title" => "Profit & Loss Over Time",
        "analytics.top_assets" => "Top Performing Assets",
        "analytics.trades_label" => "trades",
        "analytics.win_rate" => "win rate",
        "analytics.recent_trades" => "Recent Trades",
        "analytics.table.symbol" => "Symbol",
        "analytics.table.type" => "Type",
        "analytics.table.pnl" => "P&L",
        "analytics.table.time" => "Time",
        "analytics.risk_metrics" => "Risk Metrics",
        "blog.title" => "Kairos Trading Blog",
        "blog.subtitle" => "Insights, strategies, and updates from the world of cryptocurrency trading and automated trading bots.",
        "blog.featured.badge" => "FEATURED",
        "blog.featured.cta" => "Read Full Article",
        "blog.post.read_more" => "Read More",
        "blog.newsletter.title" => "Stay Updated",
        "blog.newsletter.copy" => "Subscribe to our newsletter to receive the latest trading insights, platform updates, and market analysis directly in your inbox.",
        "blog.newsletter.placeholder" => "Enter your email address",
        "blog.newsletter.cta" => "Subscribe",
        "dashboard.title" => "Trading Dashboard",
        "dashboard.create_new_bot" => "+ Create New Bot",
        "dashboard.stat.active_bots" => "Active Bots",
        "dashboard.stat.total_profit" => "Total Profit",
        "dashboard.stat.total_trades" => "Total Trades",
        "dashboard.stat.win_rate" => "Win Rate",
        "dashboard.your_bots" => "Your Trading Bots",
        "dashboard.loading" => "Loading your trading bots...",
        "dashboard.no_bots" => "No Trading Bots Yet",
        "dashboard.no_bots_helper" => "Create your first trading bot to start automated cryptocurrency trading.",
        "dashboard.create_first_bot" => "Create Your First Bot",
        "dashboard.quick_actions" => "Quick Actions",
        "dashboard.quick.view_analytics" => "View All Analytics",
        "dashboard.quick.download_reports" => "Download Reports",
        "dashboard.quick.api_docs" => "API Documentation",
        "dashboard.supported_indicators" => "Supported Indicators",
        "bot.status.active" => "ACTIVE",
        "bot.status.inactive" => "INACTIVE",
        "bot.stop" => "Stop",
        "bot.start" => "Start",
        "bot.metrics.profit" => "Profit",
        "bot.metrics.trades" => "Trades",
        "bot.metrics.win_rate" => "Win Rate",
        "bot.recent_activity" => "Recent Activity",
        "bot.activity.last_trade" => "Last trade: BUY at $43,250",
        "bot.activity.strategy_update" => "Strategy update: EMA crossover",
        "bot.actions.view_details" => "View Details",
        "bot.actions.edit" => "Edit Settings",
        "bot.actions.download" => "Download Report",
        "market.updated_now" => "Just now",
        "market.overview" => "Market Overview",
        "market.updated" => "Updated",
        "market.summary" => "Market Summary",
        "market.total_cap" => "Total Market Cap",
        "market.volume_24h" => "24h Volume",
        "market.btc_dom" => "BTC Dominance",
        "market.fear_greed" => "Fear & Greed",
        "market.quick_trade" => "🚀 Quick Trade",
        _ => key,
    }
}

fn translate_pt_br(key: &'static str) -> Option<&'static str> {
    match key {
        "brand.name" => Some("Kairos"),
        "nav.about" => Some("Sobre"),
        "nav.home" => Some("Início"),
        "nav.blog" => Some("Blog"),
        "nav.login" => Some("Entrar"),
        "nav.language" => Some("Idioma"),
        "meta.home.title" => Some("Kairos Trading | Bots de trading de cripto automatizados"),
        "meta.home.description" => Some("Automatize negociações de criptomoedas com painéis multilíngues, análises e controles de bots que funcionam no desktop, web e mobile."),
        "meta.analytics.title" => Some("Análises de Trading | Kairos"),
        "meta.analytics.description" => Some("Acompanhe o desempenho dos bots com lucro e perda em tempo real, taxa de acerto, métricas de risco e insights de mercado da Kairos Trading."),
        "meta.dashboard.title" => Some("Painel de Trading | Kairos"),
        "meta.dashboard.description" => Some("Gerencie bots de trading de cripto, ajuste estratégias e revise o desempenho em um painel unificado da Kairos."),
        "meta.blog.title" => Some("Blog da Kairos Trading | Insights de automação"),
        "meta.blog.description" => Some("Guias e novidades sobre bots de trading de cripto, estratégias de automação e análise de mercado da equipe Kairos."),
        "home.eyebrow" => Some("Kairos Trading"),
        "home.title.line1" => Some("Negocie..."),
        "home.title.line2" => Some("enquanto dorme"),
        "home.subtitle" => Some("Negociação automática de cripto com análises claras e robôs inteligentes."),
        "analytics.title" => Some("Análises de Trading"),
        "analytics.stat.total_profit" => Some("Lucro Total (30d)"),
        "analytics.stat.total_trades" => Some("Total de Trades"),
        "analytics.stat.win_rate" => Some("Taxa de Acerto"),
        "analytics.stat.sharpe" => Some("Índice de Sharpe"),
        "analytics.chart_title" => Some("Lucro e Perda ao longo do tempo"),
        "analytics.top_assets" => Some("Ativos com Melhor Desempenho"),
        "analytics.trades_label" => Some("trades"),
        "analytics.win_rate" => Some("taxa de acerto"),
        "analytics.recent_trades" => Some("Trades Recentes"),
        "analytics.table.symbol" => Some("Símbolo"),
        "analytics.table.type" => Some("Tipo"),
        "analytics.table.pnl" => Some("P&L"),
        "analytics.table.time" => Some("Horário"),
        "analytics.risk_metrics" => Some("Métricas de Risco"),
        "blog.title" => Some("Blog da Kairos Trading"),
        "blog.subtitle" => Some("Insights, estratégias e novidades do mundo de trading de criptos e bots automatizados."),
        "blog.featured.badge" => Some("DESTAQUE"),
        "blog.featured.cta" => Some("Ler artigo completo"),
        "blog.post.read_more" => Some("Ler mais"),
        "blog.newsletter.title" => Some("Fique por dentro"),
        "blog.newsletter.copy" => Some("Assine nossa newsletter para receber insights, novidades da plataforma e análises de mercado direto na sua caixa de entrada."),
        "blog.newsletter.placeholder" => Some("Digite seu e-mail"),
        "blog.newsletter.cta" => Some("Inscrever-se"),
        "dashboard.title" => Some("Painel de Trading"),
        "dashboard.create_new_bot" => Some("+ Criar Novo Bot"),
        "dashboard.stat.active_bots" => Some("Bots Ativos"),
        "dashboard.stat.total_profit" => Some("Lucro Total"),
        "dashboard.stat.total_trades" => Some("Total de Trades"),
        "dashboard.stat.win_rate" => Some("Taxa de Acerto"),
        "dashboard.your_bots" => Some("Seus bots de trading"),
        "dashboard.loading" => Some("Carregando seus bots..."),
        "dashboard.no_bots" => Some("Nenhum bot ainda"),
        "dashboard.no_bots_helper" => Some("Crie seu primeiro bot para começar a negociar automaticamente."),
        "dashboard.create_first_bot" => Some("Criar primeiro bot"),
        "dashboard.quick_actions" => Some("Ações rápidas"),
        "dashboard.quick.view_analytics" => Some("Ver todas as análises"),
        "dashboard.quick.download_reports" => Some("Baixar relatórios"),
        "dashboard.quick.api_docs" => Some("Documentação da API"),
        "dashboard.supported_indicators" => Some("Indicadores suportados"),
        "bot.status.active" => Some("ATIVO"),
        "bot.status.inactive" => Some("INATIVO"),
        "bot.stop" => Some("Parar"),
        "bot.start" => Some("Iniciar"),
        "bot.metrics.profit" => Some("Lucro"),
        "bot.metrics.trades" => Some("Trades"),
        "bot.metrics.win_rate" => Some("Taxa de acerto"),
        "bot.recent_activity" => Some("Atividade recente"),
        "bot.activity.last_trade" => Some("Última trade: COMPRA em $43.250"),
        "bot.activity.strategy_update" => Some("Atualização de estratégia: cruzamento EMA"),
        "bot.actions.view_details" => Some("Ver detalhes"),
        "bot.actions.edit" => Some("Editar configurações"),
        "bot.actions.download" => Some("Baixar relatório"),
        "market.updated_now" => Some("Agora mesmo"),
        "market.overview" => Some("Visão do mercado"),
        "market.updated" => Some("Atualizado"),
        "market.summary" => Some("Resumo do mercado"),
        "market.total_cap" => Some("Valor de mercado total"),
        "market.volume_24h" => Some("Volume 24h"),
        "market.btc_dom" => Some("Dominância do BTC"),
        "market.fear_greed" => Some("Medo & Ganância"),
        "market.quick_trade" => Some("🚀 Trade rápido"),
        _ => None,
    }
}

fn translate_es(key: &'static str) -> Option<&'static str> {
    match key {
        "brand.name" => Some("Kairos"),
        "nav.about" => Some("Acerca de"),
        "nav.home" => Some("Inicio"),
        "nav.blog" => Some("Blog"),
        "nav.login" => Some("Ingresar"),
        "nav.language" => Some("Idioma"),
        "meta.home.title" => Some("Kairos Trading | Bots de trading de cripto automatizados"),
        "meta.home.description" => Some("Automatiza el trading de criptomonedas con paneles multilingües, analíticas y controles de bots en desktop, web y móvil."),
        "meta.analytics.title" => Some("Analítica de Trading | Kairos"),
        "meta.analytics.description" => Some("Supervisa el rendimiento de bots con P&L en tiempo real, tasa de acierto, métricas de riesgo e insights de mercado de Kairos Trading."),
        "meta.dashboard.title" => Some("Panel de Trading | Kairos"),
        "meta.dashboard.description" => Some("Administra bots de trading de cripto, ajusta estrategias y revisa el rendimiento desde un panel unificado de Kairos."),
        "meta.blog.title" => Some("Blog de Kairos Trading | Insights de automatización"),
        "meta.blog.description" => Some("Guías y novedades sobre bots de trading de cripto, estrategias de automatización y análisis de mercado del equipo Kairos."),
        "home.eyebrow" => Some("Kairos Trading"),
        "home.title.line1" => Some("Opera..."),
        "home.title.line2" => Some("mientras duermes"),
        "home.subtitle" => Some("Trading automático de cripto con analíticas claras y bots inteligentes."),
        "analytics.title" => Some("Analítica de Trading"),
        "analytics.stat.total_profit" => Some("Ganancia Total (30d)"),
        "analytics.stat.total_trades" => Some("Total de Operaciones"),
        "analytics.stat.win_rate" => Some("Tasa de acierto"),
        "analytics.stat.sharpe" => Some("Ratio de Sharpe"),
        "analytics.chart_title" => Some("Ganancia y Pérdida en el tiempo"),
        "analytics.top_assets" => Some("Activos con mejor rendimiento"),
        "analytics.trades_label" => Some("operaciones"),
        "analytics.win_rate" => Some("tasa de acierto"),
        "analytics.recent_trades" => Some("Operaciones recientes"),
        "analytics.table.symbol" => Some("Símbolo"),
        "analytics.table.type" => Some("Tipo"),
        "analytics.table.pnl" => Some("P&L"),
        "analytics.table.time" => Some("Hora"),
        "analytics.risk_metrics" => Some("Métricas de riesgo"),
        "blog.title" => Some("Blog de Kairos Trading"),
        "blog.subtitle" => Some("Ideas, estrategias y novedades del trading de criptomonedas y bots automatizados."),
        "blog.featured.badge" => Some("DESTACADO"),
        "blog.featured.cta" => Some("Leer artículo completo"),
        "blog.post.read_more" => Some("Leer más"),
        "blog.newsletter.title" => Some("Mantente al día"),
        "blog.newsletter.copy" => Some("Suscríbete para recibir los últimos insights, novedades de la plataforma y análisis de mercado en tu bandeja de entrada."),
        "blog.newsletter.placeholder" => Some("Ingresa tu correo electrónico"),
        "blog.newsletter.cta" => Some("Suscribirse"),
        "dashboard.title" => Some("Panel de Trading"),
        "dashboard.create_new_bot" => Some("+ Crear nuevo bot"),
        "dashboard.stat.active_bots" => Some("Bots activos"),
        "dashboard.stat.total_profit" => Some("Ganancia total"),
        "dashboard.stat.total_trades" => Some("Total de operaciones"),
        "dashboard.stat.win_rate" => Some("Tasa de acierto"),
        "dashboard.your_bots" => Some("Tus bots de trading"),
        "dashboard.loading" => Some("Cargando tus bots..."),
        "dashboard.no_bots" => Some("Aún no hay bots"),
        "dashboard.no_bots_helper" => Some("Crea tu primer bot para empezar a operar automáticamente."),
        "dashboard.create_first_bot" => Some("Crear primer bot"),
        "dashboard.quick_actions" => Some("Acciones rápidas"),
        "dashboard.quick.view_analytics" => Some("Ver todas las analíticas"),
        "dashboard.quick.download_reports" => Some("Descargar reportes"),
        "dashboard.quick.api_docs" => Some("Documentación de API"),
        "dashboard.supported_indicators" => Some("Indicadores compatibles"),
        "bot.status.active" => Some("ACTIVO"),
        "bot.status.inactive" => Some("INACTIVO"),
        "bot.stop" => Some("Detener"),
        "bot.start" => Some("Iniciar"),
        "bot.metrics.profit" => Some("Ganancia"),
        "bot.metrics.trades" => Some("Operaciones"),
        "bot.metrics.win_rate" => Some("Tasa de acierto"),
        "bot.recent_activity" => Some("Actividad reciente"),
        "bot.activity.last_trade" => Some("Última operación: COMPRA a $43,250"),
        "bot.activity.strategy_update" => Some("Actualización de estrategia: cruce EMA"),
        "bot.actions.view_details" => Some("Ver detalles"),
        "bot.actions.edit" => Some("Editar configuración"),
        "bot.actions.download" => Some("Descargar reporte"),
        "market.updated_now" => Some("Justo ahora"),
        "market.overview" => Some("Visión del mercado"),
        "market.updated" => Some("Actualizado"),
        "market.summary" => Some("Resumen del mercado"),
        "market.total_cap" => Some("Capitalización total"),
        "market.volume_24h" => Some("Volumen 24h"),
        "market.btc_dom" => Some("Dominancia de BTC"),
        "market.fear_greed" => Some("Miedo y Codicia"),
        "market.quick_trade" => Some("🚀 Operación rápida"),
        _ => None,
    }
}
