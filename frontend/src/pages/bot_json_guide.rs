#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::i18n::Language;
use crate::seo::{apply_seo, bot_json_guide_seo};

/// Localized prose for the bot JSON guide page.
///
/// Only human-facing prose is translated. JSON code blocks, field names,
/// payload keys, endpoints, and any token rendered inside `code{}`/`pre{}`
/// stay literal — when a sentence references such a token it is kept verbatim
/// and only the surrounding words are translated.
fn bot_json_guide_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            // Hero
            "hero.eyebrow" => "Advanced bot docs",
            "hero.title" => "Advanced bot options & raw JSON reference",
            "hero.lede_before" => "This page documents the full power-user payload for bot creation. It covers the advanced knobs exposed by the backend, the exact raw JSON shape accepted by the API, and how the same payload maps to the Telegram and Discord ",
            "hero.lede_after" => " command.",
            "chip.web" => "Web dashboard",
            "chip.rest" => "REST API",
            "chip.telegram" => "Telegram bot",
            "chip.discord" => "Discord bot",
            // TOC
            "toc.title" => "On this page",
            "toc.foot" => "Backend defaults verified against the create-bot handler.",
            "toc.rules" => "1. Raw JSON rules",
            "toc.minimal" => "2. Smallest payload",
            "toc.defaults" => "3. Backend defaults",
            "toc.advanced" => "4. Advanced fields",
            "toc.indicator" => "5. Indicator config",
            "toc.grid" => "6. Grid config",
            "toc.ml" => "7. ML config",
            "toc.examples" => "8. Full examples",
            "toc.validation" => "9. Validation rules",
            "toc.quick" => "10. Raw vs quick-create",
            "toc.workflow" => "11. Recommended workflow",
            // Intro notice
            "notice.where.title" => "Where this payload works",
            "notice.where.body" => "Use the same create-bot payload in three places: the web dashboard, the REST create-bot endpoint, and the chat clients via `/bots create` followed by one JSON object. The backend schema is the source of truth — chat clients add convenience aliases for quick-create mode, but raw JSON bypasses those aliases and uses the canonical field names shown here.",
            // Section titles
            "sec.rules.title" => "Raw JSON rules",
            "sec.minimal.title" => "Smallest valid payload",
            "sec.defaults.title" => "Backend defaults when fields are omitted",
            "sec.advanced.title" => "Advanced top-level fields",
            "sec.indicator.title" => "Indicator config",
            "sec.grid.title" => "Grid config (`grid_config`)",
            "sec.ml.title" => "ML config (`ml_config`)",
            "sec.examples.title" => "Full examples",
            "sec.validation.title" => "Validation & edge cases",
            "sec.quick.title" => "Raw JSON vs quick-create flags",
            "sec.workflow.title" => "Recommended workflow",
            // 1. Rules
            "rules.item1" => "Send one JSON object, not partial fragments. In Telegram/Discord the format is `/bots create` followed by a JSON object.",
            "rules.item2" => "Use real JSON syntax: double-quoted keys, double-quoted strings, lowercase `true`/`false`, commas between fields, and square brackets for arrays.",
            "rules.item3" => "Use fractional percentages in most risk fields. Example: `0.05` means 5%, `0.25` means 25%, and `1` means 100%.",
            "rules.item4" => "Numbers can be integers or decimals. UUID references like `credential_id` must be strings.",
            "rules.item5" => "If you omit optional fields, the backend fills many of them with defaults. Those defaults are documented in section 3.",
            "rules.item6" => "The backend create flow defaults differ from the chat template in a few places. For predictable behavior, set fields explicitly instead of relying on the template.",
            // 2. Minimal
            "minimal.prose" => "This is the minimum the backend accepts for a standard spot bot. Everything else is filled in by the defaults in the next section.",
            "minimal.label" => "Minimal spot bot",
            // 3. Defaults
            "defaults.prose" => "These are the create-time defaults wired in the backend bot API. A raw JSON payload that omits these fields inherits the values listed here — not whatever the chat template happens to display.",
            "defaults.notice.title" => "Chat template ≠ backend defaults",
            "defaults.notice.body" => "The chat bot template advertises `timeframe: \"15m\"`, richer stop/take examples, and `is_minimal: false`. If you send a tiny raw JSON payload without those fields, the backend still defaults to `timeframe: \"1m\"`, `is_minimal: true`, and its own built-in stop/take values. If a value matters to you, write it explicitly.",
            // 4. Advanced
            "advanced.prose" => "These are the most useful advanced fields beyond `name`, `broker`, `symbol`, and `quantity`.",
            // 5. Indicator
            "indicator.prose" => "`indicator_config` is the deep customization object. Some fields are signal weights, some are periods/thresholds, and two of them switch the bot into alternate execution modes (grid in section 6, ML in section 7).",
            "indicator.notice.title" => "Chat command shortcut",
            "indicator.notice.body" => "In quick-create mode, the Telegram and Discord bots let you set common indicator fields with `key=value` flags and any arbitrary indicator field with the `ic_` prefix, e.g. `ic_supertrend_period=10`. In raw JSON mode, write the final nested structure under `indicator_config` directly.",
            // 6. Grid
            "grid.prose" => "Required when `indicator_config.bot_type=\"grid\"`. The backend validates the bounds, level count, and quote allocation strictly — invalid grids are rejected at create time.",
            // 7. ML
            "ml.prose" => "Optional. Lives under `indicator_config.ml_config`. When `enabled=true`, the request is tier-gated.",
            // 8. Examples
            "ex.futures.title" => "Futures bot with stored credentials",
            "ex.futures.body" => "Use this when you want an authenticated live futures bot without embedding exchange secrets in the message body.",
            "ex.watchlist.title" => "Best-signal scanner with watchlist",
            "ex.watchlist.body" => "Use this when one bot should watch several symbols and act only on the strongest opportunity.",
            "ex.grid.title" => "Grid bot",
            "ex.grid.body" => "Grid mode lives under `indicator_config.bot_type=\"grid\"`. The backend validates the bounds and quote allocation strictly.",
            "ex.onchain.title" => "On-chain bot",
            "ex.onchain.body" => "When `broker` is `onchain`, `chain` becomes mandatory. Without it the backend rejects the request.",
            "ex.ml.title" => "ML-enabled indicator config",
            "ex.ml.body" => "ML mode is tier-gated. The request shape is still valid, but the backend refuses it outside VIP/Fund/Enterprise tiers.",
            // 9. Validation
            "validation.brokers.title" => "Supported `broker` slugs",
            "validation.checks.title" => "Other server-side checks",
            "validation.check1" => "`quantity` must be greater than zero.",
            "validation.check2" => "`balance_allocation_pct` and `risk_per_trade_pct` must be greater than 0 and at most 1.",
            "validation.check3" => "`position_sizing_mode=percent_of_equity` without `balance_allocation_pct` is rejected.",
            "validation.check4" => "`position_sizing_mode=risk_per_trade` without `risk_per_trade_pct` is rejected.",
            "validation.check5" => "If `broker=onchain`, `chain` is mandatory.",
            "validation.check6" => "If `indicator_config.bot_type=\"grid\"`, then `grid_config` is mandatory and must satisfy: `lower_price > 0`, `upper_price > lower_price`, `grid_count` between 2 and 500, `total_quote > 0`, `stop_lower < lower_price`, and `stop_upper > upper_price` when provided.",
            "validation.check7" => "If `indicator_config.ml_config.enabled=true`, the request is tier-gated to VIP, Fund, and Enterprise.",
            "validation.check8" => "If you send `credential_id`, the backend stores no new inline API keys for that bot.",
            "validation.check9" => "For Coinbase- and KuCoin-style credentials, include `passphrase` when using inline credential fields.",
            // 10. Quick-create
            "quick.prose1" => "Telegram and Discord support two creation styles. Quick-create looks like:",
            "quick.label" => "Quick-create example",
            "quick.prose2" => "Raw JSON mode uses `/bots create` followed by a full JSON object. Quick-create is easier for simple cases, but covers only a subset of the backend schema and relies on alias parsing. Raw JSON is the better choice when you need watchlists, nested indicator config, grid config, ML config, organization linkage, or a payload you can reuse in scripts.",
            // 11. Workflow
            "workflow.item1" => "Start from the smallest valid payload and add one advanced feature at a time.",
            "workflow.item2" => "Keep `simulation_mode=true` until the payload is stable.",
            "workflow.item3" => "Use `credential_id` instead of pasting secrets into chat whenever possible.",
            "workflow.item4" => "Pin key fields explicitly (`timeframe`, stop/take values, sizing mode) so backend defaults do not surprise you.",
            "workflow.item5" => "For grid bots and ML bots, test the exact JSON in simulation first — those modes are more configuration-sensitive than standard signal bots.",
            // Broker slugs
            "broker.binance" => "Alias accepted by the backend; resolves to Binance Spot in most paths.",
            "broker.binance_spot" => "Binance Spot exchange (centralized).",
            "broker.binance_futures" => "Binance USDⓈ-M Futures.",
            "broker.coinbase" => "Coinbase Advanced Trade. Requires `passphrase` for inline credentials.",
            "broker.kraken" => "Kraken Spot.",
            "broker.kucoin" => "KuCoin Spot. Requires `passphrase` for inline credentials.",
            "broker.coinex" => "CoinEx Spot.",
            "broker.pancakeswap" => "PancakeSwap (BSC). Treated as on-chain liquidity routing.",
            "broker.sushiswap" => "SushiSwap. Treated as on-chain liquidity routing.",
            "broker.onchain" => "Generic on-chain broker. `chain` is mandatory (e.g. `polygon`, `ethereum`, `bsc`).",
            // Advanced field details
            "field.watchlist" => "Optional list of symbols to scan. When `only_best_signal=true`, the backend ensures the primary `symbol` is included even if you forgot it.",
            "field.only_best_signal" => "Tells the bot to choose the best signal from the watchlist instead of trading only the primary symbol. If true and `watchlist` is empty, the backend seeds the list with the main symbol.",
            "field.simulation_mode" => "Paper trading switch. Defaults to `true` when omitted in the backend create flow, so raw JSON can safely start in simulation unless you explicitly turn it off.",
            "field.is_minimal" => "Marks the bot as a minimal/basic bot. Defaults to `true` in the backend create flow, even though the chat template shows a richer example payload.",
            "field.position_sizing_mode" => "Sizing mode. `fixed_quantity` uses `quantity` directly. `percent_of_equity` requires `balance_allocation_pct`. `risk_per_trade` requires `risk_per_trade_pct`.",
            "field.balance_allocation_pct" => "Required when `position_sizing_mode=percent_of_equity`. Use fractions, not whole percents: `0.25` means 25% of equity.",
            "field.risk_per_trade_pct" => "Required when `position_sizing_mode=risk_per_trade`. Also expressed as a fraction: `0.01` means 1% risk per trade.",
            "field.credential_id" => "Reference an already-saved credential instead of sending raw exchange keys inline. If this is present, the backend ignores inline `api_key`, `secret_key`, and `passphrase` for storage.",
            "field.strategy_id" => "Optional strategy grouping/reference id. Useful when the bot belongs to a higher-level workflow or catalog entry.",
            "field.org_id" => "Optional organization scope. The authenticated user must have at least trader-level access in that org.",
            "field.leverage" => "Futures-only setting. Safe to omit for spot/on-chain bots. Pair it with `margin_type` and optionally `position_side`.",
            "field.margin_type" => "Usually `cross` or `isolated`. The chat clients accept those lowercase values and pass them through.",
            "field.position_side" => "Usually `both`, `long`, or `short` depending on broker capabilities and hedge mode.",
            "field.timeframe" => "Kline timeframe like `1m`, `5m`, `15m`, `1h`. Backend default is `1m` if omitted from raw JSON.",
            "field.chain" => "Required when `broker` is `onchain` (and recommended for `pancakeswap`/`sushiswap`). Example values include `polygon`, `ethereum`, or `bsc`.",
            "field.bot_type" => "Execution mode embedded inside `indicator_config`. Omit it or set `signal` for the indicator-driven strategy engine. Set `grid` to enable grid trading.",
            "field.grid_config" => "Required when `indicator_config.bot_type=grid`. Must include valid price bounds, grid count, and total quote allocation. See section 6.",
            "field.ml_config" => "Optional machine-learning settings. `enabled=true` is restricted to VIP, Fund, and Enterprise tiers in the backend. See section 7.",
            // Indicator field details
            "ind.sma_weight" => "Signal weight for simple moving average contribution.",
            "ind.ema_weight" => "Signal weight for EMA contribution.",
            "ind.wma_weight" => "Signal weight for WMA contribution.",
            "ind.hma_weight" => "Signal weight for HMA contribution.",
            "ind.vwma_weight" => "Signal weight for VWMA contribution.",
            "ind.macd_weight" => "Signal weight for MACD contribution.",
            "ind.adx_weight" => "Signal weight for ADX contribution.",
            "ind.parabolic_sar_weight" => "Signal weight for Parabolic SAR contribution.",
            "ind.ichimoku_weight" => "Signal weight for Ichimoku contribution.",
            "ind.supertrend_weight" => "Signal weight for Supertrend contribution.",
            "ind.rsi_weight" => "Signal weight for RSI contribution.",
            "ind.stoch_rsi_weight" => "Signal weight for Stoch RSI contribution.",
            "ind.mfi_weight" => "Signal weight for MFI contribution.",
            "ind.cci_weight" => "Signal weight for CCI contribution.",
            "ind.momentum_weight" => "Signal weight for momentum contribution.",
            "ind.roc_weight" => "Signal weight for rate-of-change contribution.",
            "ind.bollinger_weight" => "Signal weight for Bollinger contribution.",
            "ind.atr_weight" => "Signal weight for ATR contribution.",
            "ind.keltner_weight" => "Signal weight for Keltner channel contribution.",
            "ind.donchian_weight" => "Signal weight for Donchian contribution.",
            "ind.obv_weight" => "Signal weight for OBV contribution.",
            "ind.vwap_weight" => "Signal weight for VWAP contribution.",
            "ind.volume_osc_weight" => "Signal weight for volume oscillator contribution.",
            "ind.cmf_weight" => "Signal weight for Chaikin money flow contribution.",
            "ind.support_resistance_weight" => "Signal weight for support/resistance contribution.",
            "ind.pivot_points_weight" => "Signal weight for pivot points contribution.",
            "ind.fibonacci_weight" => "Signal weight for Fibonacci contribution.",
            "ind.candles_weight" => "Signal weight for candle-pattern contribution.",
            "ind.ml_weight" => "Signal weight for the ML model contribution when enabled.",
            "ind.bollinger_stddev" => "Standard deviation multiplier for Bollinger Bands.",
            "ind.macd_periods" => "MACD period tuple.",
            "ind.rsi_tuning" => "RSI tuning values.",
            "ind.stoch_tuning" => "Stoch RSI tuning values.",
            "ind.mfi_tuning" => "Money Flow Index tuning values.",
            "ind.cci_tuning" => "CCI tuning values.",
            "ind.momentum_roc_adx" => "Momentum, ROC, and ADX window lengths.",
            "ind.adx_trend_threshold" => "Threshold that defines a strong ADX trend.",
            "ind.supertrend_cfg" => "Supertrend configuration.",
            "ind.atr_keltner_donchian" => "ATR/Keltner/Donchian configuration.",
            "ind.volume_osc_windows" => "Volume oscillator windows.",
            "ind.cmf_sr_windows" => "CMF and support/resistance windows.",
            // Grid field details
            "grid.lower_price" => "Bottom of the grid range. Must be greater than 0.",
            "grid.upper_price" => "Top of the grid range. Must be strictly greater than `lower_price`.",
            "grid.grid_count" => "Number of grid levels. Must be between 2 and 500 (inclusive).",
            "grid.total_quote" => "Total quote currency allocated to the grid. Must be greater than 0.",
            "grid.spacing" => "Distribution of grid levels between `lower_price` and `upper_price`.",
            "grid.stop_lower" => "If set, must be strictly below `lower_price`. The grid halts when price falls through it.",
            "grid.stop_upper" => "If set, must be strictly above `upper_price`. The grid halts when price breaks through it.",
            // ML field details
            "ml.enabled" => "Master switch. Setting `true` is tier-gated to VIP, Fund, and Enterprise; the backend rejects the create call otherwise.",
            "ml.feature_keys" => "Indicator keys fed to the ML model (e.g. `rsi`, `macd`, `adx`, `vwap`). External data-layer columns use the `ext:` prefix (e.g. `ext:funding_z`, `ext:ofi_z`, `ext:user_mydata_col_chg`) and each must be covered by an entry in `feature_specs` — unknown or uncovered keys are rejected at validation.",
            "ml.feature_specs" => "Data-layer specs backing the `ext:` feature keys. Each spec is `{\"kind\": ...}` with kind one of `funding`, `taker_flow`, `open_interest`, `basis`, `liquidations`, `macro` (needs `dataset`, e.g. `VIXCLS`), or `custom` (needs `dataset` = your uploaded slug). Training resolves them from history and the live engine resolves the same specs live, so the model sees identical columns both times. Use the dashboard's Data workspace (Data layer tab) to discover columns and screen them for signal first.",
            "ml.data_timeframe" => "Kline timeframe used to build the training dataset, e.g. `1h`. Independent of the bot's live `timeframe`.",
            "ml.data_dir" => "Optional path override for cached training data. Most users should omit this.",
            "ml.horizon" => "Number of forward bars the model tries to predict.",
            "ml.min_samples" => "Minimum number of training samples required before the model will produce signals.",
            "ml.epochs" => "Training epochs. Higher = longer training, more overfitting risk.",
            "ml.learning_rate" => "Optimizer learning rate. Common values: `1e-3` to `1e-4`.",
            "ml.batch_size" => "Mini-batch size used during training.",
            "ml.l2_regularization" => "L2 weight decay. Helps fight overfitting.",
            "ml.validation_split" => "Fraction of training data held out for validation, e.g. `0.2`.",
            "ml.early_stop_patience" => "Stop training after this many epochs without validation improvement.",
            "ml.label_clip" => "Clip target labels to limit outlier influence on training.",
            "ml.prediction_threshold" => "Confidence threshold the model must clear before its signal contributes.",
            "ml.signal_weight" => "Weight applied to the ML signal when it does fire (separate from `ml_weight` in `indicator_config`).",
            _ => key,
        },
        Language::PtBr => match key {
            // Hero
            "hero.eyebrow" => "Documentação avançada de bots",
            "hero.title" => "Opções avançadas de bot e referência de JSON bruto",
            "hero.lede_before" => "Esta página documenta o payload completo para usuários avançados na criação de bots. Cobre os controles avançados expostos pelo backend, o formato exato de JSON bruto aceito pela API e como o mesmo payload corresponde ao comando ",
            "hero.lede_after" => " do Telegram e do Discord.",
            "chip.web" => "Painel web",
            "chip.rest" => "API REST",
            "chip.telegram" => "Bot do Telegram",
            "chip.discord" => "Bot do Discord",
            // TOC
            "toc.title" => "Nesta página",
            "toc.foot" => "Padrões do backend verificados contra o handler de criação de bots.",
            "toc.rules" => "1. Regras do JSON bruto",
            "toc.minimal" => "2. Menor payload",
            "toc.defaults" => "3. Padrões do backend",
            "toc.advanced" => "4. Campos avançados",
            "toc.indicator" => "5. Config de indicadores",
            "toc.grid" => "6. Config de grade",
            "toc.ml" => "7. Config de ML",
            "toc.examples" => "8. Exemplos completos",
            "toc.validation" => "9. Regras de validação",
            "toc.quick" => "10. Bruto vs. criação rápida",
            "toc.workflow" => "11. Fluxo recomendado",
            // Intro notice
            "notice.where.title" => "Onde este payload funciona",
            "notice.where.body" => "Use o mesmo payload de criação de bot em três lugares: o painel web, o endpoint REST de criação de bot e os clientes de chat via `/bots create` seguido de um único objeto JSON. O esquema do backend é a fonte da verdade — os clientes de chat adicionam aliases de conveniência para o modo de criação rápida, mas o JSON bruto ignora esses aliases e usa os nomes de campo canônicos mostrados aqui.",
            // Section titles
            "sec.rules.title" => "Regras do JSON bruto",
            "sec.minimal.title" => "Menor payload válido",
            "sec.defaults.title" => "Padrões do backend quando campos são omitidos",
            "sec.advanced.title" => "Campos avançados de nível superior",
            "sec.indicator.title" => "Config de indicadores",
            "sec.grid.title" => "Config de grade (`grid_config`)",
            "sec.ml.title" => "Config de ML (`ml_config`)",
            "sec.examples.title" => "Exemplos completos",
            "sec.validation.title" => "Validação e casos extremos",
            "sec.quick.title" => "JSON bruto vs. flags de criação rápida",
            "sec.workflow.title" => "Fluxo de trabalho recomendado",
            // 1. Rules
            "rules.item1" => "Envie um único objeto JSON, não fragmentos parciais. No Telegram/Discord o formato é `/bots create` seguido de um objeto JSON.",
            "rules.item2" => "Use sintaxe JSON real: chaves entre aspas duplas, strings entre aspas duplas, `true`/`false` em minúsculas, vírgulas entre os campos e colchetes para arrays.",
            "rules.item3" => "Use porcentagens fracionárias na maioria dos campos de risco. Exemplo: `0.05` significa 5%, `0.25` significa 25% e `1` significa 100%.",
            "rules.item4" => "Os números podem ser inteiros ou decimais. Referências UUID como `credential_id` devem ser strings.",
            "rules.item5" => "Se você omitir campos opcionais, o backend preenche muitos deles com padrões. Esses padrões estão documentados na seção 3.",
            "rules.item6" => "Os padrões do fluxo de criação do backend diferem do template de chat em alguns pontos. Para um comportamento previsível, defina os campos explicitamente em vez de confiar no template.",
            // 2. Minimal
            "minimal.prose" => "Este é o mínimo que o backend aceita para um bot spot padrão. Todo o resto é preenchido pelos padrões da próxima seção.",
            "minimal.label" => "Bot spot mínimo",
            // 3. Defaults
            "defaults.prose" => "Estes são os padrões aplicados no momento da criação na API de bots do backend. Um payload JSON bruto que omite esses campos herda os valores listados aqui — não o que o template de chat porventura exibe.",
            "defaults.notice.title" => "Template de chat ≠ padrões do backend",
            "defaults.notice.body" => "O template do bot de chat anuncia `timeframe: \"15m\"`, exemplos mais ricos de stop/take e `is_minimal: false`. Se você enviar um payload JSON bruto pequeno sem esses campos, o backend ainda usa por padrão `timeframe: \"1m\"`, `is_minimal: true` e seus próprios valores internos de stop/take. Se um valor for importante para você, escreva-o explicitamente.",
            // 4. Advanced
            "advanced.prose" => "Estes são os campos avançados mais úteis além de `name`, `broker`, `symbol` e `quantity`.",
            // 5. Indicator
            "indicator.prose" => "`indicator_config` é o objeto de personalização profunda. Alguns campos são pesos de sinal, alguns são períodos/limiares, e dois deles colocam o bot em modos de execução alternativos (grade na seção 6, ML na seção 7).",
            "indicator.notice.title" => "Atalho de comando de chat",
            "indicator.notice.body" => "No modo de criação rápida, os bots do Telegram e do Discord permitem definir campos de indicadores comuns com flags `key=value` e qualquer campo de indicador arbitrário com o prefixo `ic_`, por exemplo `ic_supertrend_period=10`. No modo JSON bruto, escreva a estrutura aninhada final diretamente em `indicator_config`.",
            // 6. Grid
            "grid.prose" => "Obrigatório quando `indicator_config.bot_type=\"grid\"`. O backend valida estritamente os limites, a contagem de níveis e a alocação de cotação — grades inválidas são rejeitadas no momento da criação.",
            // 7. ML
            "ml.prose" => "Opcional. Fica em `indicator_config.ml_config`. Quando `enabled=true`, a solicitação é restrita por plano.",
            // 8. Examples
            "ex.futures.title" => "Bot de futuros com credenciais armazenadas",
            "ex.futures.body" => "Use isto quando quiser um bot de futuros ao vivo autenticado sem incluir segredos da exchange no corpo da mensagem.",
            "ex.watchlist.title" => "Scanner de melhor sinal com watchlist",
            "ex.watchlist.body" => "Use isto quando um bot deve observar vários símbolos e agir apenas na oportunidade mais forte.",
            "ex.grid.title" => "Bot de grade",
            "ex.grid.body" => "O modo de grade fica em `indicator_config.bot_type=\"grid\"`. O backend valida estritamente os limites e a alocação de cotação.",
            "ex.onchain.title" => "Bot on-chain",
            "ex.onchain.body" => "Quando `broker` é `onchain`, `chain` torna-se obrigatório. Sem ele o backend rejeita a solicitação.",
            "ex.ml.title" => "Config de indicadores com ML ativado",
            "ex.ml.body" => "O modo ML é restrito por plano. O formato da solicitação ainda é válido, mas o backend o recusa fora dos planos VIP/Fund/Enterprise.",
            // 9. Validation
            "validation.brokers.title" => "Slugs de `broker` suportados",
            "validation.checks.title" => "Outras verificações do lado do servidor",
            "validation.check1" => "`quantity` deve ser maior que zero.",
            "validation.check2" => "`balance_allocation_pct` e `risk_per_trade_pct` devem ser maiores que 0 e no máximo 1.",
            "validation.check3" => "`position_sizing_mode=percent_of_equity` sem `balance_allocation_pct` é rejeitado.",
            "validation.check4" => "`position_sizing_mode=risk_per_trade` sem `risk_per_trade_pct` é rejeitado.",
            "validation.check5" => "Se `broker=onchain`, `chain` é obrigatório.",
            "validation.check6" => "Se `indicator_config.bot_type=\"grid\"`, então `grid_config` é obrigatório e deve satisfazer: `lower_price > 0`, `upper_price > lower_price`, `grid_count` entre 2 e 500, `total_quote > 0`, `stop_lower < lower_price` e `stop_upper > upper_price` quando fornecido.",
            "validation.check7" => "Se `indicator_config.ml_config.enabled=true`, a solicitação é restrita aos planos VIP, Fund e Enterprise.",
            "validation.check8" => "Se você enviar `credential_id`, o backend não armazena novas chaves de API inline para esse bot.",
            "validation.check9" => "Para credenciais no estilo Coinbase e KuCoin, inclua `passphrase` ao usar campos de credencial inline.",
            // 10. Quick-create
            "quick.prose1" => "O Telegram e o Discord oferecem dois estilos de criação. A criação rápida tem esta aparência:",
            "quick.label" => "Exemplo de criação rápida",
            "quick.prose2" => "O modo JSON bruto usa `/bots create` seguido de um objeto JSON completo. A criação rápida é mais fácil para casos simples, mas cobre apenas um subconjunto do esquema do backend e depende da análise de aliases. O JSON bruto é a melhor escolha quando você precisa de watchlists, config de indicadores aninhada, config de grade, config de ML, vínculo de organização ou um payload reutilizável em scripts.",
            // 11. Workflow
            "workflow.item1" => "Comece pelo menor payload válido e adicione um recurso avançado de cada vez.",
            "workflow.item2" => "Mantenha `simulation_mode=true` até o payload estar estável.",
            "workflow.item3" => "Use `credential_id` em vez de colar segredos no chat sempre que possível.",
            "workflow.item4" => "Fixe campos-chave explicitamente (`timeframe`, valores de stop/take, modo de dimensionamento) para que os padrões do backend não o surpreendam.",
            "workflow.item5" => "Para bots de grade e bots de ML, teste o JSON exato em simulação primeiro — esses modos são mais sensíveis à configuração do que os bots de sinal padrão.",
            // Broker slugs
            "broker.binance" => "Alias aceito pelo backend; resolve para Binance Spot na maioria dos caminhos.",
            "broker.binance_spot" => "Exchange Binance Spot (centralizada).",
            "broker.binance_futures" => "Binance USDⓈ-M Futures.",
            "broker.coinbase" => "Coinbase Advanced Trade. Requer `passphrase` para credenciais inline.",
            "broker.kraken" => "Kraken Spot.",
            "broker.kucoin" => "KuCoin Spot. Requer `passphrase` para credenciais inline.",
            "broker.coinex" => "CoinEx Spot.",
            "broker.pancakeswap" => "PancakeSwap (BSC). Tratado como roteamento de liquidez on-chain.",
            "broker.sushiswap" => "SushiSwap. Tratado como roteamento de liquidez on-chain.",
            "broker.onchain" => "Broker on-chain genérico. `chain` é obrigatório (ex.: `polygon`, `ethereum`, `bsc`).",
            // Advanced field details
            "field.watchlist" => "Lista opcional de símbolos a escanear. Quando `only_best_signal=true`, o backend garante que o `symbol` principal seja incluído mesmo que você o tenha esquecido.",
            "field.only_best_signal" => "Diz ao bot para escolher o melhor sinal da watchlist em vez de negociar apenas o símbolo principal. Se for true e `watchlist` estiver vazia, o backend preenche a lista com o símbolo principal.",
            "field.simulation_mode" => "Interruptor de paper trading. Assume `true` por padrão quando omitido no fluxo de criação do backend, de modo que o JSON bruto pode iniciar com segurança em simulação a menos que você o desligue explicitamente.",
            "field.is_minimal" => "Marca o bot como um bot mínimo/básico. Assume `true` por padrão no fluxo de criação do backend, mesmo que o template de chat mostre um payload de exemplo mais rico.",
            "field.position_sizing_mode" => "Modo de dimensionamento. `fixed_quantity` usa `quantity` diretamente. `percent_of_equity` requer `balance_allocation_pct`. `risk_per_trade` requer `risk_per_trade_pct`.",
            "field.balance_allocation_pct" => "Obrigatório quando `position_sizing_mode=percent_of_equity`. Use frações, não porcentagens inteiras: `0.25` significa 25% do patrimônio.",
            "field.risk_per_trade_pct" => "Obrigatório quando `position_sizing_mode=risk_per_trade`. Também expresso como fração: `0.01` significa 1% de risco por operação.",
            "field.credential_id" => "Referencie uma credencial já salva em vez de enviar chaves brutas da exchange inline. Se isto estiver presente, o backend ignora `api_key`, `secret_key` e `passphrase` inline para armazenamento.",
            "field.strategy_id" => "ID opcional de agrupamento/referência de estratégia. Útil quando o bot pertence a um fluxo de nível superior ou a uma entrada de catálogo.",
            "field.org_id" => "Escopo de organização opcional. O usuário autenticado deve ter pelo menos acesso de nível trader naquela organização.",
            "field.leverage" => "Configuração exclusiva de futuros. Pode ser omitida com segurança para bots spot/on-chain. Combine-a com `margin_type` e, opcionalmente, `position_side`.",
            "field.margin_type" => "Geralmente `cross` ou `isolated`. Os clientes de chat aceitam esses valores em minúsculas e os repassam.",
            "field.position_side" => "Geralmente `both`, `long` ou `short`, dependendo das capacidades da corretora e do modo hedge.",
            "field.timeframe" => "Timeframe de kline como `1m`, `5m`, `15m`, `1h`. O padrão do backend é `1m` se omitido do JSON bruto.",
            "field.chain" => "Obrigatório quando `broker` é `onchain` (e recomendado para `pancakeswap`/`sushiswap`). Valores de exemplo incluem `polygon`, `ethereum` ou `bsc`.",
            "field.bot_type" => "Modo de execução embutido dentro de `indicator_config`. Omita-o ou defina `signal` para o motor de estratégia baseado em indicadores. Defina `grid` para ativar o trading em grade.",
            "field.grid_config" => "Obrigatório quando `indicator_config.bot_type=grid`. Deve incluir limites de preço válidos, contagem de grade e alocação total de cotação. Veja a seção 6.",
            "field.ml_config" => "Configurações opcionais de machine learning. `enabled=true` é restrito aos planos VIP, Fund e Enterprise no backend. Veja a seção 7.",
            // Indicator field details
            "ind.sma_weight" => "Peso do sinal para a contribuição da média móvel simples.",
            "ind.ema_weight" => "Peso do sinal para a contribuição da EMA.",
            "ind.wma_weight" => "Peso do sinal para a contribuição da WMA.",
            "ind.hma_weight" => "Peso do sinal para a contribuição da HMA.",
            "ind.vwma_weight" => "Peso do sinal para a contribuição da VWMA.",
            "ind.macd_weight" => "Peso do sinal para a contribuição do MACD.",
            "ind.adx_weight" => "Peso do sinal para a contribuição do ADX.",
            "ind.parabolic_sar_weight" => "Peso do sinal para a contribuição do Parabolic SAR.",
            "ind.ichimoku_weight" => "Peso do sinal para a contribuição do Ichimoku.",
            "ind.supertrend_weight" => "Peso do sinal para a contribuição do Supertrend.",
            "ind.rsi_weight" => "Peso do sinal para a contribuição do RSI.",
            "ind.stoch_rsi_weight" => "Peso do sinal para a contribuição do Stoch RSI.",
            "ind.mfi_weight" => "Peso do sinal para a contribuição do MFI.",
            "ind.cci_weight" => "Peso do sinal para a contribuição do CCI.",
            "ind.momentum_weight" => "Peso do sinal para a contribuição do momentum.",
            "ind.roc_weight" => "Peso do sinal para a contribuição da taxa de variação (ROC).",
            "ind.bollinger_weight" => "Peso do sinal para a contribuição das Bandas de Bollinger.",
            "ind.atr_weight" => "Peso do sinal para a contribuição do ATR.",
            "ind.keltner_weight" => "Peso do sinal para a contribuição do canal de Keltner.",
            "ind.donchian_weight" => "Peso do sinal para a contribuição do Donchian.",
            "ind.obv_weight" => "Peso do sinal para a contribuição do OBV.",
            "ind.vwap_weight" => "Peso do sinal para a contribuição do VWAP.",
            "ind.volume_osc_weight" => "Peso do sinal para a contribuição do oscilador de volume.",
            "ind.cmf_weight" => "Peso do sinal para a contribuição do Chaikin Money Flow.",
            "ind.support_resistance_weight" => "Peso do sinal para a contribuição de suporte/resistência.",
            "ind.pivot_points_weight" => "Peso do sinal para a contribuição dos pontos de pivô.",
            "ind.fibonacci_weight" => "Peso do sinal para a contribuição de Fibonacci.",
            "ind.candles_weight" => "Peso do sinal para a contribuição de padrões de candle.",
            "ind.ml_weight" => "Peso do sinal para a contribuição do modelo de ML quando ativado.",
            "ind.bollinger_stddev" => "Multiplicador de desvio padrão para as Bandas de Bollinger.",
            "ind.macd_periods" => "Tupla de períodos do MACD.",
            "ind.rsi_tuning" => "Valores de ajuste do RSI.",
            "ind.stoch_tuning" => "Valores de ajuste do Stoch RSI.",
            "ind.mfi_tuning" => "Valores de ajuste do Money Flow Index.",
            "ind.cci_tuning" => "Valores de ajuste do CCI.",
            "ind.momentum_roc_adx" => "Comprimentos das janelas de momentum, ROC e ADX.",
            "ind.adx_trend_threshold" => "Limiar que define uma tendência forte de ADX.",
            "ind.supertrend_cfg" => "Configuração do Supertrend.",
            "ind.atr_keltner_donchian" => "Configuração de ATR/Keltner/Donchian.",
            "ind.volume_osc_windows" => "Janelas do oscilador de volume.",
            "ind.cmf_sr_windows" => "Janelas de CMF e de suporte/resistência.",
            // Grid field details
            "grid.lower_price" => "Fundo do intervalo da grade. Deve ser maior que 0.",
            "grid.upper_price" => "Topo do intervalo da grade. Deve ser estritamente maior que `lower_price`.",
            "grid.grid_count" => "Número de níveis da grade. Deve estar entre 2 e 500 (inclusive).",
            "grid.total_quote" => "Total da moeda de cotação alocado à grade. Deve ser maior que 0.",
            "grid.spacing" => "Distribuição dos níveis da grade entre `lower_price` e `upper_price`.",
            "grid.stop_lower" => "Se definido, deve ser estritamente abaixo de `lower_price`. A grade para quando o preço cai abaixo dele.",
            "grid.stop_upper" => "Se definido, deve ser estritamente acima de `upper_price`. A grade para quando o preço rompe acima dele.",
            // ML field details
            "ml.enabled" => "Interruptor principal. Definir como `true` é restrito aos planos VIP, Fund e Enterprise; caso contrário, o backend rejeita a chamada de criação.",
            "ml.feature_keys" => "Chaves de indicadores alimentadas ao modelo de ML (ex.: `rsi`, `macd`, `adx`, `vwap`). Colunas externas da camada de dados usam o prefixo `ext:` (ex.: `ext:funding_z`, `ext:ofi_z`, `ext:user_meudado_col_chg`) e cada uma deve ser coberta por uma entrada em `feature_specs` — chaves desconhecidas ou sem cobertura são rejeitadas na validação.",
            "ml.feature_specs" => "Especificações da camada de dados que respaldam as chaves `ext:`. Cada spec é `{\"kind\": ...}` com kind entre `funding`, `taker_flow`, `open_interest`, `basis`, `liquidations`, `macro` (requer `dataset`, ex.: `VIXCLS`) ou `custom` (requer `dataset` = o slug do seu upload). O treinamento as resolve do histórico e o engine ao vivo resolve as MESMAS specs em tempo real — o modelo vê colunas idênticas nos dois momentos. Use o painel Research Data do dashboard para descobrir colunas e triá-las por sinal antes.",
            "ml.data_timeframe" => "Timeframe de kline usado para construir o conjunto de dados de treinamento, ex.: `1h`. Independente do `timeframe` ao vivo do bot.",
            "ml.data_dir" => "Substituição opcional de caminho para dados de treinamento em cache. A maioria dos usuários deve omitir isto.",
            "ml.horizon" => "Número de barras futuras que o modelo tenta prever.",
            "ml.min_samples" => "Número mínimo de amostras de treinamento exigido antes que o modelo produza sinais.",
            "ml.epochs" => "Épocas de treinamento. Mais = treinamento mais longo, maior risco de overfitting.",
            "ml.learning_rate" => "Taxa de aprendizado do otimizador. Valores comuns: `1e-3` a `1e-4`.",
            "ml.batch_size" => "Tamanho do mini-lote usado durante o treinamento.",
            "ml.l2_regularization" => "Decaimento de peso L2. Ajuda a combater o overfitting.",
            "ml.validation_split" => "Fração dos dados de treinamento reservada para validação, ex.: `0.2`.",
            "ml.early_stop_patience" => "Interrompe o treinamento após esta quantidade de épocas sem melhora na validação.",
            "ml.label_clip" => "Limita os rótulos-alvo para reduzir a influência de outliers no treinamento.",
            "ml.prediction_threshold" => "Limiar de confiança que o modelo deve ultrapassar antes que seu sinal contribua.",
            "ml.signal_weight" => "Peso aplicado ao sinal de ML quando ele dispara (separado de `ml_weight` em `indicator_config`).",
            _ => bot_json_guide_text(Language::EnUs, key),
        },
        Language::Es => match key {
            // Hero
            "hero.eyebrow" => "Documentación avanzada de bots",
            "hero.title" => "Opciones avanzadas de bot y referencia de JSON crudo",
            "hero.lede_before" => "Esta página documenta el payload completo para usuarios avanzados en la creación de bots. Cubre los controles avanzados expuestos por el backend, el formato exacto de JSON crudo que acepta la API y cómo el mismo payload corresponde al comando ",
            "hero.lede_after" => " de Telegram y Discord.",
            "chip.web" => "Panel web",
            "chip.rest" => "API REST",
            "chip.telegram" => "Bot de Telegram",
            "chip.discord" => "Bot de Discord",
            // TOC
            "toc.title" => "En esta página",
            "toc.foot" => "Valores por defecto del backend verificados contra el handler de creación de bots.",
            "toc.rules" => "1. Reglas del JSON crudo",
            "toc.minimal" => "2. Payload más pequeño",
            "toc.defaults" => "3. Valores por defecto del backend",
            "toc.advanced" => "4. Campos avanzados",
            "toc.indicator" => "5. Config de indicadores",
            "toc.grid" => "6. Config de grid",
            "toc.ml" => "7. Config de ML",
            "toc.examples" => "8. Ejemplos completos",
            "toc.validation" => "9. Reglas de validación",
            "toc.quick" => "10. Crudo vs. creación rápida",
            "toc.workflow" => "11. Flujo recomendado",
            // Intro notice
            "notice.where.title" => "Dónde funciona este payload",
            "notice.where.body" => "Usa el mismo payload de creación de bot en tres lugares: el panel web, el endpoint REST de creación de bot y los clientes de chat mediante `/bots create` seguido de un único objeto JSON. El esquema del backend es la fuente de la verdad: los clientes de chat agregan alias de conveniencia para el modo de creación rápida, pero el JSON crudo omite esos alias y usa los nombres de campo canónicos que se muestran aquí.",
            // Section titles
            "sec.rules.title" => "Reglas del JSON crudo",
            "sec.minimal.title" => "Payload válido más pequeño",
            "sec.defaults.title" => "Valores por defecto del backend cuando se omiten campos",
            "sec.advanced.title" => "Campos avanzados de nivel superior",
            "sec.indicator.title" => "Config de indicadores",
            "sec.grid.title" => "Config de grid (`grid_config`)",
            "sec.ml.title" => "Config de ML (`ml_config`)",
            "sec.examples.title" => "Ejemplos completos",
            "sec.validation.title" => "Validación y casos límite",
            "sec.quick.title" => "JSON crudo vs. flags de creación rápida",
            "sec.workflow.title" => "Flujo de trabajo recomendado",
            // 1. Rules
            "rules.item1" => "Envía un único objeto JSON, no fragmentos parciales. En Telegram/Discord el formato es `/bots create` seguido de un objeto JSON.",
            "rules.item2" => "Usa sintaxis JSON real: claves entre comillas dobles, cadenas entre comillas dobles, `true`/`false` en minúsculas, comas entre los campos y corchetes para los arreglos.",
            "rules.item3" => "Usa porcentajes fraccionarios en la mayoría de los campos de riesgo. Ejemplo: `0.05` significa 5%, `0.25` significa 25% y `1` significa 100%.",
            "rules.item4" => "Los números pueden ser enteros o decimales. Las referencias UUID como `credential_id` deben ser cadenas.",
            "rules.item5" => "Si omites campos opcionales, el backend completa muchos de ellos con valores por defecto. Esos valores están documentados en la sección 3.",
            "rules.item6" => "Los valores por defecto del flujo de creación del backend difieren de la plantilla de chat en algunos puntos. Para un comportamiento predecible, define los campos explícitamente en lugar de confiar en la plantilla.",
            // 2. Minimal
            "minimal.prose" => "Esto es lo mínimo que el backend acepta para un bot spot estándar. Todo lo demás lo completan los valores por defecto de la siguiente sección.",
            "minimal.label" => "Bot spot mínimo",
            // 3. Defaults
            "defaults.prose" => "Estos son los valores por defecto en el momento de la creación cableados en la API de bots del backend. Un payload JSON crudo que omite estos campos hereda los valores que se enumeran aquí, no lo que la plantilla de chat muestre.",
            "defaults.notice.title" => "Plantilla de chat ≠ valores por defecto del backend",
            "defaults.notice.body" => "La plantilla del bot de chat anuncia `timeframe: \"15m\"`, ejemplos más completos de stop/take y `is_minimal: false`. Si envías un payload JSON crudo pequeño sin esos campos, el backend igualmente usa por defecto `timeframe: \"1m\"`, `is_minimal: true` y sus propios valores internos de stop/take. Si un valor te importa, escríbelo explícitamente.",
            // 4. Advanced
            "advanced.prose" => "Estos son los campos avanzados más útiles más allá de `name`, `broker`, `symbol` y `quantity`.",
            // 5. Indicator
            "indicator.prose" => "`indicator_config` es el objeto de personalización profunda. Algunos campos son pesos de señal, otros son periodos/umbrales, y dos de ellos cambian el bot a modos de ejecución alternativos (grid en la sección 6, ML en la sección 7).",
            "indicator.notice.title" => "Atajo de comando de chat",
            "indicator.notice.body" => "En el modo de creación rápida, los bots de Telegram y Discord te permiten definir campos de indicadores comunes con flags `key=value` y cualquier campo de indicador arbitrario con el prefijo `ic_`, por ejemplo `ic_supertrend_period=10`. En el modo JSON crudo, escribe la estructura anidada final directamente en `indicator_config`.",
            // 6. Grid
            "grid.prose" => "Obligatorio cuando `indicator_config.bot_type=\"grid\"`. El backend valida estrictamente los límites, el número de niveles y la asignación de cotización: las grids inválidas se rechazan en el momento de la creación.",
            // 7. ML
            "ml.prose" => "Opcional. Vive en `indicator_config.ml_config`. Cuando `enabled=true`, la solicitud está restringida por plan.",
            // 8. Examples
            "ex.futures.title" => "Bot de futuros con credenciales guardadas",
            "ex.futures.body" => "Usa esto cuando quieras un bot de futuros en vivo autenticado sin incrustar secretos de la exchange en el cuerpo del mensaje.",
            "ex.watchlist.title" => "Escáner de mejor señal con watchlist",
            "ex.watchlist.body" => "Usa esto cuando un bot deba observar varios símbolos y actuar solo en la oportunidad más fuerte.",
            "ex.grid.title" => "Bot de grid",
            "ex.grid.body" => "El modo grid vive en `indicator_config.bot_type=\"grid\"`. El backend valida estrictamente los límites y la asignación de cotización.",
            "ex.onchain.title" => "Bot on-chain",
            "ex.onchain.body" => "Cuando `broker` es `onchain`, `chain` se vuelve obligatorio. Sin él, el backend rechaza la solicitud.",
            "ex.ml.title" => "Config de indicadores con ML activado",
            "ex.ml.body" => "El modo ML está restringido por plan. El formato de la solicitud sigue siendo válido, pero el backend lo rechaza fuera de los planes VIP/Fund/Enterprise.",
            // 9. Validation
            "validation.brokers.title" => "Slugs de `broker` admitidos",
            "validation.checks.title" => "Otras verificaciones del lado del servidor",
            "validation.check1" => "`quantity` debe ser mayor que cero.",
            "validation.check2" => "`balance_allocation_pct` y `risk_per_trade_pct` deben ser mayores que 0 y como máximo 1.",
            "validation.check3" => "`position_sizing_mode=percent_of_equity` sin `balance_allocation_pct` se rechaza.",
            "validation.check4" => "`position_sizing_mode=risk_per_trade` sin `risk_per_trade_pct` se rechaza.",
            "validation.check5" => "Si `broker=onchain`, `chain` es obligatorio.",
            "validation.check6" => "Si `indicator_config.bot_type=\"grid\"`, entonces `grid_config` es obligatorio y debe cumplir: `lower_price > 0`, `upper_price > lower_price`, `grid_count` entre 2 y 500, `total_quote > 0`, `stop_lower < lower_price` y `stop_upper > upper_price` cuando se proporciona.",
            "validation.check7" => "Si `indicator_config.ml_config.enabled=true`, la solicitud está restringida a los planes VIP, Fund y Enterprise.",
            "validation.check8" => "Si envías `credential_id`, el backend no almacena nuevas claves de API inline para ese bot.",
            "validation.check9" => "Para credenciales al estilo de Coinbase y KuCoin, incluye `passphrase` al usar campos de credencial inline.",
            // 10. Quick-create
            "quick.prose1" => "Telegram y Discord admiten dos estilos de creación. La creación rápida se ve así:",
            "quick.label" => "Ejemplo de creación rápida",
            "quick.prose2" => "El modo JSON crudo usa `/bots create` seguido de un objeto JSON completo. La creación rápida es más fácil para casos simples, pero cubre solo un subconjunto del esquema del backend y depende del análisis de alias. El JSON crudo es la mejor opción cuando necesitas watchlists, config de indicadores anidada, config de grid, config de ML, vínculo de organización o un payload reutilizable en scripts.",
            // 11. Workflow
            "workflow.item1" => "Empieza por el payload válido más pequeño y agrega una función avanzada a la vez.",
            "workflow.item2" => "Mantén `simulation_mode=true` hasta que el payload sea estable.",
            "workflow.item3" => "Usa `credential_id` en lugar de pegar secretos en el chat siempre que sea posible.",
            "workflow.item4" => "Fija los campos clave explícitamente (`timeframe`, valores de stop/take, modo de dimensionamiento) para que los valores por defecto del backend no te sorprendan.",
            "workflow.item5" => "Para bots de grid y bots de ML, prueba primero el JSON exacto en simulación: esos modos son más sensibles a la configuración que los bots de señal estándar.",
            // Broker slugs
            "broker.binance" => "Alias aceptado por el backend; se resuelve a Binance Spot en la mayoría de las rutas.",
            "broker.binance_spot" => "Exchange Binance Spot (centralizada).",
            "broker.binance_futures" => "Binance USDⓈ-M Futures.",
            "broker.coinbase" => "Coinbase Advanced Trade. Requiere `passphrase` para credenciales inline.",
            "broker.kraken" => "Kraken Spot.",
            "broker.kucoin" => "KuCoin Spot. Requiere `passphrase` para credenciales inline.",
            "broker.coinex" => "CoinEx Spot.",
            "broker.pancakeswap" => "PancakeSwap (BSC). Se trata como enrutamiento de liquidez on-chain.",
            "broker.sushiswap" => "SushiSwap. Se trata como enrutamiento de liquidez on-chain.",
            "broker.onchain" => "Broker on-chain genérico. `chain` es obligatorio (ej.: `polygon`, `ethereum`, `bsc`).",
            // Advanced field details
            "field.watchlist" => "Lista opcional de símbolos a escanear. Cuando `only_best_signal=true`, el backend garantiza que el `symbol` principal se incluya aunque lo hayas olvidado.",
            "field.only_best_signal" => "Le dice al bot que elija la mejor señal de la watchlist en lugar de operar solo el símbolo principal. Si es true y `watchlist` está vacía, el backend llena la lista con el símbolo principal.",
            "field.simulation_mode" => "Interruptor de paper trading. Toma `true` por defecto cuando se omite en el flujo de creación del backend, por lo que el JSON crudo puede iniciar con seguridad en simulación a menos que lo desactives explícitamente.",
            "field.is_minimal" => "Marca el bot como un bot mínimo/básico. Toma `true` por defecto en el flujo de creación del backend, aunque la plantilla de chat muestre un payload de ejemplo más completo.",
            "field.position_sizing_mode" => "Modo de dimensionamiento. `fixed_quantity` usa `quantity` directamente. `percent_of_equity` requiere `balance_allocation_pct`. `risk_per_trade` requiere `risk_per_trade_pct`.",
            "field.balance_allocation_pct" => "Obligatorio cuando `position_sizing_mode=percent_of_equity`. Usa fracciones, no porcentajes enteros: `0.25` significa 25% del capital.",
            "field.risk_per_trade_pct" => "Obligatorio cuando `position_sizing_mode=risk_per_trade`. También se expresa como fracción: `0.01` significa 1% de riesgo por operación.",
            "field.credential_id" => "Referencia una credencial ya guardada en lugar de enviar claves crudas de la exchange inline. Si esto está presente, el backend ignora `api_key`, `secret_key` y `passphrase` inline para el almacenamiento.",
            "field.strategy_id" => "ID opcional de agrupación/referencia de estrategia. Útil cuando el bot pertenece a un flujo de nivel superior o a una entrada de catálogo.",
            "field.org_id" => "Ámbito de organización opcional. El usuario autenticado debe tener al menos acceso de nivel trader en esa organización.",
            "field.leverage" => "Ajuste exclusivo de futuros. Se puede omitir con seguridad para bots spot/on-chain. Combínalo con `margin_type` y, opcionalmente, `position_side`.",
            "field.margin_type" => "Normalmente `cross` o `isolated`. Los clientes de chat aceptan esos valores en minúsculas y los pasan tal cual.",
            "field.position_side" => "Normalmente `both`, `long` o `short`, según las capacidades del bróker y el modo hedge.",
            "field.timeframe" => "Timeframe de kline como `1m`, `5m`, `15m`, `1h`. El valor por defecto del backend es `1m` si se omite del JSON crudo.",
            "field.chain" => "Obligatorio cuando `broker` es `onchain` (y recomendado para `pancakeswap`/`sushiswap`). Valores de ejemplo incluyen `polygon`, `ethereum` o `bsc`.",
            "field.bot_type" => "Modo de ejecución incrustado dentro de `indicator_config`. Omítelo o define `signal` para el motor de estrategia basado en indicadores. Define `grid` para activar el trading en grid.",
            "field.grid_config" => "Obligatorio cuando `indicator_config.bot_type=grid`. Debe incluir límites de precio válidos, número de grid y asignación total de cotización. Consulta la sección 6.",
            "field.ml_config" => "Ajustes opcionales de machine learning. `enabled=true` está restringido a los planes VIP, Fund y Enterprise en el backend. Consulta la sección 7.",
            // Indicator field details
            "ind.sma_weight" => "Peso de señal para la contribución de la media móvil simple.",
            "ind.ema_weight" => "Peso de señal para la contribución de la EMA.",
            "ind.wma_weight" => "Peso de señal para la contribución de la WMA.",
            "ind.hma_weight" => "Peso de señal para la contribución de la HMA.",
            "ind.vwma_weight" => "Peso de señal para la contribución de la VWMA.",
            "ind.macd_weight" => "Peso de señal para la contribución del MACD.",
            "ind.adx_weight" => "Peso de señal para la contribución del ADX.",
            "ind.parabolic_sar_weight" => "Peso de señal para la contribución del Parabolic SAR.",
            "ind.ichimoku_weight" => "Peso de señal para la contribución del Ichimoku.",
            "ind.supertrend_weight" => "Peso de señal para la contribución del Supertrend.",
            "ind.rsi_weight" => "Peso de señal para la contribución del RSI.",
            "ind.stoch_rsi_weight" => "Peso de señal para la contribución del Stoch RSI.",
            "ind.mfi_weight" => "Peso de señal para la contribución del MFI.",
            "ind.cci_weight" => "Peso de señal para la contribución del CCI.",
            "ind.momentum_weight" => "Peso de señal para la contribución del momentum.",
            "ind.roc_weight" => "Peso de señal para la contribución de la tasa de cambio (ROC).",
            "ind.bollinger_weight" => "Peso de señal para la contribución de las Bandas de Bollinger.",
            "ind.atr_weight" => "Peso de señal para la contribución del ATR.",
            "ind.keltner_weight" => "Peso de señal para la contribución del canal de Keltner.",
            "ind.donchian_weight" => "Peso de señal para la contribución del Donchian.",
            "ind.obv_weight" => "Peso de señal para la contribución del OBV.",
            "ind.vwap_weight" => "Peso de señal para la contribución del VWAP.",
            "ind.volume_osc_weight" => "Peso de señal para la contribución del oscilador de volumen.",
            "ind.cmf_weight" => "Peso de señal para la contribución del Chaikin Money Flow.",
            "ind.support_resistance_weight" => "Peso de señal para la contribución de soporte/resistencia.",
            "ind.pivot_points_weight" => "Peso de señal para la contribución de los puntos pivote.",
            "ind.fibonacci_weight" => "Peso de señal para la contribución de Fibonacci.",
            "ind.candles_weight" => "Peso de señal para la contribución de patrones de velas.",
            "ind.ml_weight" => "Peso de señal para la contribución del modelo de ML cuando está activado.",
            "ind.bollinger_stddev" => "Multiplicador de desviación estándar para las Bandas de Bollinger.",
            "ind.macd_periods" => "Tupla de periodos del MACD.",
            "ind.rsi_tuning" => "Valores de ajuste del RSI.",
            "ind.stoch_tuning" => "Valores de ajuste del Stoch RSI.",
            "ind.mfi_tuning" => "Valores de ajuste del Money Flow Index.",
            "ind.cci_tuning" => "Valores de ajuste del CCI.",
            "ind.momentum_roc_adx" => "Longitudes de las ventanas de momentum, ROC y ADX.",
            "ind.adx_trend_threshold" => "Umbral que define una tendencia fuerte de ADX.",
            "ind.supertrend_cfg" => "Configuración del Supertrend.",
            "ind.atr_keltner_donchian" => "Configuración de ATR/Keltner/Donchian.",
            "ind.volume_osc_windows" => "Ventanas del oscilador de volumen.",
            "ind.cmf_sr_windows" => "Ventanas de CMF y de soporte/resistencia.",
            // Grid field details
            "grid.lower_price" => "Fondo del rango de la grid. Debe ser mayor que 0.",
            "grid.upper_price" => "Techo del rango de la grid. Debe ser estrictamente mayor que `lower_price`.",
            "grid.grid_count" => "Número de niveles de la grid. Debe estar entre 2 y 500 (inclusive).",
            "grid.total_quote" => "Total de moneda de cotización asignado a la grid. Debe ser mayor que 0.",
            "grid.spacing" => "Distribución de los niveles de la grid entre `lower_price` y `upper_price`.",
            "grid.stop_lower" => "Si se define, debe estar estrictamente por debajo de `lower_price`. La grid se detiene cuando el precio cae por debajo de él.",
            "grid.stop_upper" => "Si se define, debe estar estrictamente por encima de `upper_price`. La grid se detiene cuando el precio rompe por encima de él.",
            // ML field details
            "ml.enabled" => "Interruptor principal. Definirlo como `true` está restringido a los planes VIP, Fund y Enterprise; de lo contrario, el backend rechaza la llamada de creación.",
            "ml.feature_keys" => "Claves de indicadores que se alimentan al modelo de ML (ej.: `rsi`, `macd`, `adx`, `vwap`). Las columnas externas de la capa de datos usan el prefijo `ext:` (ej.: `ext:funding_z`, `ext:ofi_z`, `ext:user_midato_col_chg`) y cada una debe estar cubierta por una entrada en `feature_specs` — las claves desconocidas o sin cobertura se rechazan en la validación.",
            "ml.feature_specs" => "Especificaciones de la capa de datos que respaldan las claves `ext:`. Cada spec es `{\"kind\": ...}` con kind entre `funding`, `taker_flow`, `open_interest`, `basis`, `liquidations`, `macro` (requiere `dataset`, ej.: `VIXCLS`) o `custom` (requiere `dataset` = el slug de tu subida). El entrenamiento las resuelve del histórico y el engine en vivo resuelve las MISMAS specs en tiempo real — el modelo ve columnas idénticas en ambos momentos. Usa el panel Research Data del dashboard para descubrir columnas y filtrarlas por señal primero.",
            "ml.data_timeframe" => "Timeframe de kline usado para construir el conjunto de datos de entrenamiento, ej.: `1h`. Independiente del `timeframe` en vivo del bot.",
            "ml.data_dir" => "Anulación opcional de ruta para datos de entrenamiento en caché. La mayoría de los usuarios debería omitir esto.",
            "ml.horizon" => "Número de barras futuras que el modelo intenta predecir.",
            "ml.min_samples" => "Número mínimo de muestras de entrenamiento requerido antes de que el modelo produzca señales.",
            "ml.epochs" => "Épocas de entrenamiento. Más = entrenamiento más largo, mayor riesgo de overfitting.",
            "ml.learning_rate" => "Tasa de aprendizaje del optimizador. Valores comunes: `1e-3` a `1e-4`.",
            "ml.batch_size" => "Tamaño del mini-lote usado durante el entrenamiento.",
            "ml.l2_regularization" => "Decaimiento de peso L2. Ayuda a combatir el overfitting.",
            "ml.validation_split" => "Fracción de los datos de entrenamiento reservada para validación, ej.: `0.2`.",
            "ml.early_stop_patience" => "Detiene el entrenamiento tras esta cantidad de épocas sin mejora en la validación.",
            "ml.label_clip" => "Recorta las etiquetas objetivo para limitar la influencia de valores atípicos en el entrenamiento.",
            "ml.prediction_threshold" => "Umbral de confianza que el modelo debe superar antes de que su señal contribuya.",
            "ml.signal_weight" => "Peso aplicado a la señal de ML cuando se dispara (separado de `ml_weight` en `indicator_config`).",
            _ => bot_json_guide_text(Language::EnUs, key),
        },
    }
}

#[derive(PartialEq)]
struct FieldDoc {
    name: &'static str,
    kind: &'static str,
    /// i18n key resolved via `bot_json_guide_text`.
    details: &'static str,
}

#[derive(PartialEq, Clone, Copy)]
enum NoticeKind {
    Info,
    Warning,
    Tip,
}

#[derive(PartialEq, Clone, Copy)]
struct TocEntry {
    anchor: &'static str,
    /// i18n key resolved via `bot_json_guide_text`.
    label: &'static str,
}

const TOC: &[TocEntry] = &[
    TocEntry { anchor: "rules",      label: "toc.rules" },
    TocEntry { anchor: "minimal",    label: "toc.minimal" },
    TocEntry { anchor: "defaults",   label: "toc.defaults" },
    TocEntry { anchor: "advanced",   label: "toc.advanced" },
    TocEntry { anchor: "indicator",  label: "toc.indicator" },
    TocEntry { anchor: "grid",       label: "toc.grid" },
    TocEntry { anchor: "ml",         label: "toc.ml" },
    TocEntry { anchor: "examples",   label: "toc.examples" },
    TocEntry { anchor: "validation", label: "toc.validation" },
    TocEntry { anchor: "quick",      label: "toc.quick" },
    TocEntry { anchor: "workflow",   label: "toc.workflow" },
];

/// Second tuple element is an i18n key resolved via `bot_json_guide_text`.
const BROKER_SLUGS: &[(&str, &str)] = &[
    ("binance",         "broker.binance"),
    ("binance_spot",    "broker.binance_spot"),
    ("binance_futures", "broker.binance_futures"),
    ("coinbase",        "broker.coinbase"),
    ("kraken",          "broker.kraken"),
    ("kucoin",          "broker.kucoin"),
    ("coinex",          "broker.coinex"),
    ("pancakeswap",     "broker.pancakeswap"),
    ("sushiswap",       "broker.sushiswap"),
    ("onchain",         "broker.onchain"),
];

const ADVANCED_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "watchlist",                    kind: "string[]", details: "field.watchlist" },
    FieldDoc { name: "only_best_signal",             kind: "boolean",  details: "field.only_best_signal" },
    FieldDoc { name: "simulation_mode",              kind: "boolean",  details: "field.simulation_mode" },
    FieldDoc { name: "is_minimal",                   kind: "boolean",  details: "field.is_minimal" },
    FieldDoc { name: "position_sizing_mode",         kind: "fixed_quantity | percent_of_equity | risk_per_trade", details: "field.position_sizing_mode" },
    FieldDoc { name: "balance_allocation_pct",       kind: "decimal (0, 1]", details: "field.balance_allocation_pct" },
    FieldDoc { name: "risk_per_trade_pct",           kind: "decimal (0, 1]", details: "field.risk_per_trade_pct" },
    FieldDoc { name: "credential_id",                kind: "UUID string", details: "field.credential_id" },
    FieldDoc { name: "strategy_id",                  kind: "UUID string", details: "field.strategy_id" },
    FieldDoc { name: "org_id",                       kind: "UUID string", details: "field.org_id" },
    FieldDoc { name: "leverage",                     kind: "integer",  details: "field.leverage" },
    FieldDoc { name: "margin_type",                  kind: "string",   details: "field.margin_type" },
    FieldDoc { name: "position_side",                kind: "string",   details: "field.position_side" },
    FieldDoc { name: "timeframe",                    kind: "string",   details: "field.timeframe" },
    FieldDoc { name: "chain",                        kind: "string",   details: "field.chain" },
    FieldDoc { name: "indicator_config.bot_type",    kind: "signal | grid", details: "field.bot_type" },
    FieldDoc { name: "indicator_config.grid_config", kind: "object",   details: "field.grid_config" },
    FieldDoc { name: "indicator_config.ml_config",   kind: "object",   details: "field.ml_config" },
];

const INDICATOR_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "sma_weight",                kind: "decimal", details: "ind.sma_weight" },
    FieldDoc { name: "ema_weight",                kind: "decimal", details: "ind.ema_weight" },
    FieldDoc { name: "wma_weight",                kind: "decimal", details: "ind.wma_weight" },
    FieldDoc { name: "hma_weight",                kind: "decimal", details: "ind.hma_weight" },
    FieldDoc { name: "vwma_weight",               kind: "decimal", details: "ind.vwma_weight" },
    FieldDoc { name: "macd_weight",               kind: "decimal", details: "ind.macd_weight" },
    FieldDoc { name: "adx_weight",                kind: "decimal", details: "ind.adx_weight" },
    FieldDoc { name: "parabolic_sar_weight",      kind: "decimal", details: "ind.parabolic_sar_weight" },
    FieldDoc { name: "ichimoku_weight",           kind: "decimal", details: "ind.ichimoku_weight" },
    FieldDoc { name: "supertrend_weight",         kind: "decimal", details: "ind.supertrend_weight" },
    FieldDoc { name: "rsi_weight",                kind: "decimal", details: "ind.rsi_weight" },
    FieldDoc { name: "stoch_rsi_weight",          kind: "decimal", details: "ind.stoch_rsi_weight" },
    FieldDoc { name: "mfi_weight",                kind: "decimal", details: "ind.mfi_weight" },
    FieldDoc { name: "cci_weight",                kind: "decimal", details: "ind.cci_weight" },
    FieldDoc { name: "momentum_weight",           kind: "decimal", details: "ind.momentum_weight" },
    FieldDoc { name: "roc_weight",                kind: "decimal", details: "ind.roc_weight" },
    FieldDoc { name: "bollinger_weight",          kind: "decimal", details: "ind.bollinger_weight" },
    FieldDoc { name: "atr_weight",                kind: "decimal", details: "ind.atr_weight" },
    FieldDoc { name: "keltner_weight",            kind: "decimal", details: "ind.keltner_weight" },
    FieldDoc { name: "donchian_weight",           kind: "decimal", details: "ind.donchian_weight" },
    FieldDoc { name: "obv_weight",                kind: "decimal", details: "ind.obv_weight" },
    FieldDoc { name: "vwap_weight",               kind: "decimal", details: "ind.vwap_weight" },
    FieldDoc { name: "volume_osc_weight",         kind: "decimal", details: "ind.volume_osc_weight" },
    FieldDoc { name: "cmf_weight",                kind: "decimal", details: "ind.cmf_weight" },
    FieldDoc { name: "support_resistance_weight", kind: "decimal", details: "ind.support_resistance_weight" },
    FieldDoc { name: "pivot_points_weight",       kind: "decimal", details: "ind.pivot_points_weight" },
    FieldDoc { name: "fibonacci_weight",          kind: "decimal", details: "ind.fibonacci_weight" },
    FieldDoc { name: "candles_weight",            kind: "decimal", details: "ind.candles_weight" },
    FieldDoc { name: "ml_weight",                 kind: "decimal", details: "ind.ml_weight" },
    FieldDoc { name: "bollinger_stddev",          kind: "number",  details: "ind.bollinger_stddev" },
    FieldDoc { name: "macd_fast / macd_slow / macd_signal", kind: "integer", details: "ind.macd_periods" },
    FieldDoc { name: "rsi_period / rsi_overbought / rsi_oversold",     kind: "integer / decimal", details: "ind.rsi_tuning" },
    FieldDoc { name: "stoch_rsi_period / stoch_overbought / stoch_oversold", kind: "integer / decimal", details: "ind.stoch_tuning" },
    FieldDoc { name: "mfi_period / mfi_overbought / mfi_oversold",     kind: "integer / decimal", details: "ind.mfi_tuning" },
    FieldDoc { name: "cci_period / cci_overbought / cci_oversold",     kind: "integer / decimal", details: "ind.cci_tuning" },
    FieldDoc { name: "momentum_period / roc_period / adx_period",      kind: "integer", details: "ind.momentum_roc_adx" },
    FieldDoc { name: "adx_trend_threshold",       kind: "decimal", details: "ind.adx_trend_threshold" },
    FieldDoc { name: "supertrend_period / supertrend_multiplier",      kind: "integer / decimal", details: "ind.supertrend_cfg" },
    FieldDoc { name: "atr_period / keltner_multiplier / donchian_period", kind: "integer / decimal", details: "ind.atr_keltner_donchian" },
    FieldDoc { name: "volume_osc_short / volume_osc_long",             kind: "integer", details: "ind.volume_osc_windows" },
    FieldDoc { name: "cmf_period / support_resistance_lookback",       kind: "integer", details: "ind.cmf_sr_windows" },
];

const GRID_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "lower_price", kind: "decimal", details: "grid.lower_price" },
    FieldDoc { name: "upper_price", kind: "decimal", details: "grid.upper_price" },
    FieldDoc { name: "grid_count",  kind: "integer", details: "grid.grid_count" },
    FieldDoc { name: "total_quote", kind: "decimal", details: "grid.total_quote" },
    FieldDoc { name: "spacing",     kind: "arithmetic | geometric", details: "grid.spacing" },
    FieldDoc { name: "stop_lower",  kind: "decimal (optional)", details: "grid.stop_lower" },
    FieldDoc { name: "stop_upper",  kind: "decimal (optional)", details: "grid.stop_upper" },
];

const ML_FIELDS: &[FieldDoc] = &[
    FieldDoc { name: "enabled",            kind: "boolean", details: "ml.enabled" },
    FieldDoc { name: "feature_keys",       kind: "string[]", details: "ml.feature_keys" },
    FieldDoc { name: "feature_specs",      kind: "object[] (optional)", details: "ml.feature_specs" },
    FieldDoc { name: "data_timeframe",     kind: "string (optional)", details: "ml.data_timeframe" },
    FieldDoc { name: "data_dir",           kind: "string (optional)", details: "ml.data_dir" },
    FieldDoc { name: "horizon",            kind: "integer (optional)", details: "ml.horizon" },
    FieldDoc { name: "min_samples",        kind: "integer (optional)", details: "ml.min_samples" },
    FieldDoc { name: "epochs",             kind: "integer (optional)", details: "ml.epochs" },
    FieldDoc { name: "learning_rate",      kind: "number (optional)",  details: "ml.learning_rate" },
    FieldDoc { name: "batch_size",         kind: "integer (optional)", details: "ml.batch_size" },
    FieldDoc { name: "l2_regularization",  kind: "number (optional)",  details: "ml.l2_regularization" },
    FieldDoc { name: "validation_split",   kind: "number (optional)",  details: "ml.validation_split" },
    FieldDoc { name: "early_stop_patience",kind: "integer (optional)", details: "ml.early_stop_patience" },
    FieldDoc { name: "label_clip",         kind: "number (optional)",  details: "ml.label_clip" },
    FieldDoc { name: "prediction_threshold", kind: "decimal (optional)", details: "ml.prediction_threshold" },
    FieldDoc { name: "signal_weight",      kind: "decimal (optional)", details: "ml.signal_weight" },
];

const MINIMAL_JSON: &str = r#"{
  "name": "btc-sim",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.01
}"#;

const FUTURES_JSON: &str = r#"{
  "name": "btc-futures-live",
  "broker": "binance_futures",
  "symbol": "BTCUSDT",
  "quantity": 0.01,
  "simulation_mode": false,
  "is_minimal": false,
  "timeframe": "15m",
  "leverage": 5,
  "margin_type": "cross",
  "position_side": "both",
  "credential_id": "11111111-2222-3333-4444-555555555555",
  "sensitivity_buy": 1.0,
  "sensitivity_sell": 1.0,
  "threshold": 0.95,
  "stop_loss_partial": 0.05,
  "stop_loss_lower_half_average": 0.05,
  "stop_loss_last": 0.05,
  "stop_loss_trailing_start": 0.02,
  "stop_loss_trailing_end": 0.01,
  "take_profit_partial": 0.1,
  "take_profit_lower_half_average": 0.15,
  "take_profit_last": 0.2,
  "take_profit_trailing_start": 0.05,
  "take_profit_trailing_end": 0.03
}"#;

const WATCHLIST_JSON: &str = r#"{
  "name": "majors-scanner",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.005,
  "only_best_signal": true,
  "watchlist": ["BTCUSDT", "ETHUSDT", "SOLUSDT", "BNBUSDT"],
  "timeframe": "5m",
  "indicator_config": {
    "rsi_period": 14,
    "rsi_overbought": 70,
    "rsi_oversold": 30,
    "macd_fast": 12,
    "macd_slow": 26,
    "macd_signal": 9,
    "vwap_weight": 0.4,
    "pivot_points_weight": 0.2
  }
}"#;

const GRID_JSON: &str = r#"{
  "name": "eth-grid",
  "broker": "binance_spot",
  "symbol": "ETHUSDT",
  "quantity": 0.01,
  "simulation_mode": true,
  "indicator_config": {
    "bot_type": "grid",
    "grid_config": {
      "lower_price": 2800,
      "upper_price": 3600,
      "grid_count": 12,
      "total_quote": 1500,
      "spacing": "arithmetic",
      "stop_lower": 2600,
      "stop_upper": 3800
    }
  }
}"#;

const ONCHAIN_JSON: &str = r#"{
  "name": "polygon-usdc",
  "broker": "onchain",
  "chain": "polygon",
  "symbol": "WETH/USDC",
  "quantity": 100,
  "simulation_mode": true
}"#;

const ML_JSON: &str = r#"{
  "name": "ml-major-trend",
  "broker": "binance_spot",
  "symbol": "BTCUSDT",
  "quantity": 0.01,
  "indicator_config": {
    "ml_weight": 1.0,
    "ml_config": {
      "enabled": true,
      "model_type": "mlp",
      "hidden_layers": [16, 8],
      "activation": "relu",
      "feature_keys": ["rsi", "macd_hist", "adx", "vwap", "ema_short", "ema_long", "atr", "momentum", "ext:funding_z"],
      "feature_specs": [{ "kind": "funding" }],
      "data_timeframe": "1h",
      "horizon": 6,
      "epochs": 200,
      "batch_size": 64,
      "learning_rate": 0.005,
      "l2_regularization": 0.0001,
      "validation_split": 0.2,
      "early_stop_patience": 15,
      "walk_forward_folds": 4,
      "feature_importance": true,
      "prediction_threshold": 0.002,
      "signal_weight": 1.0
    }
  }
}"#;

#[cfg(target_arch = "wasm32")]
fn copy_to_clipboard(text: String) {
    use wasm_bindgen_futures::{spawn_local, JsFuture};
    spawn_local(async move {
        if let Some(window) = web_sys::window() {
            let promise = window.navigator().clipboard().write_text(&text);
            let _ = JsFuture::from(promise).await;
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn copy_to_clipboard(_text: String) {}

#[component]
pub fn BotJsonGuidePage(lang: Language) -> Element {
    let language = lang;
    let seo_content = bot_json_guide_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    rsx! {
        // Page-scoped CSS for things inline styles can't express well.
        style { {PAGE_CSS} }

        // The `main` landmark is owned by AppShell (app.rs), which renders it once
        // around the router Outlet and uses it as the skip-link target. A second
        // `main` here would nest the element (invalid HTML) and give the document
        // two `main` landmarks. This keeps the layout, drops the duplicate role.
        div { class: "bjg-shell",
            // ---------- Hero ----------
            header { class: "bjg-hero",
                div { class: "bjg-eyebrow", { bot_json_guide_text(language, "hero.eyebrow") } }
                h1 { class: "bjg-title", { bot_json_guide_text(language, "hero.title") } }
                p { class: "bjg-lede",
                    { bot_json_guide_text(language, "hero.lede_before") }, code { "/bots create" }, { bot_json_guide_text(language, "hero.lede_after") }
                }
                div { class: "bjg-hero-meta",
                    span { class: "bjg-chip", { bot_json_guide_text(language, "chip.web") } }
                    span { class: "bjg-chip", { bot_json_guide_text(language, "chip.rest") } }
                    span { class: "bjg-chip", { bot_json_guide_text(language, "chip.telegram") } }
                    span { class: "bjg-chip", { bot_json_guide_text(language, "chip.discord") } }
                }
            }

            // ---------- Two-column layout ----------
            div { class: "bjg-layout",
                aside { class: "bjg-toc",
                    div { class: "bjg-toc-title", { bot_json_guide_text(language, "toc.title") } }
                    nav {
                        for entry in TOC.iter() {
                            a { class: "bjg-toc-link", href: "#{entry.anchor}", { bot_json_guide_text(language, entry.label) } }
                        }
                    }
                    div { class: "bjg-toc-foot",
                        { bot_json_guide_text(language, "toc.foot") }
                    }
                }

                article { class: "bjg-content",
                    NoticeCard {
                        kind: NoticeKind::Info,
                        title: bot_json_guide_text(language, "notice.where.title"),
                        body: bot_json_guide_text(language, "notice.where.body"),
                    }

                    // 1. Rules
                    Section {
                        anchor: "rules",
                        index: "1",
                        title: bot_json_guide_text(language, "sec.rules.title"),
                        DocList {
                            items: vec![
                                bot_json_guide_text(language, "rules.item1"),
                                bot_json_guide_text(language, "rules.item2"),
                                bot_json_guide_text(language, "rules.item3"),
                                bot_json_guide_text(language, "rules.item4"),
                                bot_json_guide_text(language, "rules.item5"),
                                bot_json_guide_text(language, "rules.item6"),
                            ]
                        }
                    }

                    // 2. Minimal payload
                    Section {
                        anchor: "minimal",
                        index: "2",
                        title: bot_json_guide_text(language, "sec.minimal.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "minimal.prose") }
                        }
                        JsonBlock { code: MINIMAL_JSON, label: bot_json_guide_text(language, "minimal.label") }
                    }

                    // 3. Defaults
                    Section {
                        anchor: "defaults",
                        index: "3",
                        title: bot_json_guide_text(language, "sec.defaults.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "defaults.prose") }
                        }
                        DefaultTable {}
                        NoticeCard {
                            kind: NoticeKind::Warning,
                            title: bot_json_guide_text(language, "defaults.notice.title"),
                            body: bot_json_guide_text(language, "defaults.notice.body"),
                        }
                    }

                    // 4. Advanced fields
                    Section {
                        anchor: "advanced",
                        index: "4",
                        title: bot_json_guide_text(language, "sec.advanced.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "advanced.prose") }
                        }
                        FieldTable { fields: ADVANCED_FIELDS, lang: language }
                    }

                    // 5. Indicator config
                    Section {
                        anchor: "indicator",
                        index: "5",
                        title: bot_json_guide_text(language, "sec.indicator.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "indicator.prose") }
                        }
                        FieldTable { fields: INDICATOR_FIELDS, lang: language }
                        NoticeCard {
                            kind: NoticeKind::Tip,
                            title: bot_json_guide_text(language, "indicator.notice.title"),
                            body: bot_json_guide_text(language, "indicator.notice.body"),
                        }
                    }

                    // 6. Grid config
                    Section {
                        anchor: "grid",
                        index: "6",
                        title: bot_json_guide_text(language, "sec.grid.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "grid.prose") }
                        }
                        FieldTable { fields: GRID_FIELDS, lang: language }
                    }

                    // 7. ML config
                    Section {
                        anchor: "ml",
                        index: "7",
                        title: bot_json_guide_text(language, "sec.ml.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "ml.prose") }
                        }
                        FieldTable { fields: ML_FIELDS, lang: language }
                    }

                    // 8. Examples
                    Section {
                        anchor: "examples",
                        index: "8",
                        title: bot_json_guide_text(language, "sec.examples.title"),
                        ExampleCard {
                            title: bot_json_guide_text(language, "ex.futures.title"),
                            body: bot_json_guide_text(language, "ex.futures.body"),
                            code: FUTURES_JSON,
                        }
                        ExampleCard {
                            title: bot_json_guide_text(language, "ex.watchlist.title"),
                            body: bot_json_guide_text(language, "ex.watchlist.body"),
                            code: WATCHLIST_JSON,
                        }
                        ExampleCard {
                            title: bot_json_guide_text(language, "ex.grid.title"),
                            body: bot_json_guide_text(language, "ex.grid.body"),
                            code: GRID_JSON,
                        }
                        ExampleCard {
                            title: bot_json_guide_text(language, "ex.onchain.title"),
                            body: bot_json_guide_text(language, "ex.onchain.body"),
                            code: ONCHAIN_JSON,
                        }
                        ExampleCard {
                            title: bot_json_guide_text(language, "ex.ml.title"),
                            body: bot_json_guide_text(language, "ex.ml.body"),
                            code: ML_JSON,
                        }
                    }

                    // 9. Validation rules
                    Section {
                        anchor: "validation",
                        index: "9",
                        title: bot_json_guide_text(language, "sec.validation.title"),
                        h3 { class: "bjg-h3", { bot_json_guide_text(language, "validation.brokers.title") } }
                        BrokerList { lang: language }
                        h3 { class: "bjg-h3", style: "margin-top: 1.5rem;", { bot_json_guide_text(language, "validation.checks.title") } }
                        DocList {
                            items: vec![
                                bot_json_guide_text(language, "validation.check1"),
                                bot_json_guide_text(language, "validation.check2"),
                                bot_json_guide_text(language, "validation.check3"),
                                bot_json_guide_text(language, "validation.check4"),
                                bot_json_guide_text(language, "validation.check5"),
                                bot_json_guide_text(language, "validation.check6"),
                                bot_json_guide_text(language, "validation.check7"),
                                bot_json_guide_text(language, "validation.check8"),
                                bot_json_guide_text(language, "validation.check9"),
                            ]
                        }
                    }

                    // 10. Raw vs quick-create
                    Section {
                        anchor: "quick",
                        index: "10",
                        title: bot_json_guide_text(language, "sec.quick.title"),
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "quick.prose1") }
                        }
                        JsonBlock {
                            code: "/bots create mybot binance_futures BTCUSDT 0.01 timeframe=5m leverage=10 margin_type=isolated",
                            label: bot_json_guide_text(language, "quick.label"),
                        }
                        p { class: "bjg-prose",
                            { bot_json_guide_text(language, "quick.prose2") }
                        }
                    }

                    // 11. Workflow
                    Section {
                        anchor: "workflow",
                        index: "11",
                        title: bot_json_guide_text(language, "sec.workflow.title"),
                        DocList {
                            items: vec![
                                bot_json_guide_text(language, "workflow.item1"),
                                bot_json_guide_text(language, "workflow.item2"),
                                bot_json_guide_text(language, "workflow.item3"),
                                bot_json_guide_text(language, "workflow.item4"),
                                bot_json_guide_text(language, "workflow.item5"),
                            ]
                        }
                    }
                }
            }
        }
    }
}

// ----------------- Helper components -----------------

#[component]
fn Section(anchor: &'static str, index: &'static str, title: &'static str, children: Element) -> Element {
    rsx! {
        section { class: "bjg-section", id: "{anchor}",
            div { class: "bjg-section-head",
                span { class: "bjg-section-index", "{index}" }
                h2 { class: "bjg-section-title", "{title}" }
            }
            div { class: "bjg-section-body", {children} }
        }
    }
}

#[component]
fn NoticeCard(kind: NoticeKind, title: &'static str, body: &'static str) -> Element {
    let class = match kind {
        NoticeKind::Info    => "bjg-notice bjg-notice--info",
        NoticeKind::Warning => "bjg-notice bjg-notice--warn",
        NoticeKind::Tip     => "bjg-notice bjg-notice--tip",
    };
    let icon = match kind {
        NoticeKind::Info    => "i",
        NoticeKind::Warning => "!",
        NoticeKind::Tip     => "★",
    };
    rsx! {
        div { class: "{class}",
            span { class: "bjg-notice-icon", "{icon}" }
            div { class: "bjg-notice-body",
                h3 { class: "bjg-notice-title", "{title}" }
                p { class: "bjg-notice-text", "{body}" }
            }
        }
    }
}

#[component]
fn DocList(items: Vec<&'static str>) -> Element {
    rsx! {
        ul { class: "bjg-list",
            for item in items {
                li { class: "bjg-list-item", "{item}" }
            }
        }
    }
}

#[component]
fn JsonBlock(code: &'static str, label: Option<&'static str>) -> Element {
    let label_text = label.unwrap_or("JSON");
    let code_owned = code.to_string();
    rsx! {
        div { class: "bjg-code",
            div { class: "bjg-code-bar",
                span { class: "bjg-code-label", "{label_text}" }
                button {
                    class: "bjg-copy-btn",
                    r#type: "button",
                    onclick: move |_| copy_to_clipboard(code_owned.clone()),
                    "Copy"
                }
            }
            pre { class: "bjg-pre",
                code { "{code}" }
            }
        }
    }
}

#[component]
fn ExampleCard(title: &'static str, body: &'static str, code: &'static str) -> Element {
    rsx! {
        div { class: "bjg-example",
            h3 { class: "bjg-example-title", "{title}" }
            p { class: "bjg-example-body", "{body}" }
            JsonBlock { code, label: Some(title) }
        }
    }
}

#[component]
fn FieldTable(fields: &'static [FieldDoc], lang: Language) -> Element {
    rsx! {
        div { class: "bjg-fields",
            for field in fields {
                div { class: "bjg-field",
                    div { class: "bjg-field-head",
                        code { class: "bjg-field-name", "{field.name}" }
                        span { class: "bjg-field-kind", "{field.kind}" }
                    }
                    p { class: "bjg-field-detail", { bot_json_guide_text(lang, field.details) } }
                }
            }
        }
    }
}

#[component]
fn BrokerList(lang: Language) -> Element {
    rsx! {
        div { class: "bjg-fields",
            for (slug, note) in BROKER_SLUGS.iter() {
                div { class: "bjg-field",
                    div { class: "bjg-field-head",
                        code { class: "bjg-field-name", "{slug}" }
                    }
                    p { class: "bjg-field-detail", { bot_json_guide_text(lang, note) } }
                }
            }
        }
    }
}

#[component]
fn DefaultTable() -> Element {
    let defaults = vec![
        ("is_minimal", "true"),
        ("simulation_mode", "true"),
        ("only_best_signal", "false"),
        ("sensitivity_buy", "1.0"),
        ("sensitivity_sell", "1.0"),
        ("threshold", "0.95"),
        ("position_sizing_mode", "fixed_quantity"),
        ("stop_loss_partial", "0.05"),
        ("stop_loss_lower_half_average", "0.05"),
        ("stop_loss_last", "0.05"),
        ("stop_loss_trailing_start", "0.02"),
        ("stop_loss_trailing_end", "0.01"),
        ("take_profit_partial", "0.10"),
        ("take_profit_lower_half_average", "0.15"),
        ("take_profit_last", "0.20"),
        ("take_profit_trailing_start", "0.05"),
        ("take_profit_trailing_end", "0.03"),
        ("ema_short_period", "200"),
        ("ema_long_period", "1000"),
        ("bollinger_period", "250"),
        ("signal_period", "9"),
        ("tenkan_period", "9"),
        ("kijun_period", "26"),
        ("senkou_span_b_period", "52"),
        ("chikou_span_period", "26"),
        ("ema_exponent", "1.0"),
        ("bollinger_exponent", "1.15"),
        ("macd_exponent", "1.25"),
        ("rsi_exponent", "1.15"),
        ("vwap_exponent", "3"),
        ("ichimoku_exponent", "1.5"),
        ("selling_exponent", "2.5"),
        ("timeframe", "1m"),
        ("profit", "0"),
        ("total_trades", "0"),
        ("winning_trades", "0"),
        ("is_active", "true on create"),
    ];

    rsx! {
        div { class: "bjg-defaults",
            for (name, value) in defaults {
                div { class: "bjg-default",
                    div { class: "bjg-default-name", "{name}" }
                    div { class: "bjg-default-value", "{value}" }
                }
            }
        }
    }
}

// ----------------- Page CSS -----------------

const PAGE_CSS: &str = r#"
.bjg-shell {
    max-width: 1200px;
    margin: 0 auto;
    padding: 2rem 1.25rem 4rem;
    color: var(--text-primary, #edf3f8);
}

/* Hero */
.bjg-hero { margin-bottom: 1.75rem; }
.bjg-eyebrow {
    display: inline-block;
    padding: 0.28rem 0.7rem;
    border: 1px solid rgba(0, 178, 252, 0.315);
    color: #a6e1ff;
    border-radius: 999px;
    font-size: 0.72rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-weight: 600;
}
.bjg-title {
    margin: 0.6rem 0 0.5rem;
    font-size: clamp(1.6rem, 3.2vw, 2.15rem);
    line-height: 1.2;
    background: linear-gradient(90deg, #ffffff 0%, #a6e1ff 100%);
    -webkit-background-clip: text;
    background-clip: text;
    -webkit-text-fill-color: transparent;
}
.bjg-lede {
    margin: 0;
    color: var(--text-muted, #8a98a8);
    max-width: 72ch;
    line-height: 1.65;
    font-size: 1rem;
}
.bjg-hero-meta { margin-top: 0.9rem; display: flex; gap: 0.4rem; flex-wrap: wrap; }
.bjg-chip {
    padding: 0.2rem 0.6rem;
    border-radius: 999px;
    background: rgba(148,163,184,0.10);
    border: 1px solid rgba(148,163,184,0.25);
    color: var(--text-muted, #8a98a8);
    font-size: 0.72rem;
}

/* Two-column layout */
.bjg-layout {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 2rem;
    align-items: start;
}
.bjg-toc {
    position: sticky;
    top: 5rem;
    padding: 1rem;
    border: 1px solid rgba(148,163,184,0.18);
    border-radius: 14px;
    background: rgba(15,23,42,0.55);
    max-height: calc(100vh - 6rem);
    overflow-y: auto;
}
.bjg-toc-title {
    font-size: 0.7rem;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--text-muted, #8a98a8);
    margin-bottom: 0.6rem;
}
.bjg-toc nav { display: flex; flex-direction: column; gap: 0.15rem; }
.bjg-toc-link {
    display: block;
    padding: 0.42rem 0.6rem;
    border-radius: 8px;
    color: var(--text-secondary, #c8d2dc);
    text-decoration: none;
    font-size: 0.86rem;
    border-left: 2px solid transparent;
    transition: background 0.15s ease, color 0.15s ease, border-color 0.15s ease;
}
.bjg-toc-link:hover {
    background: rgba(0, 178, 252, 0.056);
    color: #a6e1ff;
    border-left-color: #00b2fc;
}
.bjg-toc-foot {
    margin-top: 0.9rem;
    padding-top: 0.7rem;
    border-top: 1px solid rgba(148,163,184,0.15);
    font-size: 0.72rem;
    color: var(--text-muted, #8a98a8);
    line-height: 1.5;
}

@media (max-width: 880px) {
    .bjg-layout { grid-template-columns: 1fr; }
    .bjg-toc {
        position: static;
        max-height: none;
    }
}

/* Sections */
.bjg-section {
    margin-top: 2rem;
    scroll-margin-top: 5.5rem;
}
.bjg-section:first-of-type { margin-top: 1.25rem; }
.bjg-section-head {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    margin-bottom: 0.85rem;
    padding-bottom: 0.6rem;
    border-bottom: 1px solid rgba(148,163,184,0.12);
}
.bjg-section-index {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.85rem;
    height: 1.85rem;
    border-radius: 8px;
    background: linear-gradient(135deg, rgba(0, 178, 252, 0.126), rgba(0, 178, 252, 0.042));
    border: 1px solid rgba(0, 178, 252, 0.245);
    color: #a6e1ff;
    font-weight: 700;
    font-size: 0.85rem;
    flex-shrink: 0;
}
.bjg-section-title {
    margin: 0;
    font-size: 1.25rem;
    line-height: 1.3;
}
.bjg-h3 {
    margin: 0 0 0.7rem;
    font-size: 1rem;
    color: var(--text-primary, #edf3f8);
}
.bjg-prose {
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.65;
    margin: 0 0 0.85rem;
}

/* Lists */
.bjg-list {
    margin: 0;
    padding-left: 1.25rem;
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.7;
}
.bjg-list-item { margin-bottom: 0.45rem; }

/* Notice cards */
.bjg-notice {
    display: flex;
    gap: 0.85rem;
    align-items: flex-start;
    padding: 1rem 1.1rem;
    border-radius: 12px;
    margin: 1rem 0 0.25rem;
    border: 1px solid;
}
.bjg-notice--info { background: rgba(0, 178, 252, 0.056);  border-color: rgba(0, 178, 252, 0.224);  color: #a6e1ff; }
.bjg-notice--warn { background: rgba(252,165,80,0.08); border-color: rgba(252,165,80,0.32); color: #fcd49a; }
.bjg-notice--tip  { background: rgba(96,165,250,0.08); border-color: rgba(96,165,250,0.32); color: #bfdbfe; }
.bjg-notice-icon {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.6rem;
    height: 1.6rem;
    border-radius: 50%;
    border: 1px solid currentColor;
    font-weight: 700;
    font-size: 0.85rem;
    flex-shrink: 0;
    line-height: 1;
}
.bjg-notice-body { flex: 1; min-width: 0; }
.bjg-notice-title { margin: 0 0 0.25rem; font-size: 0.95rem; font-weight: 600; }
.bjg-notice-text  { margin: 0; color: var(--text-secondary, #c8d2dc); line-height: 1.6; font-size: 0.92rem; }

/* Code blocks */
.bjg-code {
    margin: 0.5rem 0 1rem;
    border-radius: 12px;
    border: 1px solid rgba(148,163,184,0.18);
    background: rgba(2,6,23,0.95);
    overflow: hidden;
}
.bjg-code-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0.5rem 0.85rem;
    background: rgba(15,23,42,0.7);
    border-bottom: 1px solid rgba(148,163,184,0.12);
}
.bjg-code-label {
    font-size: 0.72rem;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted, #8a98a8);
}
.bjg-copy-btn {
    appearance: none;
    cursor: pointer;
    padding: 0.25rem 0.7rem;
    border-radius: 6px;
    background: rgba(0, 178, 252, 0.098);
    color: #a6e1ff;
    border: 1px solid rgba(0, 178, 252, 0.245);
    font-size: 0.74rem;
    font-weight: 600;
    transition: background 0.15s ease;
}
.bjg-copy-btn:hover { background: rgba(0, 178, 252, 0.168); }
.bjg-pre {
    margin: 0;
    padding: 1rem 1.1rem;
    color: #d8f5e9;
    font-family: 'JetBrains Mono', 'Fira Code', ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
    font-size: 0.85rem;
    line-height: 1.6;
    overflow-x: auto;
    white-space: pre;
}

/* Example cards */
.bjg-example {
    margin-top: 1rem;
    padding: 1rem 1.1rem;
    border-radius: 14px;
    border: 1px solid rgba(148,163,184,0.18);
    background: rgba(15,23,42,0.55);
}
.bjg-example-title { margin: 0 0 0.3rem; font-size: 1rem; }
.bjg-example-body  { margin: 0 0 0.7rem; color: var(--text-muted, #8a98a8); line-height: 1.6; }

/* Field tables (responsive 2-col on wide screens) */
.bjg-fields {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(330px, 1fr));
    gap: 0.7rem;
}
.bjg-field {
    padding: 0.85rem 0.95rem;
    border-radius: 10px;
    border: 1px solid rgba(148,163,184,0.16);
    background: rgba(255,255,255,0.018);
    transition: border-color 0.15s ease, background 0.15s ease;
}
.bjg-field:hover {
    border-color: rgba(0, 178, 252, 0.245);
    background: rgba(0, 178, 252, 0.028);
}
.bjg-field-head {
    display: flex;
    gap: 0.6rem;
    align-items: baseline;
    flex-wrap: wrap;
    margin-bottom: 0.35rem;
}
.bjg-field-name {
    color: #a6e1ff;
    font-size: 0.9rem;
    font-family: 'JetBrains Mono', ui-monospace, monospace;
}
.bjg-field-kind {
    color: var(--text-muted, #8a98a8);
    font-size: 0.74rem;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    background: rgba(148,163,184,0.10);
    border: 1px solid rgba(148,163,184,0.18);
    font-family: 'JetBrains Mono', ui-monospace, monospace;
}
.bjg-field-detail {
    margin: 0;
    color: var(--text-secondary, #c8d2dc);
    line-height: 1.6;
    font-size: 0.9rem;
}

/* Defaults grid */
.bjg-defaults {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 0.55rem;
}
.bjg-default {
    padding: 0.7rem 0.85rem;
    border-radius: 10px;
    border: 1px solid rgba(148,163,184,0.16);
    background: rgba(255,255,255,0.018);
}
.bjg-default-name {
    color: #a6e1ff;
    font-family: 'JetBrains Mono', ui-monospace, monospace;
    font-size: 0.84rem;
}
.bjg-default-value {
    margin-top: 0.18rem;
    color: var(--text-secondary, #c8d2dc);
    font-family: 'JetBrains Mono', ui-monospace, monospace;
    font-size: 0.86rem;
}
"#;
