#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
//! Programmatic landing pages for asset / venue / competitor search intent.
//!
//! Three page families, all driven by the tables in this file so the router, the
//! prerender list, the sitemap and the visible internal links can never drift:
//!
//!   * `/{lang}/trade/{asset}`            — "Trade SOL"
//!   * `/{lang}/trade-on/{venue}`         — "Trade on OKX"
//!   * `/{lang}/trade/{asset}/{venue}`    — "Trade SOL on OKX"
//!   * `/{lang}/compare/{competitor}`     — "EpochalQuant vs 3Commas"
//!
//! The design constraint that shapes everything here: a page whose only variable
//! content is a find-and-replace of two proper nouns is a doorway page, and
//! Google treats a few hundred of them as a spam signal rather than a hundred
//! ranking opportunities. So every page carries facts that are *actually
//! different* from its siblings — ticker, network, launch year, asset class,
//! quote pairs, and per-venue credential/market/sizing detail sourced from the
//! broker adapters we really ship (`EpochalQuant_Bot/src/brokers/traits.rs`,
//! `pages/broker_api_guide.rs`). The shared chrome is the minority of each page.
//!
//! Asset slugs are frozen: they are already live URLs. New assets follow the
//! same coin-name convention. The *ticker* is what carries the search intent
//! ("trade SOL"), so it leads every title, H1 and description — but it is
//! carried in the data table, never derived from the slug. Deriving it is how
//! the previous revision shipped "Trade Xrp on Binance" to 72 live pages.

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::{
    app::Route,
    i18n::Language,
    seo::{apply_seo, comparison_seo, compare_hub_seo, trade_asset_seo, trade_hub_seo, trade_seo, trade_venue_seo},
};

// ---------------------------------------------------------------------------
// Copy
// ---------------------------------------------------------------------------
//
// Kept local to this module (same pattern as `pages/freebies.rs`) rather than in
// the global `i18n` table: these strings are only ever read from here, and the
// global table is already ~3k lines.
//
// Placeholders are `{asset}` (full name), `{symbol}` (ticker), `{venue}` and
// `{pair}`, substituted through `fill()`.

fn sl(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => sl_en(key),
        Language::PtBr => sl_pt(key),
        Language::Es => sl_es(key),
    }
}

fn sl_en(key: &'static str) -> &'static str {
    match key {
        "badge.asset" => "Automated crypto trading",
        "badge.venue" => "Exchange automation",
        "badge.hub" => "Markets & exchanges",

        "asset.h1" => "Trade {symbol} with automated strategies",
        "asset.lede" => "Build, backtest, paper trade and automate a {asset} ({symbol}) strategy from one risk-aware workspace — on whichever exchange account you already use.",
        "asset.facts" => "{symbol} at a glance",
        "asset.where.title" => "Where you can automate {symbol}",
        "asset.where.body" => "EpochalQuant connects to these venues through their public trading API. Pick one to see the exact credentials, market type and order-sizing rules that apply.",
        "asset.class.title" => "What kind of market {symbol} is",

        "venue.h1" => "Trade on {venue} with EpochalQuant",
        "venue.lede" => "Connect your {venue} account with a trade-only API key and run backtested, paper-tested strategies against it — without moving a single coin off the exchange.",
        "venue.facts" => "Connecting {venue}",
        "venue.what.title" => "What EpochalQuant does on {venue}",
        "venue.what.body" => "The {venue} adapter handles authentication, symbol filters, order placement and status reconciliation. Order status is read back from {venue} rather than assumed, so a rejected order is recorded as rejected instead of being logged as a fill.",
        "venue.assets.title" => "Markets you can automate on {venue}",
        "venue.assets.body" => "Availability depends on your region and on {venue}'s current listings. EpochalQuant reads the live symbol list from your connected account, so the platform follows the venue rather than a hardcoded table.",

        "cross.h1" => "Trade {symbol} on {venue}",
        "cross.lede" => "Automate a {asset} ({symbol}) strategy on your {venue} account. Backtest it, run it in paper mode, then decide whether it earns real capital.",
        "cross.facts" => "{symbol} on {venue}",

        "hub.h1" => "Every market and exchange EpochalQuant automates",
        "hub.lede" => "One page per asset and per exchange, each with the credentials, market type and order-sizing rules that actually apply. Start from the coin you trade or the venue you hold it on.",
        "hub.assets.title" => "Assets",
        "hub.venues.title" => "Exchanges",
        "hub.cross.title" => "Popular asset + exchange combinations",
        "hub.compare.cta" => "Comparing platforms instead? Read the head-to-head breakdowns.",

        "label.ticker" => "Ticker",
        "label.network" => "Network",
        "label.launched" => "Launched",
        "label.class" => "Asset class",
        "label.quotes" => "Common quote pairs",
        "label.perps" => "Perpetual futures",
        "label.venues" => "Venues supported here",
        "label.markets" => "Markets supported",
        "label.creds" => "Credentials required",
        "label.sizing" => "Order size unit",
        "label.docs" => "Official API docs",
        "label.pair" => "Typical symbol",
        "label.venue_kind" => "Venue type",

        "value.yes" => "Yes",
        "value.no" => "Not on the venues listed here",
        "value.perp_venues" => "Yes — on {list}",

        "pillar.test.title" => "Test before you risk",
        "pillar.test.body" => "Backtest and paper trade every configuration first. Walk-forward validation is on every plan, including free.",
        "pillar.custody.title" => "Keep custody",
        "pillar.custody.body" => "Your coins never leave your exchange account. Connect a trade-only API key with withdrawals disabled.",
        "pillar.risk.title" => "Control risk",
        "pillar.risk.body" => "Position caps, drawdown breakers, stop-losses and a paper-first default before anything touches live capital.",

        "steps.title" => "How to automate {symbol} step by step",
        "steps.title_venue" => "How to connect {venue} step by step",
        "step.1.cex" => "Create a {venue} API key with trading enabled and withdrawals disabled, then add it to your encrypted EpochalQuant vault.",
        "step.1.generic" => "Connect the exchange account you already hold {symbol} on, using a trade-only API key with withdrawals disabled.",
        "step.2" => "Pick the {pair} market and configure a strategy — grid, breakout, funding fade or your own indicator rules.",
        "step.3" => "Backtest it, then run rolling walk-forward validation. If the strategy only worked on the data it was tuned on, the verdict says so.",
        "step.4" => "Run it in paper mode against live prices. Promote it to live capital only once you have seen how it behaves — and start small.",

        "research.title" => "What our own research says about {symbol} strategies",
        "research.body" => "We ran roughly 3.5 million backtests and published the failures alongside the one result that survived. These verdicts apply to the strategy families you can run here, and none of them is a forecast.",
        "research.fundingfade" => "Funding fade — the only edge we ratified. Fading extreme perpetual funding on BTC and ETH cleared realistic costs out-of-sample (pooled t = 3.36). It needs a perpetual futures market, so it does not apply to spot-only assets.",
        "research.signal" => "Price-indicator strategies — no configuration we tested survived rolling multi-fold walk-forward validation. Single flattering backtests are exactly what walk-forward is there to catch.",
        "research.grid" => "Grid — weak. It did not clear our ratified-edge bar in testing. It remains available as a tool, not as a validated edge.",
        "research.mm" => "Market making — failed. The raw edge was negative before a single fee was paid.",
        "research.donchian" => "Donchian breakout — unratified. Implemented and testable, never validated as an edge.",
        "research.shield" => "Drawdown Shield — a trend filter plus volatility targeting cut maximum drawdown by roughly 35-40% in backtests. It is a risk tool, it is backtest-only today, and it is not an alpha claim.",
        "research.hub.title" => "What our own research says about each strategy family",
        "research.more" => "Grid, Donchian breakout and market making were tested too. See every verdict, including the ones that failed.",

        "faq.title" => "{symbol}: common questions",
        "faq.title_venue" => "{venue}: common questions",

        "faq.asset.q1" => "Can I automate {symbol} trading?",
        "faq.asset.a1" => "Yes, on any connected exchange account that lists the market. EpochalQuant places orders through the venue's trading API using credentials you control. Confirm that your account, region and required order types support the market before enabling live execution.",
        "faq.asset.q2" => "Which strategy works best for {symbol}?",
        "faq.asset.a2" => "We will not name one, because our own testing does not support that claim. No price-indicator configuration we tested survived rolling walk-forward validation, and the single edge we did ratify — funding fade — only applies to perpetual futures on the largest assets. Build a strategy, run the validation, and let the verdict decide.",
        "faq.asset.q3" => "Do I need to move my {symbol} anywhere?",
        "faq.asset.a3" => "No. Your coins stay in your exchange account. EpochalQuant holds an encrypted trade-only API key and never has withdrawal permission.",

        "faq.venue.q1" => "Is it safe to connect my {venue} account?",
        "faq.venue.a1" => "Create the key with trading permission only, leave withdrawals disabled, and restrict it by IP if {venue} supports that. Credentials are stored encrypted and are only decrypted to sign a request. Never share a wallet seed phrase or private key with any trading platform, including this one.",
        "faq.venue.q2" => "Which {venue} markets can EpochalQuant trade?",
        "faq.venue.a2" => "The adapter reads the live symbol list from your connected account, so it follows whatever {venue} currently lists in your region rather than a table we maintain by hand.",
        "faq.venue.q3" => "What happens if {venue} rejects an order?",
        "faq.venue.a3" => "The rejection is read back from {venue} and recorded as a rejection. Order status is parsed from the venue's own response rather than assumed to be filled, so your trade history and analytics do not count failed orders as executed ones.",

        "faq.cross.q1" => "Can I automate {symbol} trading on {venue}?",
        "faq.cross.a1" => "Yes, if {venue} lists the market in your region. EpochalQuant places orders through the {venue} trading API using a trade-only API key you control. On {venue} the supported markets are: {markets}. Order size is expressed in: {sizing}.",
        "faq.cross.q2" => "Is it safe to connect my {venue} account to trade {symbol}?",
        "faq.cross.a2" => "Create the key with trading permission only and leave withdrawals disabled. {venue} issues these fields: {creds}. Credentials are stored encrypted and are only decrypted to sign a request. Never share a wallet seed phrase or private key with any trading platform, including this one.",
        "faq.cross.q3" => "What happens if {venue} rejects a {symbol} order?",
        "faq.cross.a3" => "The rejection is read back from {venue} and recorded as a rejection rather than assumed to be a fill, so your trade history and analytics do not count failed orders as executed ones.",

        "related.title" => "Related pages",
        "related.assets" => "Other markets",
        "related.venues" => "Other exchanges",

        "cta.start" => "Start building a strategy",
        "cta.connect" => "API key setup guide",
        "cta.pricing" => "See pricing",
        "cta.hub" => "Browse all markets",
        "cta.beginner" => "Beginner guide",

        "disclaimer" => "EpochalQuant is trading software, not financial advice, and we do not promise returns. Backtests are hypothetical and past performance does not predict future results. Market availability, order types, API permissions and listings depend on your exchange and jurisdiction and change without notice.",

        // Asset classes
        "class.l1.name" => "Programmable layer-1",
        "class.l1.body" => "A base-layer chain with its own smart-contract ecosystem. These tend to have deep quote-currency liquidity on major venues and a perpetual futures market for the larger names, which is what makes funding-based strategies possible at all.",
        "class.pow.name" => "Proof-of-work store of value",
        "class.pow.body" => "The oldest and most liquid corner of the market. Spreads are tight and order books are deep on every major venue, which means execution costs are low — but also that any inefficiency has been competed away hardest here.",
        "class.l2.name" => "Scaling / layer-2",
        "class.l2.body" => "A network that settles to another chain. Prices tend to correlate strongly with the layer-1 underneath, so treat a layer-2 position as a leveraged expression of that chain rather than as diversification.",
        "class.defi.name" => "DeFi protocol token",
        "class.defi.body" => "A governance or fee token for an on-chain protocol. Liquidity is usually good on major venues but thinner than the layer-1s, so slippage and minimum-notional filters matter more when sizing orders.",
        "class.meme.name" => "Meme / social token",
        "class.meme.body" => "Driven by attention rather than cash flows or protocol usage. Realized volatility is far higher than the majors and drawdowns are deeper and faster, which makes position caps and stop placement the dominant variable — not entry signal quality.",
        "class.infra.name" => "Infrastructure / middleware",
        "class.infra.body" => "Oracles, indexing, storage and compute networks that other applications consume. These trade as a distinct sector and often move together, so holding several at once is less diversifying than it looks.",
        "class.payments.name" => "Payments / settlement network",
        "class.payments.body" => "Built for transfers and settlement rather than general computation. These often have their own liquidity cycles that decouple from the broader market, and they carry regulatory headline risk that shows up as sudden gap moves.",

        // Per-class research note. Opens the verdict list so two assets in
        // different classes do not read as the same page with a ticker swapped.
        "fit.l1" => "For a programmable layer-1, the practical question is whether the perpetual market is deep enough for funding-based strategies. Where it is, that is the only family we ratified; where it is not, you are back to price-indicator rules, none of which survived our validation.",
        "fit.pow" => "This is the most efficiently priced corner of crypto. Spreads are tight enough that execution cost is rarely the reason a strategy fails here — the reason is that the inefficiency you found was noise. Expect walk-forward to be harsh, and treat it as the feature rather than the bug.",
        "fit.l2" => "Because a layer-2 tracks its settlement chain closely, a strategy tested here is largely a leveraged bet on that layer-1. Validate it against the underlying chain too before concluding the edge is specific to this token.",
        "fit.defi" => "Protocol tokens react to governance votes, fee-switch decisions and TVL migrations that price history alone does not encode. A rule tuned purely on candles is fitting to events it cannot see coming, which is one reason these fail out-of-sample so reliably.",
        "fit.meme" => "For a social token, position sizing dominates entry logic. Realized volatility can be several times that of the majors, so the same percentage stop is a very different risk, and a strategy that looks profitable can be one gap away from a drawdown it never recovers from. Set the position cap first.",
        "fit.infra" => "Infrastructure tokens move as a sector. If you run the same strategy across several of them you are usually running one correlated position at several times the intended size, which is what the portfolio caps and the risk distributor exist to prevent.",
        "fit.payments" => "Settlement networks carry regulatory headline risk that arrives as an instant gap rather than a trend. Stops do not protect you through a gap, so position size is the only control that reliably does — and any backtest spanning a quiet regulatory period will understate this.",

        // Venue kinds
        "vkind.global.name" => "Global spot exchange",
        "vkind.global.body" => "A high-volume venue with broad listings and deep books on the majors. Good default liquidity for spot strategies.",
        "vkind.regulated.name" => "Regulated spot exchange",
        "vkind.regulated.body" => "Operates under stricter licensing in its home markets. Listings are more conservative and slower to arrive, and some markets are gated by region.",
        "vkind.derivs.name" => "Derivatives venue",
        "vkind.derivs.body" => "Perpetual futures rather than spot. Positions are leveraged and carry funding payments and a liquidation price — the funding stream is also what our one ratified strategy trades.",
        "vkind.breadth.name" => "Broad-listing exchange",
        "vkind.breadth.body" => "Lists smaller and newer assets earlier than the majors do. That breadth comes with thinner books, so slippage and minimum order size deserve more attention.",

        _ => "",
    }
}

fn sl_pt(key: &'static str) -> &'static str {
    match key {
        "badge.asset" => "Trading automatizado de cripto",
        "badge.venue" => "Automação de corretora",
        "badge.hub" => "Mercados e corretoras",

        "asset.h1" => "Opere {symbol} com estratégias automatizadas",
        "asset.lede" => "Construa, faça backtest, teste em modo simulado e automatize uma estratégia de {asset} ({symbol}) em um único ambiente com controle de risco — na corretora que você já usa.",
        "asset.facts" => "{symbol} em resumo",
        "asset.where.title" => "Onde automatizar {symbol}",
        "asset.where.body" => "A EpochalQuant se conecta a estas corretoras pela API pública de negociação. Escolha uma para ver as credenciais, o tipo de mercado e as regras de tamanho de ordem que se aplicam.",
        "asset.class.title" => "Que tipo de mercado é {symbol}",

        "venue.h1" => "Opere na {venue} com a EpochalQuant",
        "venue.lede" => "Conecte sua conta {venue} com uma chave de API somente para negociação e rode estratégias testadas em backtest e em modo simulado — sem tirar uma única moeda da corretora.",
        "venue.facts" => "Conectando a {venue}",
        "venue.what.title" => "O que a EpochalQuant faz na {venue}",
        "venue.what.body" => "O adaptador da {venue} cuida da autenticação, dos filtros de símbolo, do envio de ordens e da reconciliação de status. O status é lido de volta da {venue} em vez de ser presumido, então uma ordem rejeitada é registrada como rejeitada e não como executada.",
        "venue.assets.title" => "Mercados que você pode automatizar na {venue}",
        "venue.assets.body" => "A disponibilidade depende da sua região e das listagens atuais da {venue}. A EpochalQuant lê a lista de símbolos ao vivo da sua conta conectada, então a plataforma acompanha a corretora em vez de uma tabela fixa.",

        "cross.h1" => "Opere {symbol} na {venue}",
        "cross.lede" => "Automatize uma estratégia de {asset} ({symbol}) na sua conta {venue}. Faça o backtest, rode em modo simulado e só então decida se ela merece capital real.",
        "cross.facts" => "{symbol} na {venue}",

        "hub.h1" => "Todos os mercados e corretoras que a EpochalQuant automatiza",
        "hub.lede" => "Uma página por ativo e por corretora, cada uma com as credenciais, o tipo de mercado e as regras de tamanho de ordem que realmente se aplicam. Comece pela moeda que você opera ou pela corretora onde ela está.",
        "hub.assets.title" => "Ativos",
        "hub.venues.title" => "Corretoras",
        "hub.cross.title" => "Combinações populares de ativo e corretora",
        "hub.compare.cta" => "Comparando plataformas? Leia as análises lado a lado.",

        "label.ticker" => "Ticker",
        "label.network" => "Rede",
        "label.launched" => "Lançamento",
        "label.class" => "Classe do ativo",
        "label.quotes" => "Pares de cotação comuns",
        "label.perps" => "Futuros perpétuos",
        "label.venues" => "Corretoras suportadas aqui",
        "label.markets" => "Mercados suportados",
        "label.creds" => "Credenciais necessárias",
        "label.sizing" => "Unidade de tamanho da ordem",
        "label.docs" => "Documentação oficial da API",
        "label.pair" => "Símbolo típico",
        "label.venue_kind" => "Tipo de corretora",

        "value.yes" => "Sim",
        "value.no" => "Não nas corretoras listadas aqui",
        "value.perp_venues" => "Sim — em {list}",

        "pillar.test.title" => "Teste antes de arriscar",
        "pillar.test.body" => "Faça backtest e teste em modo simulado toda configuração primeiro. A validação walk-forward está em todos os planos, inclusive no gratuito.",
        "pillar.custody.title" => "Mantenha a custódia",
        "pillar.custody.body" => "Suas moedas nunca saem da sua conta na corretora. Conecte uma chave de API somente para negociação, com saques desativados.",
        "pillar.risk.title" => "Controle o risco",
        "pillar.risk.body" => "Limites de posição, disjuntores de drawdown, stop-loss e modo simulado como padrão antes de qualquer capital real.",

        "steps.title" => "Como automatizar {symbol} passo a passo",
        "steps.title_venue" => "Como conectar a {venue} passo a passo",
        "step.1.cex" => "Crie uma chave de API na {venue} com negociação ativada e saques desativados, e adicione-a ao seu cofre criptografado na EpochalQuant.",
        "step.1.generic" => "Conecte a corretora onde você já tem {symbol}, usando uma chave de API somente para negociação com saques desativados.",
        "step.2" => "Escolha o mercado {pair} e configure uma estratégia — grid, rompimento, funding fade ou suas próprias regras de indicadores.",
        "step.3" => "Faça o backtest e rode a validação walk-forward. Se a estratégia só funcionou nos dados em que foi ajustada, o veredito vai dizer isso.",
        "step.4" => "Rode em modo simulado com preços ao vivo. Só promova para capital real depois de ver como ela se comporta — e comece pequeno.",

        "research.title" => "O que nossa própria pesquisa diz sobre estratégias de {symbol}",
        "research.body" => "Rodamos cerca de 3,5 milhões de backtests e publicamos os fracassos junto com o único resultado que sobreviveu. Estes vereditos valem para as famílias de estratégia que você pode rodar aqui, e nenhum deles é uma previsão.",
        "research.fundingfade" => "Funding fade — a única vantagem que ratificamos. Operar contra o funding extremo em perpétuos de BTC e ETH superou custos realistas fora da amostra (t = 3,36 agregado). Exige um mercado de futuros perpétuos, então não se aplica a ativos apenas à vista.",
        "research.signal" => "Estratégias de indicadores de preço — nenhuma configuração que testamos sobreviveu à validação walk-forward multi-período. Backtests únicos e lisonjeiros são exatamente o que o walk-forward existe para pegar.",
        "research.grid" => "Grid — fraca. Não passou da nossa barra de vantagem ratificada nos testes. Continua disponível como ferramenta, não como vantagem validada.",
        "research.mm" => "Market making — reprovada. A vantagem bruta era negativa antes mesmo de pagar qualquer taxa.",
        "research.donchian" => "Rompimento Donchian — não ratificada. Implementada e testável, mas nunca validada como vantagem.",
        "research.shield" => "Drawdown Shield — um filtro de tendência com alvo de volatilidade reduziu o drawdown máximo em cerca de 35-40% nos backtests. É uma ferramenta de risco, hoje existe apenas em backtest e não é uma promessa de retorno.",
        "research.hub.title" => "O que nossa própria pesquisa diz sobre cada família de estratégia",
        "research.more" => "Grid, rompimento Donchian e market making também foram testados. Veja todos os vereditos, inclusive os que reprovaram.",

        "faq.title" => "{symbol}: perguntas frequentes",
        "faq.title_venue" => "{venue}: perguntas frequentes",

        "faq.asset.q1" => "Posso automatizar operações com {symbol}?",
        "faq.asset.a1" => "Sim, em qualquer conta conectada que liste o mercado. A EpochalQuant envia ordens pela API de negociação da corretora usando credenciais que você controla. Confirme se sua conta, sua região e os tipos de ordem necessários suportam o mercado antes de ativar a execução real.",
        "faq.asset.q2" => "Qual estratégia funciona melhor para {symbol}?",
        "faq.asset.a2" => "Não vamos indicar uma, porque nossos próprios testes não sustentam essa afirmação. Nenhuma configuração de indicador de preço que testamos sobreviveu à validação walk-forward, e a única vantagem que ratificamos — funding fade — só vale para futuros perpétuos dos maiores ativos. Construa uma estratégia, rode a validação e deixe o veredito decidir.",
        "faq.asset.q3" => "Preciso transferir meu {symbol} para algum lugar?",
        "faq.asset.a3" => "Não. Suas moedas ficam na sua conta da corretora. A EpochalQuant guarda uma chave de API criptografada somente para negociação e nunca tem permissão de saque.",

        "faq.venue.q1" => "É seguro conectar minha conta {venue}?",
        "faq.venue.a1" => "Crie a chave apenas com permissão de negociação, deixe os saques desativados e restrinja por IP se a {venue} permitir. As credenciais ficam criptografadas e só são descriptografadas para assinar uma requisição. Nunca compartilhe a frase-semente ou a chave privada de uma carteira com nenhuma plataforma, inclusive esta.",
        "faq.venue.q2" => "Quais mercados da {venue} a EpochalQuant consegue operar?",
        "faq.venue.a2" => "O adaptador lê a lista de símbolos ao vivo da sua conta conectada, então acompanha o que a {venue} lista hoje na sua região, em vez de uma tabela que mantemos à mão.",
        "faq.venue.q3" => "O que acontece se a {venue} rejeitar uma ordem?",
        "faq.venue.a3" => "A rejeição é lida de volta da {venue} e registrada como rejeição. O status da ordem é interpretado a partir da resposta da própria corretora, e não presumido como executado, então seu histórico e suas análises não contam ordens falhas como executadas.",

        "faq.cross.q1" => "Posso automatizar operações de {symbol} na {venue}?",
        "faq.cross.a1" => "Sim, se a {venue} listar o mercado na sua região. A EpochalQuant envia ordens pela API de negociação da {venue} usando uma chave somente para negociação que você controla. Na {venue} os mercados suportados são: {markets}. O tamanho da ordem é expresso em: {sizing}.",
        "faq.cross.q2" => "É seguro conectar minha conta {venue} para operar {symbol}?",
        "faq.cross.a2" => "Crie a chave apenas com permissão de negociação e deixe os saques desativados. A {venue} emite estes campos: {creds}. As credenciais ficam criptografadas e só são descriptografadas para assinar uma requisição. Nunca compartilhe a frase-semente ou a chave privada de uma carteira com nenhuma plataforma, inclusive esta.",
        "faq.cross.q3" => "O que acontece se a {venue} rejeitar uma ordem de {symbol}?",
        "faq.cross.a3" => "A rejeição é lida de volta da {venue} e registrada como rejeição, em vez de ser presumida como executada, então seu histórico e suas análises não contam ordens falhas como executadas.",

        "related.title" => "Páginas relacionadas",
        "related.assets" => "Outros mercados",
        "related.venues" => "Outras corretoras",

        "cta.start" => "Comece a construir uma estratégia",
        "cta.connect" => "Guia de chaves de API",
        "cta.pricing" => "Ver preços",
        "cta.hub" => "Ver todos os mercados",
        "cta.beginner" => "Guia para iniciantes",

        "disclaimer" => "A EpochalQuant é um software de negociação, não consultoria financeira, e não promete retornos. Backtests são hipotéticos e desempenho passado não prevê resultados futuros. Disponibilidade de mercados, tipos de ordem, permissões de API e listagens dependem da sua corretora e jurisdição e mudam sem aviso.",

        "class.l1.name" => "Layer-1 programável",
        "class.l1.body" => "Uma blockchain base com seu próprio ecossistema de contratos inteligentes. Costumam ter boa liquidez nas principais corretoras e, nos nomes maiores, um mercado de futuros perpétuos — que é o que torna possíveis as estratégias baseadas em funding.",
        "class.pow.name" => "Reserva de valor em prova de trabalho",
        "class.pow.body" => "O canto mais antigo e líquido do mercado. Os spreads são estreitos e os livros são profundos em todas as corretoras principais, o que barateia a execução — mas também significa que qualquer ineficiência aqui já foi disputada ao extremo.",
        "class.l2.name" => "Escalabilidade / layer-2",
        "class.l2.body" => "Uma rede que liquida em outra blockchain. Os preços tendem a se correlacionar fortemente com a layer-1 subjacente, então trate uma posição em layer-2 como uma expressão alavancada daquela rede, e não como diversificação.",
        "class.defi.name" => "Token de protocolo DeFi",
        "class.defi.body" => "Token de governança ou de taxas de um protocolo on-chain. A liquidez costuma ser boa nas grandes corretoras, mas menor que a das layer-1, então slippage e filtros de valor mínimo pesam mais no dimensionamento das ordens.",
        "class.meme.name" => "Token meme / social",
        "class.meme.body" => "Movido por atenção, não por fluxo de caixa ou uso do protocolo. A volatilidade realizada é muito maior que a dos majors e os drawdowns são mais fundos e mais rápidos, o que faz dos limites de posição e do posicionamento do stop a variável dominante — não a qualidade do sinal de entrada.",
        "class.infra.name" => "Infraestrutura / middleware",
        "class.infra.body" => "Oráculos, indexação, armazenamento e computação consumidos por outras aplicações. Negociam como um setor próprio e costumam se mover juntos, então manter vários ao mesmo tempo diversifica menos do que parece.",
        "class.payments.name" => "Rede de pagamentos / liquidação",
        "class.payments.body" => "Feitas para transferências e liquidação, não para computação genérica. Costumam ter ciclos de liquidez próprios que se descolam do mercado e carregam risco regulatório de manchete, que aparece como movimentos bruscos de gap.",

        "fit.l1" => "Para uma layer-1 programável, a pergunta prática é se o mercado de perpétuos tem profundidade suficiente para estratégias baseadas em funding. Onde tem, essa é a única família que ratificamos; onde não tem, você volta às regras de indicadores de preço, e nenhuma delas sobreviveu à nossa validação.",
        "fit.pow" => "Este é o canto mais eficientemente precificado do mercado cripto. Os spreads são estreitos o bastante para que o custo de execução raramente seja o motivo de uma estratégia falhar aqui — o motivo é que a ineficiência que você achou era ruído. Espere que o walk-forward seja duro, e trate isso como recurso, não como defeito.",
        "fit.l2" => "Como uma layer-2 acompanha de perto a rede em que liquida, uma estratégia testada aqui é em boa parte uma aposta alavancada naquela layer-1. Valide-a também contra a rede subjacente antes de concluir que a vantagem é específica deste token.",
        "fit.defi" => "Tokens de protocolo reagem a votações de governança, decisões de fee-switch e migrações de TVL que o histórico de preços sozinho não codifica. Uma regra ajustada apenas em candles está se ajustando a eventos que não consegue antecipar, o que é uma das razões de falharem de forma tão consistente fora da amostra.",
        "fit.meme" => "Para um token social, o dimensionamento da posição pesa mais que a lógica de entrada. A volatilidade realizada pode ser várias vezes a dos majors, então o mesmo stop percentual representa um risco bem diferente, e uma estratégia que parece lucrativa pode estar a um gap de um drawdown do qual nunca se recupera. Defina o limite de posição primeiro.",
        "fit.infra" => "Tokens de infraestrutura se movem como setor. Se você roda a mesma estratégia em vários deles, normalmente está rodando uma única posição correlacionada com várias vezes o tamanho pretendido — que é justamente o que os limites de carteira e o distribuidor de risco existem para evitar.",
        "fit.payments" => "Redes de liquidação carregam risco regulatório de manchete, que chega como um gap instantâneo e não como uma tendência. Stops não protegem através de um gap, então o tamanho da posição é o único controle que protege de fato — e qualquer backtest que cubra um período regulatório calmo vai subestimar isso.",

        "vkind.global.name" => "Corretora spot global",
        "vkind.global.body" => "Uma corretora de alto volume, com listagens amplas e livros profundos nos majors. Boa liquidez padrão para estratégias à vista.",
        "vkind.regulated.name" => "Corretora spot regulada",
        "vkind.regulated.body" => "Opera sob licenciamento mais rígido em seus mercados. As listagens são mais conservadoras e demoram mais a chegar, e alguns mercados são restritos por região.",
        "vkind.derivs.name" => "Corretora de derivativos",
        "vkind.derivs.body" => "Futuros perpétuos em vez de spot. As posições são alavancadas e têm pagamentos de funding e preço de liquidação — e esse fluxo de funding é justamente o que nossa única estratégia ratificada negocia.",
        "vkind.breadth.name" => "Corretora de listagem ampla",
        "vkind.breadth.body" => "Lista ativos menores e mais novos antes das grandes. Essa amplitude vem com livros mais rasos, então slippage e tamanho mínimo de ordem merecem mais atenção.",

        _ => "",
    }
}

fn sl_es(key: &'static str) -> &'static str {
    match key {
        "badge.asset" => "Trading automatizado de cripto",
        "badge.venue" => "Automatización de exchange",
        "badge.hub" => "Mercados y exchanges",

        "asset.h1" => "Opera {symbol} con estrategias automatizadas",
        "asset.lede" => "Crea, haz backtest, prueba en modo simulado y automatiza una estrategia de {asset} ({symbol}) desde un único entorno con control de riesgo — en el exchange que ya usas.",
        "asset.facts" => "{symbol} de un vistazo",
        "asset.where.title" => "Dónde automatizar {symbol}",
        "asset.where.body" => "EpochalQuant se conecta a estos exchanges mediante su API pública de trading. Elige uno para ver las credenciales, el tipo de mercado y las reglas de tamaño de orden que aplican.",
        "asset.class.title" => "Qué tipo de mercado es {symbol}",

        "venue.h1" => "Opera en {venue} con EpochalQuant",
        "venue.lede" => "Conecta tu cuenta de {venue} con una clave de API solo para operar y ejecuta estrategias probadas en backtest y en modo simulado — sin sacar una sola moneda del exchange.",
        "venue.facts" => "Conectar {venue}",
        "venue.what.title" => "Qué hace EpochalQuant en {venue}",
        "venue.what.body" => "El adaptador de {venue} gestiona la autenticación, los filtros de símbolo, el envío de órdenes y la reconciliación de estado. El estado se lee de vuelta desde {venue} en lugar de darse por supuesto, así que una orden rechazada se registra como rechazada y no como ejecutada.",
        "venue.assets.title" => "Mercados que puedes automatizar en {venue}",
        "venue.assets.body" => "La disponibilidad depende de tu región y de los listados actuales de {venue}. EpochalQuant lee la lista de símbolos en vivo de tu cuenta conectada, así que la plataforma sigue al exchange en lugar de a una tabla fija.",

        "cross.h1" => "Opera {symbol} en {venue}",
        "cross.lede" => "Automatiza una estrategia de {asset} ({symbol}) en tu cuenta de {venue}. Haz el backtest, ejecútala en modo simulado y solo entonces decide si merece capital real.",
        "cross.facts" => "{symbol} en {venue}",

        "hub.h1" => "Todos los mercados y exchanges que EpochalQuant automatiza",
        "hub.lede" => "Una página por activo y por exchange, cada una con las credenciales, el tipo de mercado y las reglas de tamaño de orden que realmente aplican. Empieza por la moneda que operas o por el exchange donde la tienes.",
        "hub.assets.title" => "Activos",
        "hub.venues.title" => "Exchanges",
        "hub.cross.title" => "Combinaciones populares de activo y exchange",
        "hub.compare.cta" => "¿Comparando plataformas? Lee los análisis cara a cara.",

        "label.ticker" => "Ticker",
        "label.network" => "Red",
        "label.launched" => "Lanzamiento",
        "label.class" => "Clase de activo",
        "label.quotes" => "Pares de cotización comunes",
        "label.perps" => "Futuros perpetuos",
        "label.venues" => "Exchanges soportados aquí",
        "label.markets" => "Mercados soportados",
        "label.creds" => "Credenciales necesarias",
        "label.sizing" => "Unidad de tamaño de orden",
        "label.docs" => "Documentación oficial de la API",
        "label.pair" => "Símbolo típico",
        "label.venue_kind" => "Tipo de exchange",

        "value.yes" => "Sí",
        "value.no" => "No en los exchanges listados aquí",
        "value.perp_venues" => "Sí — en {list}",

        "pillar.test.title" => "Prueba antes de arriesgar",
        "pillar.test.body" => "Haz backtest y prueba en modo simulado cada configuración primero. La validación walk-forward está en todos los planes, incluido el gratuito.",
        "pillar.custody.title" => "Conserva la custodia",
        "pillar.custody.body" => "Tus monedas nunca salen de tu cuenta del exchange. Conecta una clave de API solo para operar, con los retiros desactivados.",
        "pillar.risk.title" => "Controla el riesgo",
        "pillar.risk.body" => "Límites de posición, cortacircuitos de drawdown, stop-loss y modo simulado por defecto antes de tocar capital real.",

        "steps.title" => "Cómo automatizar {symbol} paso a paso",
        "steps.title_venue" => "Cómo conectar {venue} paso a paso",
        "step.1.cex" => "Crea una clave de API en {venue} con trading activado y retiros desactivados, y añádela a tu bóveda cifrada de EpochalQuant.",
        "step.1.generic" => "Conecta el exchange donde ya tienes {symbol}, usando una clave de API solo para operar con los retiros desactivados.",
        "step.2" => "Elige el mercado {pair} y configura una estrategia — grid, ruptura, funding fade o tus propias reglas de indicadores.",
        "step.3" => "Haz el backtest y ejecuta la validación walk-forward. Si la estrategia solo funcionó con los datos con los que se ajustó, el veredicto lo dirá.",
        "step.4" => "Ejecútala en modo simulado con precios en vivo. Promuévela a capital real solo cuando hayas visto cómo se comporta — y empieza con poco.",

        "research.title" => "Qué dice nuestra propia investigación sobre las estrategias de {symbol}",
        "research.body" => "Ejecutamos alrededor de 3,5 millones de backtests y publicamos los fracasos junto al único resultado que sobrevivió. Estos veredictos aplican a las familias de estrategia que puedes ejecutar aquí, y ninguno es un pronóstico.",
        "research.fundingfade" => "Funding fade — la única ventaja que ratificamos. Operar contra el funding extremo en perpetuos de BTC y ETH superó costes realistas fuera de muestra (t = 3,36 agregado). Requiere un mercado de futuros perpetuos, así que no aplica a activos solo al contado.",
        "research.signal" => "Estrategias de indicadores de precio — ninguna configuración que probamos sobrevivió a la validación walk-forward multiperiodo. Los backtests únicos y favorecedores son justo lo que el walk-forward existe para detectar.",
        "research.grid" => "Grid — débil. No superó nuestro listón de ventaja ratificada en las pruebas. Sigue disponible como herramienta, no como ventaja validada.",
        "research.mm" => "Market making — suspendida. La ventaja bruta era negativa antes de pagar una sola comisión.",
        "research.donchian" => "Ruptura Donchian — no ratificada. Implementada y comprobable, pero nunca validada como ventaja.",
        "research.shield" => "Drawdown Shield — un filtro de tendencia con objetivo de volatilidad redujo el drawdown máximo en torno a un 35-40% en backtests. Es una herramienta de riesgo, hoy solo existe en backtest y no es una promesa de rentabilidad.",
        "research.hub.title" => "Qué dice nuestra propia investigación sobre cada familia de estrategia",
        "research.more" => "Grid, ruptura Donchian y market making también se probaron. Consulta todos los veredictos, incluidos los que suspendieron.",

        "faq.title" => "{symbol}: preguntas frecuentes",
        "faq.title_venue" => "{venue}: preguntas frecuentes",

        "faq.asset.q1" => "¿Puedo automatizar operaciones con {symbol}?",
        "faq.asset.a1" => "Sí, en cualquier cuenta conectada que liste el mercado. EpochalQuant envía órdenes a través de la API de trading del exchange usando credenciales que tú controlas. Confirma que tu cuenta, tu región y los tipos de orden necesarios admiten el mercado antes de activar la ejecución real.",
        "faq.asset.q2" => "¿Qué estrategia funciona mejor para {symbol}?",
        "faq.asset.a2" => "No vamos a nombrar una, porque nuestras propias pruebas no respaldan esa afirmación. Ninguna configuración de indicador de precio que probamos sobrevivió a la validación walk-forward, y la única ventaja que ratificamos — funding fade — solo aplica a futuros perpetuos de los activos más grandes. Construye una estrategia, ejecuta la validación y deja que el veredicto decida.",
        "faq.asset.q3" => "¿Tengo que mover mis {symbol} a algún sitio?",
        "faq.asset.a3" => "No. Tus monedas se quedan en tu cuenta del exchange. EpochalQuant guarda una clave de API cifrada solo para operar y nunca tiene permiso de retiro.",

        "faq.venue.q1" => "¿Es seguro conectar mi cuenta de {venue}?",
        "faq.venue.a1" => "Crea la clave solo con permiso de trading, deja los retiros desactivados y restríngela por IP si {venue} lo permite. Las credenciales se almacenan cifradas y solo se descifran para firmar una petición. Nunca compartas la frase semilla ni la clave privada de una cartera con ninguna plataforma, tampoco con esta.",
        "faq.venue.q2" => "¿Qué mercados de {venue} puede operar EpochalQuant?",
        "faq.venue.a2" => "El adaptador lee la lista de símbolos en vivo de tu cuenta conectada, así que sigue lo que {venue} lista actualmente en tu región y no una tabla que mantengamos a mano.",
        "faq.venue.q3" => "¿Qué pasa si {venue} rechaza una orden?",
        "faq.venue.a3" => "El rechazo se lee de vuelta desde {venue} y se registra como rechazo. El estado de la orden se interpreta a partir de la respuesta del propio exchange en lugar de darse por ejecutada, así que tu historial y tus analíticas no cuentan órdenes fallidas como ejecutadas.",

        "faq.cross.q1" => "¿Puedo automatizar operaciones de {symbol} en {venue}?",
        "faq.cross.a1" => "Sí, si {venue} lista el mercado en tu región. EpochalQuant envía órdenes a través de la API de trading de {venue} usando una clave solo para operar que tú controlas. En {venue} los mercados soportados son: {markets}. El tamaño de la orden se expresa en: {sizing}.",
        "faq.cross.q2" => "¿Es seguro conectar mi cuenta de {venue} para operar {symbol}?",
        "faq.cross.a2" => "Crea la clave solo con permiso de trading y deja los retiros desactivados. {venue} emite estos campos: {creds}. Las credenciales se almacenan cifradas y solo se descifran para firmar una petición. Nunca compartas la frase semilla ni la clave privada de una cartera con ninguna plataforma, tampoco con esta.",
        "faq.cross.q3" => "¿Qué pasa si {venue} rechaza una orden de {symbol}?",
        "faq.cross.a3" => "El rechazo se lee de vuelta desde {venue} y se registra como rechazo en lugar de darse por ejecutada, así que tu historial y tus analíticas no cuentan órdenes fallidas como ejecutadas.",

        "related.title" => "Páginas relacionadas",
        "related.assets" => "Otros mercados",
        "related.venues" => "Otros exchanges",

        "cta.start" => "Empieza a crear una estrategia",
        "cta.connect" => "Guía de claves de API",
        "cta.pricing" => "Ver precios",
        "cta.hub" => "Ver todos los mercados",
        "cta.beginner" => "Guía para principiantes",

        "disclaimer" => "EpochalQuant es software de trading, no asesoramiento financiero, y no prometemos rentabilidades. Los backtests son hipotéticos y el rendimiento pasado no predice resultados futuros. La disponibilidad de mercados, los tipos de orden, los permisos de API y los listados dependen de tu exchange y jurisdicción y cambian sin previo aviso.",

        "class.l1.name" => "Layer-1 programable",
        "class.l1.body" => "Una cadena base con su propio ecosistema de contratos inteligentes. Suelen tener buena liquidez en los exchanges principales y, en los nombres más grandes, un mercado de futuros perpetuos — que es lo que hace posibles las estrategias basadas en funding.",
        "class.pow.name" => "Reserva de valor en prueba de trabajo",
        "class.pow.body" => "El rincón más antiguo y líquido del mercado. Los spreads son estrechos y los libros profundos en todos los exchanges principales, lo que abarata la ejecución — pero también significa que aquí cualquier ineficiencia ha sido competida al máximo.",
        "class.l2.name" => "Escalabilidad / layer-2",
        "class.l2.body" => "Una red que liquida en otra cadena. Los precios tienden a correlacionarse fuertemente con la layer-1 subyacente, así que trata una posición en layer-2 como una expresión apalancada de esa cadena, no como diversificación.",
        "class.defi.name" => "Token de protocolo DeFi",
        "class.defi.body" => "Token de gobernanza o de comisiones de un protocolo on-chain. La liquidez suele ser buena en los grandes exchanges, pero menor que la de las layer-1, así que el slippage y los filtros de importe mínimo pesan más al dimensionar órdenes.",
        "class.meme.name" => "Token meme / social",
        "class.meme.body" => "Impulsado por la atención, no por flujos de caja ni por uso del protocolo. La volatilidad realizada es muy superior a la de los majors y los drawdowns son más profundos y rápidos, lo que convierte los límites de posición y la colocación del stop en la variable dominante — no la calidad de la señal de entrada.",
        "class.infra.name" => "Infraestructura / middleware",
        "class.infra.body" => "Oráculos, indexación, almacenamiento y computación que consumen otras aplicaciones. Cotizan como un sector propio y suelen moverse juntos, así que tener varios a la vez diversifica menos de lo que parece.",
        "class.payments.name" => "Red de pagos / liquidación",
        "class.payments.body" => "Diseñadas para transferencias y liquidación más que para computación general. Suelen tener ciclos de liquidez propios que se desacoplan del mercado y arrastran riesgo regulatorio de titular, que aparece como movimientos bruscos de gap.",

        "fit.l1" => "Para una layer-1 programable, la pregunta práctica es si el mercado de perpetuos tiene profundidad suficiente para estrategias basadas en funding. Donde la tiene, esa es la única familia que ratificamos; donde no, vuelves a las reglas de indicadores de precio, y ninguna sobrevivió a nuestra validación.",
        "fit.pow" => "Este es el rincón más eficientemente valorado del mercado cripto. Los spreads son lo bastante estrechos como para que el coste de ejecución rara vez sea el motivo de que una estrategia falle aquí — el motivo es que la ineficiencia que encontraste era ruido. Espera que el walk-forward sea duro, y trátalo como una virtud y no como un defecto.",
        "fit.l2" => "Como una layer-2 sigue de cerca a la cadena en la que liquida, una estrategia probada aquí es en buena medida una apuesta apalancada sobre esa layer-1. Valídala también contra la cadena subyacente antes de concluir que la ventaja es específica de este token.",
        "fit.defi" => "Los tokens de protocolo reaccionan a votaciones de gobernanza, decisiones de fee-switch y migraciones de TVL que el histórico de precios por sí solo no codifica. Una regla ajustada solo sobre velas se está ajustando a eventos que no puede anticipar, que es una de las razones por las que fallan de forma tan consistente fuera de muestra.",
        "fit.meme" => "En un token social, el dimensionamiento de la posición pesa más que la lógica de entrada. La volatilidad realizada puede ser varias veces la de los majors, así que el mismo stop porcentual supone un riesgo muy distinto, y una estrategia que parece rentable puede estar a un gap de un drawdown del que nunca se recupera. Fija primero el límite de posición.",
        "fit.infra" => "Los tokens de infraestructura se mueven como sector. Si ejecutas la misma estrategia sobre varios de ellos, normalmente estás ejecutando una única posición correlacionada con varias veces el tamaño previsto — que es justo lo que los límites de cartera y el distribuidor de riesgo existen para evitar.",
        "fit.payments" => "Las redes de liquidación arrastran riesgo regulatorio de titular, que llega como un gap instantáneo y no como una tendencia. Los stops no protegen a través de un gap, así que el tamaño de la posición es el único control que sí lo hace — y cualquier backtest que abarque un periodo regulatorio tranquilo lo subestimará.",

        "vkind.global.name" => "Exchange spot global",
        "vkind.global.body" => "Un exchange de alto volumen, con listados amplios y libros profundos en los majors. Buena liquidez por defecto para estrategias al contado.",
        "vkind.regulated.name" => "Exchange spot regulado",
        "vkind.regulated.body" => "Opera bajo licencias más estrictas en sus mercados. Los listados son más conservadores y tardan más en llegar, y algunos mercados están restringidos por región.",
        "vkind.derivs.name" => "Exchange de derivados",
        "vkind.derivs.body" => "Futuros perpetuos en lugar de spot. Las posiciones son apalancadas y conllevan pagos de funding y un precio de liquidación — y ese flujo de funding es justamente lo que opera nuestra única estrategia ratificada.",
        "vkind.breadth.name" => "Exchange de listado amplio",
        "vkind.breadth.body" => "Lista activos más pequeños y nuevos antes que los grandes. Esa amplitud viene con libros menos profundos, así que el slippage y el tamaño mínimo de orden merecen más atención.",

        _ => "",
    }
}

/// Substitute `{placeholder}` tokens. Kept trivial on purpose — the copy tables
/// above are the only inputs, so there is no untrusted text to escape here.
fn fill(template: &str, subs: &[(&str, &str)]) -> String {
    let mut out = template.to_string();
    for (token, value) in subs {
        out = out.replace(token, value);
    }
    out
}

// ---------------------------------------------------------------------------
// Asset inventory
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AssetClass {
    L1,
    Pow,
    L2,
    DeFi,
    Meme,
    Infra,
    Payments,
}

impl AssetClass {
    fn name(self, lang: Language) -> &'static str {
        sl(lang, match self {
            Self::L1 => "class.l1.name",
            Self::Pow => "class.pow.name",
            Self::L2 => "class.l2.name",
            Self::DeFi => "class.defi.name",
            Self::Meme => "class.meme.name",
            Self::Infra => "class.infra.name",
            Self::Payments => "class.payments.name",
        })
    }

    fn body(self, lang: Language) -> &'static str {
        sl(lang, match self {
            Self::L1 => "class.l1.body",
            Self::Pow => "class.pow.body",
            Self::L2 => "class.l2.body",
            Self::DeFi => "class.defi.body",
            Self::Meme => "class.meme.body",
            Self::Infra => "class.infra.body",
            Self::Payments => "class.payments.body",
        })
    }

    /// What the research verdicts mean for *this* class specifically. Leads the
    /// verdict list so an L1 page and a meme-token page do not read as the same
    /// page with the ticker swapped.
    fn research_fit(self, lang: Language) -> &'static str {
        sl(lang, match self {
            Self::L1 => "fit.l1",
            Self::Pow => "fit.pow",
            Self::L2 => "fit.l2",
            Self::DeFi => "fit.defi",
            Self::Meme => "fit.meme",
            Self::Infra => "fit.infra",
            Self::Payments => "fit.payments",
        })
    }
}

pub struct Asset {
    /// Frozen: these are live URLs. Coin name, not ticker.
    pub slug: &'static str,
    /// Carries the search intent ("trade SOL"). Never derived from the slug —
    /// title-casing `xrp` yields "Xrp", which is what shipped last time.
    pub symbol: &'static str,
    pub name: &'static str,
    pub class: AssetClass,
    pub network: &'static str,
    pub launched: &'static str,
    /// Venue slugs that list this market. Explicit rather than a full cross
    /// product, because a blind product asserts things like "Trade BNB on
    /// Coinbase" — a venue that does not list BNB.
    pub venues: &'static [&'static str],
}

// Named venue sets. Written out rather than concatenated so each asset's real
// availability is greppable in one place.
const V_FULL: &[&str] = &[
    "binance", "coinbase", "kraken", "bybit", "okx", "bitget", "kucoin", "mexc", "coinex",
    "binance-futures", "kraken-futures", "blofin",
];
/// Broad spot coverage plus the two USDT-M perp venues, no Kraken Futures.
const V_BROAD: &[&str] = &[
    "binance", "coinbase", "kraken", "bybit", "okx", "bitget", "kucoin", "mexc", "coinex",
    "binance-futures", "blofin",
];
/// As `V_BROAD`, minus Coinbase (venue does not list the asset).
const V_NO_COINBASE: &[&str] = &[
    "binance", "kraken", "bybit", "okx", "bitget", "kucoin", "mexc", "coinex", "binance-futures",
    "blofin",
];
/// Neither Coinbase nor Kraken list these.
const V_NO_US_SPOT: &[&str] = &[
    "binance", "bybit", "okx", "bitget", "kucoin", "mexc", "coinex", "binance-futures", "blofin",
];
/// Spot-only: no perpetual futures market on the venues we integrate.
const V_SPOT_ONLY: &[&str] = &[
    "binance", "coinbase", "kraken", "bybit", "okx", "bitget", "kucoin", "mexc", "coinex",
];

pub const ASSETS: &[Asset] = &[
    Asset { slug: "bitcoin", symbol: "BTC", name: "Bitcoin", class: AssetClass::Pow, network: "Bitcoin", launched: "2009", venues: V_FULL },
    Asset { slug: "ethereum", symbol: "ETH", name: "Ethereum", class: AssetClass::L1, network: "Ethereum", launched: "2015", venues: V_FULL },
    Asset { slug: "solana", symbol: "SOL", name: "Solana", class: AssetClass::L1, network: "Solana", launched: "2020", venues: V_FULL },
    Asset { slug: "xrp", symbol: "XRP", name: "XRP", class: AssetClass::Payments, network: "XRP Ledger", launched: "2012", venues: V_FULL },
    Asset { slug: "cardano", symbol: "ADA", name: "Cardano", class: AssetClass::L1, network: "Cardano", launched: "2017", venues: V_FULL },
    Asset { slug: "dogecoin", symbol: "DOGE", name: "Dogecoin", class: AssetClass::Meme, network: "Dogecoin", launched: "2013", venues: V_FULL },
    Asset { slug: "bnb", symbol: "BNB", name: "BNB", class: AssetClass::L1, network: "BNB Chain", launched: "2017", venues: V_NO_US_SPOT },
    Asset { slug: "avalanche", symbol: "AVAX", name: "Avalanche", class: AssetClass::L1, network: "Avalanche", launched: "2020", venues: V_FULL },
    Asset { slug: "chainlink", symbol: "LINK", name: "Chainlink", class: AssetClass::Infra, network: "Ethereum", launched: "2017", venues: V_FULL },
    Asset { slug: "polkadot", symbol: "DOT", name: "Polkadot", class: AssetClass::L1, network: "Polkadot", launched: "2020", venues: V_FULL },
    Asset { slug: "litecoin", symbol: "LTC", name: "Litecoin", class: AssetClass::Pow, network: "Litecoin", launched: "2011", venues: V_FULL },
    Asset { slug: "stellar", symbol: "XLM", name: "Stellar", class: AssetClass::Payments, network: "Stellar", launched: "2014", venues: V_BROAD },
    Asset { slug: "tron", symbol: "TRX", name: "TRON", class: AssetClass::L1, network: "TRON", launched: "2017", venues: V_NO_COINBASE },
    Asset { slug: "polygon", symbol: "POL", name: "Polygon", class: AssetClass::L2, network: "Polygon", launched: "2019", venues: V_FULL },
    Asset { slug: "bitcoin-cash", symbol: "BCH", name: "Bitcoin Cash", class: AssetClass::Pow, network: "Bitcoin Cash", launched: "2017", venues: V_FULL },
    Asset { slug: "cosmos", symbol: "ATOM", name: "Cosmos", class: AssetClass::L1, network: "Cosmos Hub", launched: "2019", venues: V_BROAD },
    Asset { slug: "algorand", symbol: "ALGO", name: "Algorand", class: AssetClass::L1, network: "Algorand", launched: "2019", venues: V_BROAD },
    Asset { slug: "uniswap", symbol: "UNI", name: "Uniswap", class: AssetClass::DeFi, network: "Ethereum", launched: "2020", venues: V_BROAD },
    Asset { slug: "aave", symbol: "AAVE", name: "Aave", class: AssetClass::DeFi, network: "Ethereum", launched: "2020", venues: V_BROAD },
    Asset { slug: "near", symbol: "NEAR", name: "NEAR Protocol", class: AssetClass::L1, network: "NEAR", launched: "2020", venues: V_BROAD },
    Asset { slug: "filecoin", symbol: "FIL", name: "Filecoin", class: AssetClass::Infra, network: "Filecoin", launched: "2020", venues: V_BROAD },
    Asset { slug: "ethereum-classic", symbol: "ETC", name: "Ethereum Classic", class: AssetClass::L1, network: "Ethereum Classic", launched: "2016", venues: V_BROAD },
    Asset { slug: "shiba-inu", symbol: "SHIB", name: "Shiba Inu", class: AssetClass::Meme, network: "Ethereum", launched: "2020", venues: V_BROAD },
    Asset { slug: "pepe", symbol: "PEPE", name: "Pepe", class: AssetClass::Meme, network: "Ethereum", launched: "2023", venues: V_BROAD },
    Asset { slug: "dogwifhat", symbol: "WIF", name: "dogwifhat", class: AssetClass::Meme, network: "Solana", launched: "2023", venues: V_BROAD },
    Asset { slug: "bonk", symbol: "BONK", name: "Bonk", class: AssetClass::Meme, network: "Solana", launched: "2022", venues: V_BROAD },
    Asset { slug: "arbitrum", symbol: "ARB", name: "Arbitrum", class: AssetClass::L2, network: "Arbitrum One", launched: "2023", venues: V_BROAD },
    Asset { slug: "optimism", symbol: "OP", name: "Optimism", class: AssetClass::L2, network: "OP Mainnet", launched: "2022", venues: V_BROAD },
    Asset { slug: "sui", symbol: "SUI", name: "Sui", class: AssetClass::L1, network: "Sui", launched: "2023", venues: V_BROAD },
    Asset { slug: "aptos", symbol: "APT", name: "Aptos", class: AssetClass::L1, network: "Aptos", launched: "2022", venues: V_BROAD },
    Asset { slug: "sei", symbol: "SEI", name: "Sei", class: AssetClass::L1, network: "Sei", launched: "2023", venues: V_BROAD },
    Asset { slug: "celestia", symbol: "TIA", name: "Celestia", class: AssetClass::Infra, network: "Celestia", launched: "2023", venues: V_BROAD },
    Asset { slug: "injective", symbol: "INJ", name: "Injective", class: AssetClass::L1, network: "Injective", launched: "2021", venues: V_BROAD },
    Asset { slug: "immutable", symbol: "IMX", name: "Immutable", class: AssetClass::L2, network: "Immutable zkEVM", launched: "2021", venues: V_BROAD },
    Asset { slug: "stacks", symbol: "STX", name: "Stacks", class: AssetClass::L2, network: "Stacks", launched: "2021", venues: V_BROAD },
    Asset { slug: "render", symbol: "RENDER", name: "Render", class: AssetClass::Infra, network: "Solana", launched: "2017", venues: V_BROAD },
    Asset { slug: "lido-dao", symbol: "LDO", name: "Lido DAO", class: AssetClass::DeFi, network: "Ethereum", launched: "2021", venues: V_BROAD },
    Asset { slug: "the-graph", symbol: "GRT", name: "The Graph", class: AssetClass::Infra, network: "Ethereum", launched: "2020", venues: V_BROAD },
    Asset { slug: "hedera", symbol: "HBAR", name: "Hedera", class: AssetClass::L1, network: "Hedera", launched: "2019", venues: V_BROAD },
    Asset { slug: "internet-computer", symbol: "ICP", name: "Internet Computer", class: AssetClass::L1, network: "Internet Computer", launched: "2021", venues: V_BROAD },
    Asset { slug: "toncoin", symbol: "TON", name: "Toncoin", class: AssetClass::L1, network: "The Open Network", launched: "2021", venues: V_NO_US_SPOT },
    Asset { slug: "vechain", symbol: "VET", name: "VeChain", class: AssetClass::L1, network: "VeChainThor", launched: "2018", venues: V_NO_COINBASE },
    Asset { slug: "tezos", symbol: "XTZ", name: "Tezos", class: AssetClass::L1, network: "Tezos", launched: "2018", venues: V_SPOT_ONLY },
];

pub fn find_asset(slug: &str) -> Option<&'static Asset> {
    ASSETS.iter().find(|asset| asset.slug == slug)
}

// ---------------------------------------------------------------------------
// Venue inventory
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VenueKind {
    Global,
    Regulated,
    Derivatives,
    Breadth,
}

impl VenueKind {
    fn name(self, lang: Language) -> &'static str {
        sl(lang, match self {
            Self::Global => "vkind.global.name",
            Self::Regulated => "vkind.regulated.name",
            Self::Derivatives => "vkind.derivs.name",
            Self::Breadth => "vkind.breadth.name",
        })
    }

    fn body(self, lang: Language) -> &'static str {
        sl(lang, match self {
            Self::Global => "vkind.global.body",
            Self::Regulated => "vkind.regulated.body",
            Self::Derivatives => "vkind.derivs.body",
            Self::Breadth => "vkind.breadth.body",
        })
    }
}

/// Facts mirror the adapters we actually ship. Credentials come from
/// `pages/broker_api_guide.rs`; the markets/sizing columns come from the broker
/// implementations in `EpochalQuant_Bot/src/brokers/`.
pub struct Venue {
    pub slug: &'static str,
    pub name: &'static str,
    pub kind: VenueKind,
    /// Exact field labels the exchange shows, so they can be matched by eye.
    pub creds: &'static [&'static str],
    pub markets: &'static str,
    /// BloFin sizes in contracts rather than base units — a real trap worth
    /// stating on the page rather than discovering at first fill.
    pub sizing: &'static str,
    pub docs_url: &'static str,
    /// Quote currency used in the example symbol for this venue.
    pub quote: &'static str,
    pub is_perp: bool,
}

pub const VENUES: &[Venue] = &[
    Venue { slug: "binance", name: "Binance", kind: VenueKind::Global, creds: &["API Key", "Secret Key"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.binance.com/en/support/faq/360002502072", quote: "USDT", is_perp: false },
    Venue { slug: "binance-futures", name: "Binance Futures", kind: VenueKind::Derivatives, creds: &["API Key", "Secret Key"], markets: "USDⓈ-M perpetual futures", sizing: "Base asset quantity", docs_url: "https://www.binance.com/en/support/faq/how-to-create-api-keys-on-binance-360002502072", quote: "USDT", is_perp: true },
    Venue { slug: "coinbase", name: "Coinbase Advanced", kind: VenueKind::Regulated, creds: &["API Key", "Secret Key", "Passphrase"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.coinbase.com/settings/api", quote: "USD", is_perp: false },
    Venue { slug: "kraken", name: "Kraken", kind: VenueKind::Regulated, creds: &["API Key", "Private Key"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.kraken.com/u/security/api", quote: "USD", is_perp: false },
    Venue { slug: "kraken-futures", name: "Kraken Futures", kind: VenueKind::Derivatives, creds: &["API Key", "Private Key"], markets: "Perpetual futures", sizing: "Contracts", docs_url: "https://futures.kraken.com/trade/api-keys", quote: "USD", is_perp: true },
    Venue { slug: "bybit", name: "Bybit", kind: VenueKind::Global, creds: &["API Key", "Secret Key"], markets: "Spot and perpetual futures", sizing: "Base asset quantity", docs_url: "https://www.bybit.com/app/user/api-management", quote: "USDT", is_perp: false },
    Venue { slug: "okx", name: "OKX", kind: VenueKind::Global, creds: &["API Key", "Secret Key", "Passphrase"], markets: "Spot and perpetual swaps", sizing: "Base asset quantity", docs_url: "https://www.okx.com/account/my-api", quote: "USDT", is_perp: false },
    Venue { slug: "bitget", name: "Bitget", kind: VenueKind::Global, creds: &["API Key", "Secret Key", "Passphrase"], markets: "Spot and futures", sizing: "Base asset quantity", docs_url: "https://www.bitget.com/account/newapi", quote: "USDT", is_perp: false },
    Venue { slug: "kucoin", name: "KuCoin", kind: VenueKind::Breadth, creds: &["API Key", "Secret Key", "Passphrase"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.kucoin.com/account/api", quote: "USDT", is_perp: false },
    Venue { slug: "mexc", name: "MEXC", kind: VenueKind::Breadth, creds: &["API Key", "Secret Key"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.mexc.com/user/openapi", quote: "USDT", is_perp: false },
    Venue { slug: "coinex", name: "CoinEx", kind: VenueKind::Breadth, creds: &["Access ID", "Secret Key"], markets: "Spot", sizing: "Base asset quantity", docs_url: "https://www.coinex.com/apikey", quote: "USDT", is_perp: false },
    Venue { slug: "blofin", name: "BloFin", kind: VenueKind::Derivatives, creds: &["API Key", "Secret Key", "Passphrase"], markets: "USDT-M perpetual futures", sizing: "Contracts, not base units", docs_url: "https://blofin.com/account/apis", quote: "USDT", is_perp: true },
];

pub fn find_venue(slug: &str) -> Option<&'static Venue> {
    VENUES.iter().find(|venue| venue.slug == slug)
}

// ---------------------------------------------------------------------------
// Inventory exposed to the router / SSG / sitemap
// ---------------------------------------------------------------------------

pub fn asset_slugs() -> Vec<&'static str> {
    ASSETS.iter().map(|asset| asset.slug).collect()
}

pub fn venue_slugs() -> Vec<&'static str> {
    VENUES.iter().map(|venue| venue.slug).collect()
}

/// Assets that get a full per-venue page set. The rest still get their own
/// asset page and appear on venue pages — they just do not multiply out.
/// A cross page only earns its URL when the head term has enough demand to
/// support the long tail; below that it is a duplicate of the asset page.
const CROSS_ASSETS: &[&str] = &[
    "bitcoin", "ethereum", "solana", "xrp", "cardano", "dogecoin", "bnb", "avalanche", "chainlink",
    "polkadot", "litecoin", "stellar", "tron", "polygon",
];

/// Every `(asset, venue)` pair we prerender — the intersection of `CROSS_ASSETS`
/// with each asset's real venue availability, so no page claims a listing that
/// does not exist.
pub fn cross_pairs() -> Vec<(&'static str, &'static str)> {
    let mut pairs = Vec::new();
    for slug in CROSS_ASSETS {
        let Some(asset) = find_asset(slug) else { continue };
        for venue in asset.venues {
            if find_venue(venue).is_some() {
                pairs.push((asset.slug, *venue));
            }
        }
    }
    pairs
}

/// Whether `/trade/{asset}/{venue}` is a page that actually exists.
///
/// Only `CROSS_ASSETS` multiply out, so most `(asset, venue)` combinations have
/// no page. Linking to one anyway sends crawlers to the SPA fallback shell —
/// a soft 404 with no title, description or canonical. Callers must check this
/// before emitting a cross-page link and fall back to the venue or asset page.
pub fn has_cross_page(asset_slug: &str, venue_slug: &str) -> bool {
    CROSS_ASSETS.contains(&asset_slug)
        && find_asset(asset_slug)
            .map(|asset| asset.venues.contains(&venue_slug))
            .unwrap_or(false)
        && find_venue(venue_slug).is_some()
}

pub const COMPARISONS: &[&str] = &[
    "cryptohopper",
    "3commas",
    "bitsgap",
    "coinrule",
    "pionex",
    "wundertrading",
];

// ---------------------------------------------------------------------------
// Shared rendering helpers
// ---------------------------------------------------------------------------

const SEO_CSS: &str = r#"
    .eq-seo-shell { position: relative; overflow: hidden; padding: 6.5rem 0 5rem; }
    .eq-seo-inner { position: relative; z-index: 1; max-width: 1080px; }
    .eq-seo-eyebrow { display: inline-flex; align-items: center; gap: .45rem; color: var(--accent-green-light); background: rgba(0,182,133,.12); border: 1px solid rgba(0,182,133,.3); padding: .35rem .8rem; border-radius: 999px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; font-size: .75rem; }
    .eq-seo-h1 { color: var(--text-light); font-weight: 800; font-size: clamp(2.1rem, 4.4vw, 3.4rem); line-height: 1.06; margin: 1rem 0 .85rem; }
    .eq-seo-lede { color: var(--text-muted); font-size: 1.08rem; line-height: 1.7; max-width: 60rem; }
    .eq-seo-h2 { color: var(--text-light); font-weight: 700; font-size: clamp(1.4rem, 2.2vw, 1.85rem); margin: 2.75rem 0 .9rem; }
    .eq-seo-p { color: var(--text-muted); line-height: 1.75; max-width: 60rem; }
    .eq-seo-facts { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: .8rem; margin-top: 1.35rem; }
    .eq-seo-fact { background: rgba(255,255,255,.03); border: 1px solid var(--glass-border); border-radius: 12px; padding: .8rem .95rem; }
    .eq-seo-fact dt { color: rgba(255,255,255,.55); font-size: .72rem; text-transform: uppercase; letter-spacing: .08em; font-weight: 600; margin: 0; }
    .eq-seo-fact dd { color: var(--text-light); margin: .35rem 0 0; font-weight: 600; line-height: 1.45; }
    .eq-seo-fact a { color: var(--accent-green-light); text-decoration: none; }
    .eq-seo-chips { display: flex; flex-wrap: wrap; gap: .5rem; margin-top: 1.1rem; }
    .eq-seo-chip { display: inline-flex; align-items: center; gap: .4rem; color: var(--text-light); background: rgba(255,255,255,.04); border: 1px solid var(--glass-border); border-radius: 999px; padding: .42rem .85rem; font-size: .85rem; font-weight: 600; text-decoration: none; transition: border-color .15s ease, color .15s ease; }
    .eq-seo-chip:hover { color: var(--accent-green-light); border-color: rgba(0,182,133,.45); }
    .eq-seo-pillars { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: 1rem; margin-top: 1.6rem; }
    .eq-seo-pillar h3 { color: var(--text-light); font-size: 1.02rem; font-weight: 700; margin: 0 0 .4rem; }
    .eq-seo-pillar p { color: var(--text-muted); line-height: 1.65; margin: 0; font-size: .95rem; }
    .eq-seo-steps { color: var(--text-muted); line-height: 1.8; max-width: 60rem; padding-left: 1.15rem; }
    .eq-seo-steps li { margin-bottom: .5rem; }
    .eq-seo-verdicts { list-style: none; padding: 0; margin: 1.1rem 0 0; display: grid; gap: .7rem; }
    .eq-seo-verdicts li { color: var(--text-muted); line-height: 1.7; background: rgba(255,255,255,.025); border: 1px solid var(--glass-border); border-left: 3px solid rgba(0,182,133,.5); border-radius: 10px; padding: .8rem 1rem; }
    .eq-seo-faq { border: 1px solid var(--glass-border); border-radius: 12px; padding: .85rem 1rem; margin-bottom: .7rem; background: rgba(255,255,255,.02); }
    .eq-seo-faq summary { color: var(--text-light); font-weight: 700; cursor: pointer; }
    .eq-seo-faq p { color: var(--text-muted); line-height: 1.7; margin: .65rem 0 0; }
    .eq-seo-cta { display: flex; gap: .8rem; flex-wrap: wrap; margin: 1.8rem 0 0; }
    .eq-seo-note { color: rgba(255,255,255,.55); font-size: .86rem; line-height: 1.65; margin-top: 2.5rem; border-top: 1px solid var(--glass-border); padding-top: 1.1rem; max-width: 60rem; }
    .eq-seo-table { width: 100%; border-collapse: collapse; margin-top: 1.3rem; }
    .eq-seo-table th, .eq-seo-table td { text-align: left; padding: .75rem .85rem; border-bottom: 1px solid var(--glass-border); vertical-align: top; line-height: 1.6; }
    .eq-seo-table th { color: var(--text-light); font-weight: 700; font-size: .9rem; }
    .eq-seo-table td { color: var(--text-muted); font-size: .93rem; }
    .eq-seo-table td:first-child { color: var(--text-light); font-weight: 600; }
"#;

/// One `<dt>/<dd>` fact. Values are plain text except `docs`, which links out.
#[derive(Clone)]
struct Fact {
    label: &'static str,
    value: String,
    href: Option<&'static str>,
}

fn fact(label: &'static str, value: impl Into<String>) -> Fact {
    Fact { label, value: value.into(), href: None }
}

fn fact_link(label: &'static str, value: impl Into<String>, href: &'static str) -> Fact {
    Fact { label, value: value.into(), href: Some(href) }
}

fn facts_grid(facts: Vec<Fact>) -> Element {
    rsx! {
        dl { class: "eq-seo-facts",
            for item in facts {
                div { class: "eq-seo-fact",
                    dt { "{item.label}" }
                    dd {
                        match item.href {
                            Some(href) => rsx!( a { href: "{href}", rel: "nofollow noopener", target: "_blank", "{item.value}" } ),
                            None => rsx!( "{item.value}" ),
                        }
                    }
                }
            }
        }
    }
}

// --- FAQ content ------------------------------------------------------------------------
//
// Single source of truth, consumed by BOTH the rendered `<details>` blocks and
// the `FAQPage` JSON-LD emitted in `bin/ssg.rs`. Google requires FAQ structured
// data to match text visible on the page; generating the two independently
// meant the markup promised answers the page did not contain, which risks the
// rich result being dropped or a manual action against the whole property.

/// `(question, answer)` pairs for a per-asset page.
pub fn asset_faqs(lang: Language, asset: &Asset) -> Vec<(String, String)> {
    let subs = [("{asset}", asset.name), ("{symbol}", asset.symbol)];
    ["1", "2", "3"]
        .iter()
        .map(|n| {
            (
                fill(sl(lang, faq_key("faq.asset.q", n)), &subs),
                fill(sl(lang, faq_key("faq.asset.a", n)), &subs),
            )
        })
        .collect()
}

/// `(question, answer)` pairs for a per-venue page.
pub fn venue_faqs(lang: Language, venue: &Venue) -> Vec<(String, String)> {
    let subs = [("{venue}", venue.name)];
    ["1", "2", "3"]
        .iter()
        .map(|n| {
            (
                fill(sl(lang, faq_key("faq.venue.q", n)), &subs),
                fill(sl(lang, faq_key("faq.venue.a", n)), &subs),
            )
        })
        .collect()
}

/// `(question, answer)` pairs for an asset × venue page. These carry the venue's
/// real market, sizing and credential facts, which is what makes the page worth
/// having separately from its two parents.
pub fn cross_faqs(lang: Language, asset: &Asset, venue: &Venue) -> Vec<(String, String)> {
    let creds = venue.creds.join(", ");
    let subs = [
        ("{asset}", asset.name),
        ("{symbol}", asset.symbol),
        ("{venue}", venue.name),
        ("{markets}", venue.markets),
        ("{sizing}", venue.sizing),
        ("{creds}", creds.as_str()),
    ];
    ["1", "2", "3"]
        .iter()
        .map(|n| {
            (
                fill(sl(lang, faq_key("faq.cross.q", n)), &subs),
                fill(sl(lang, faq_key("faq.cross.a", n)), &subs),
            )
        })
        .collect()
}

/// `(question, answer)` pairs for a comparison page. English only, matching the
/// page body.
pub fn comparison_faqs(competitor: &Competitor) -> Vec<(String, String)> {
    let name = competitor.name;
    vec![
        (
            format!("Is EpochalQuant or {name} better for testing a strategy?"),
            format!("It depends on what you mean by testing. Both run backtests. The difference is what happens after: EpochalQuant runs rolling walk-forward validation on segments the optimizer never saw, applies a Deflated Sharpe correction for how many configurations you searched, and reports an explicit verdict that can be REJECTED. {name} does not document an equivalent. A single backtest that looks good is the normal outcome of searching enough parameters, which is exactly the failure walk-forward exists to expose."),
        ),
        (
            format!("Can I move from {name} to EpochalQuant?"),
            "There is no migration tool, and strategy formats are not compatible between platforms. In practice you would recreate the strategy here, run it through validation and paper mode, and connect the same exchange account with a fresh trade-only API key. Revoke the old key at the exchange when you are done.".to_string(),
        ),
        (
            "Does EpochalQuant promise better returns?".to_string(),
            "No, and we would not believe a platform that did. Our own research — roughly 3.5 million backtests — found that no price-indicator strategy we tested beat buy-and-hold out-of-sample, and we publish that finding rather than hiding it. What we sell is the tooling to find out whether your strategy holds up, and the honesty to tell you when it does not.".to_string(),
        ),
    ]
}

/// `sl` keys are `&'static str`, so the numbered FAQ keys are resolved through a
/// match rather than built with `format!`.
fn faq_key(prefix: &str, n: &str) -> &'static str {
    match (prefix, n) {
        ("faq.asset.q", "1") => "faq.asset.q1",
        ("faq.asset.a", "1") => "faq.asset.a1",
        ("faq.asset.q", "2") => "faq.asset.q2",
        ("faq.asset.a", "2") => "faq.asset.a2",
        ("faq.asset.q", "3") => "faq.asset.q3",
        ("faq.asset.a", "3") => "faq.asset.a3",
        ("faq.venue.q", "1") => "faq.venue.q1",
        ("faq.venue.a", "1") => "faq.venue.a1",
        ("faq.venue.q", "2") => "faq.venue.q2",
        ("faq.venue.a", "2") => "faq.venue.a2",
        ("faq.venue.q", "3") => "faq.venue.q3",
        ("faq.venue.a", "3") => "faq.venue.a3",
        ("faq.cross.q", "1") => "faq.cross.q1",
        ("faq.cross.a", "1") => "faq.cross.a1",
        ("faq.cross.q", "2") => "faq.cross.q2",
        ("faq.cross.a", "2") => "faq.cross.a2",
        ("faq.cross.q", "3") => "faq.cross.q3",
        ("faq.cross.a", "3") => "faq.cross.a3",
        _ => "",
    }
}

fn faq_list(faqs: Vec<(String, String)>) -> Element {
    rsx! {
        for (question, answer) in faqs {
            {faq_item(question, answer)}
        }
    }
}

fn faq_item(question: String, answer: String) -> Element {
    rsx! {
        details { class: "eq-seo-faq",
            summary { "{question}" }
            p { "{answer}" }
        }
    }
}

/// The three trust pillars, identical across page families by design — they are
/// the product promise, not filler, and they are a minority of each page.
fn pillars(lang: Language) -> Element {
    rsx! {
        div { class: "eq-seo-pillars",
            div { class: "eq-seo-pillar",
                h3 { { sl(lang, "pillar.test.title") } }
                p { { sl(lang, "pillar.test.body") } }
            }
            div { class: "eq-seo-pillar",
                h3 { { sl(lang, "pillar.custody.title") } }
                p { { sl(lang, "pillar.custody.body") } }
            }
            div { class: "eq-seo-pillar",
                h3 { { sl(lang, "pillar.risk.title") } }
                p { { sl(lang, "pillar.risk.body") } }
            }
        }
    }
}

/// Research verdicts for a leaf page, led by the note for this asset's class.
///
/// Deliberately a *subset*. The full six-verdict list lives once on the hub;
/// repeating all of it on 218 leaf pages would put ~200 words of identical text
/// on every one of them, which is the thin-content pattern these pages exist to
/// avoid. Each leaf shows the class-specific note, the one ratified edge where
/// the asset actually has a perpetual market, and the two verdicts that bear on
/// any strategy — then links to the rest.
///
/// `has_perps` gates funding fade: it trades the perpetual funding stream, so
/// showing it on a spot-only asset would be a claim we cannot support.
fn research_block(lang: Language, symbol: &str, has_perps: bool, class: AssetClass) -> Element {
    rsx! {
        h2 { class: "eq-seo-h2", { fill(sl(lang, "research.title"), &[("{symbol}", symbol)]) } }
        p { class: "eq-seo-p", { sl(lang, "research.body") } }
        ul { class: "eq-seo-verdicts",
            li { { class.research_fit(lang) } }
            if has_perps {
                li { { sl(lang, "research.fundingfade") } }
            }
            li { { sl(lang, "research.signal") } }
            li { { sl(lang, "research.shield") } }
        }
        p { class: "eq-seo-p", style: "margin-top: .9rem;",
            { sl(lang, "research.more") }
            " "
            Link {
                to: Route::TradeHubRoute { lang },
                style: "color: var(--accent-green-light); text-decoration: none; font-weight: 600;",
                { sl(lang, "cta.hub") }
            }
        }
    }
}

/// The complete verdict list, shown once on the hub.
fn research_block_full(lang: Language) -> Element {
    rsx! {
        h2 { class: "eq-seo-h2", { sl(lang, "research.hub.title") } }
        p { class: "eq-seo-p", { sl(lang, "research.body") } }
        ul { class: "eq-seo-verdicts",
            li { { sl(lang, "research.fundingfade") } }
            li { { sl(lang, "research.signal") } }
            li { { sl(lang, "research.grid") } }
            li { { sl(lang, "research.donchian") } }
            li { { sl(lang, "research.mm") } }
            li { { sl(lang, "research.shield") } }
        }
    }
}

fn disclaimer(lang: Language) -> Element {
    rsx! { p { class: "eq-seo-note", { sl(lang, "disclaimer") } } }
}

fn shell(lang: Language, badge: &'static str, h1: String, lede: String, body: Element) -> Element {
    rsx! {
        style { {SEO_CSS} }
        section { class: "gradient-bg eq-seo-shell",
            div { class: "legal-bg-orb legal-bg-orb-left" }
            div { class: "legal-bg-orb legal-bg-orb-right" }
            div { class: "container eq-seo-inner",
                span { class: "eq-seo-eyebrow", { sl(lang, badge) } }
                h1 { class: "eq-seo-h1", "{h1}" }
                p { class: "eq-seo-lede", "{lede}" }
                {body}
            }
        }
    }
}

fn primary_ctas(lang: Language) -> Element {
    rsx! {
        div { class: "eq-seo-cta",
            Link { class: "btn btn-primary", to: Route::RegisterRoute { lang }, { sl(lang, "cta.start") } }
            Link { class: "btn btn-outline-custom", to: Route::BrokerApiGuideRoute { lang }, { sl(lang, "cta.connect") } }
            Link { class: "btn btn-outline-custom", to: Route::PricingRoute { lang }, { sl(lang, "cta.pricing") } }
        }
    }
}

/// Example symbol for an asset on a venue, e.g. `SOL/USDT`.
fn pair_for(asset: &Asset, venue: &Venue) -> String {
    format!("{}/{}", asset.symbol, venue.quote)
}

fn venue_names(slugs: &[&str]) -> String {
    let names: Vec<&str> = slugs.iter().filter_map(|s| find_venue(s)).map(|v| v.name).collect();
    names.join(", ")
}

// ---------------------------------------------------------------------------
// Pages
// ---------------------------------------------------------------------------

/// `/{lang}/trade/{asset}` — the "trade SOL" intent.
#[component]
pub fn TradeAssetPage(lang: Language, asset: String) -> Element {
    let Some(data) = find_asset(&asset) else {
        return rsx!( TradeHubPage { lang } );
    };

    let seo_content = trade_asset_seo(lang, data);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let symbol = data.symbol;
    let subs = [("{asset}", data.name), ("{symbol}", symbol)];
    let perp_venues: Vec<&str> = data.venues.iter().copied()
        .filter(|slug| find_venue(slug).map(|v| v.is_perp).unwrap_or(false))
        .collect();
    let has_perps = !perp_venues.is_empty();
    let perps_value = if has_perps {
        fill(sl(lang, "value.perp_venues"), &[("{list}", &venue_names(&perp_venues))])
    } else {
        sl(lang, "value.no").to_string()
    };
    let quotes: Vec<String> = ["USDT", "USD"].iter().map(|q| format!("{symbol}/{q}")).collect();
    let example_pair = format!("{symbol}/USDT");

    let body = rsx! {
        {pillars(lang)}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "asset.facts"), &subs) } }
        {facts_grid(vec![
            fact(sl(lang, "label.ticker"), symbol),
            fact(sl(lang, "label.network"), data.network),
            fact(sl(lang, "label.launched"), data.launched),
            fact(sl(lang, "label.class"), data.class.name(lang)),
            fact(sl(lang, "label.quotes"), quotes.join(" · ")),
            fact(sl(lang, "label.perps"), perps_value),
        ])}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "asset.class.title"), &subs) } }
        p { class: "eq-seo-p", { data.class.body(lang) } }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "asset.where.title"), &subs) } }
        p { class: "eq-seo-p", { sl(lang, "asset.where.body") } }
        div { class: "eq-seo-chips",
            for venue_slug in data.venues.iter() {
                if let Some(venue) = find_venue(venue_slug) {
                    // Only this asset's prerendered combinations get a cross-page
                    // link; the rest point at the venue page, which does exist.
                    if has_cross_page(data.slug, venue.slug) {
                        Link {
                            class: "eq-seo-chip",
                            to: Route::TradeSeoRoute { lang, asset: data.slug.to_string(), exchange: venue.slug.to_string() },
                            "{symbol} · {venue.name}"
                        }
                    } else {
                        Link {
                            class: "eq-seo-chip",
                            to: Route::TradeVenueRoute { lang, exchange: venue.slug.to_string() },
                            "{venue.name}"
                        }
                    }
                }
            }
        }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "steps.title"), &subs) } }
        ol { class: "eq-seo-steps",
            li { { fill(sl(lang, "step.1.generic"), &subs) } }
            li { { fill(sl(lang, "step.2"), &[("{pair}", example_pair.as_str())]) } }
            li { { sl(lang, "step.3") } }
            li { { sl(lang, "step.4") } }
        }

        {research_block(lang, symbol, has_perps, data.class)}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "faq.title"), &subs) } }
        {faq_list(asset_faqs(lang, data))}

        h2 { class: "eq-seo-h2", { sl(lang, "related.assets") } }
        div { class: "eq-seo-chips",
            for other in ASSETS.iter().filter(|a| a.slug != data.slug).take(14) {
                Link {
                    class: "eq-seo-chip",
                    to: Route::TradeAssetRoute { lang, asset: other.slug.to_string() },
                    "{other.symbol}"
                }
            }
            Link { class: "eq-seo-chip", to: Route::TradeHubRoute { lang }, { sl(lang, "cta.hub") } }
        }

        {primary_ctas(lang)}
        {disclaimer(lang)}
    };

    shell(
        lang,
        "badge.asset",
        fill(sl(lang, "asset.h1"), &subs),
        fill(sl(lang, "asset.lede"), &subs),
        body,
    )
}

/// `/{lang}/trade-on/{venue}` — the "trade on OKX" intent.
#[component]
pub fn TradeVenuePage(lang: Language, exchange: String) -> Element {
    let Some(data) = find_venue(&exchange) else {
        return rsx!( TradeHubPage { lang } );
    };

    let seo_content = trade_venue_seo(lang, data);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let subs = [("{venue}", data.name)];
    let listed: Vec<&'static Asset> = ASSETS
        .iter()
        .filter(|asset| asset.venues.contains(&data.slug))
        .collect();
    let example_pair = listed
        .first()
        .map(|asset| pair_for(asset, data))
        .unwrap_or_else(|| format!("BTC/{}", data.quote));

    let body = rsx! {
        {pillars(lang)}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "venue.facts"), &subs) } }
        {facts_grid(vec![
            fact(sl(lang, "label.venue_kind"), data.kind.name(lang)),
            fact(sl(lang, "label.markets"), data.markets),
            fact(sl(lang, "label.creds"), data.creds.join(" · ")),
            fact(sl(lang, "label.sizing"), data.sizing),
            fact(sl(lang, "label.pair"), example_pair.clone()),
            fact_link(sl(lang, "label.docs"), data.name, data.docs_url),
        ])}

        p { class: "eq-seo-p", style: "margin-top: 1.1rem;", { data.kind.body(lang) } }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "venue.what.title"), &subs) } }
        p { class: "eq-seo-p", { fill(sl(lang, "venue.what.body"), &subs) } }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "steps.title_venue"), &subs) } }
        ol { class: "eq-seo-steps",
            li { { fill(sl(lang, "step.1.cex"), &subs) } }
            li { { fill(sl(lang, "step.2"), &[("{pair}", example_pair.as_str())]) } }
            li { { sl(lang, "step.3") } }
            li { { sl(lang, "step.4") } }
        }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "venue.assets.title"), &subs) } }
        p { class: "eq-seo-p", { fill(sl(lang, "venue.assets.body"), &subs) } }
        div { class: "eq-seo-chips",
            for asset in listed.iter() {
                if has_cross_page(asset.slug, data.slug) {
                    Link {
                        class: "eq-seo-chip",
                        to: Route::TradeSeoRoute { lang, asset: asset.slug.to_string(), exchange: data.slug.to_string() },
                        "{asset.symbol} · {data.name}"
                    }
                } else {
                    Link {
                        class: "eq-seo-chip",
                        to: Route::TradeAssetRoute { lang, asset: asset.slug.to_string() },
                        "{asset.symbol} · {asset.name}"
                    }
                }
            }
        }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "faq.title_venue"), &subs) } }
        {faq_list(venue_faqs(lang, data))}

        h2 { class: "eq-seo-h2", { sl(lang, "related.venues") } }
        div { class: "eq-seo-chips",
            for other in VENUES.iter().filter(|v| v.slug != data.slug) {
                Link {
                    class: "eq-seo-chip",
                    to: Route::TradeVenueRoute { lang, exchange: other.slug.to_string() },
                    "{other.name}"
                }
            }
            Link { class: "eq-seo-chip", to: Route::TradeHubRoute { lang }, { sl(lang, "cta.hub") } }
        }

        {primary_ctas(lang)}
        {disclaimer(lang)}
    };

    shell(
        lang,
        "badge.venue",
        fill(sl(lang, "venue.h1"), &subs),
        fill(sl(lang, "venue.lede"), &subs),
        body,
    )
}

/// `/{lang}/trade/{asset}/{venue}` — the long-tail "trade SOL on OKX" intent.
/// URL shape is unchanged from the previous revision so live links keep working.
#[component]
pub fn TradeSeoPage(lang: Language, asset: String, exchange: String) -> Element {
    let (Some(asset_data), Some(venue_data)) = (find_asset(&asset), find_venue(&exchange)) else {
        return rsx!( TradeHubPage { lang } );
    };

    let seo_content = trade_seo(lang, asset_data, venue_data);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let symbol = asset_data.symbol;
    let pair = pair_for(asset_data, venue_data);
    let subs = [
        ("{asset}", asset_data.name),
        ("{symbol}", symbol),
        ("{venue}", venue_data.name),
    ];

    let body = rsx! {
        {pillars(lang)}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "cross.facts"), &subs) } }
        {facts_grid(vec![
            fact(sl(lang, "label.pair"), pair.clone()),
            fact(sl(lang, "label.markets"), venue_data.markets),
            fact(sl(lang, "label.creds"), venue_data.creds.join(" · ")),
            fact(sl(lang, "label.sizing"), venue_data.sizing),
            fact(sl(lang, "label.class"), asset_data.class.name(lang)),
            fact_link(sl(lang, "label.docs"), venue_data.name, venue_data.docs_url),
        ])}

        p { class: "eq-seo-p", style: "margin-top: 1.1rem;", { venue_data.kind.body(lang) } }

        h2 { class: "eq-seo-h2", { fill(sl(lang, "steps.title"), &subs) } }
        ol { class: "eq-seo-steps",
            li { { fill(sl(lang, "step.1.cex"), &subs) } }
            li { { fill(sl(lang, "step.2"), &[("{pair}", pair.as_str())]) } }
            li { { sl(lang, "step.3") } }
            li { { sl(lang, "step.4") } }
        }

        {research_block(lang, symbol, venue_data.is_perp, asset_data.class)}

        h2 { class: "eq-seo-h2", { fill(sl(lang, "faq.title"), &subs) } }
        {faq_list(cross_faqs(lang, asset_data, venue_data))}

        h2 { class: "eq-seo-h2", { sl(lang, "related.title") } }
        div { class: "eq-seo-chips",
            Link {
                class: "eq-seo-chip",
                to: Route::TradeAssetRoute { lang, asset: asset_data.slug.to_string() },
                "{symbol}"
            }
            Link {
                class: "eq-seo-chip",
                to: Route::TradeVenueRoute { lang, exchange: venue_data.slug.to_string() },
                "{venue_data.name}"
            }
            for other in asset_data.venues.iter().filter(|slug| **slug != venue_data.slug).take(7) {
                if has_cross_page(asset_data.slug, other) {
                    if let Some(venue) = find_venue(other) {
                        Link {
                            class: "eq-seo-chip",
                            to: Route::TradeSeoRoute { lang, asset: asset_data.slug.to_string(), exchange: venue.slug.to_string() },
                            "{symbol} · {venue.name}"
                        }
                    }
                }
            }
        }

        {primary_ctas(lang)}
        {disclaimer(lang)}
    };

    shell(
        lang,
        "badge.asset",
        fill(sl(lang, "cross.h1"), &subs),
        fill(sl(lang, "cross.lede"), &subs),
        body,
    )
}

/// `/{lang}/trade` — index for the whole family. Without it the ~200 leaf pages
/// have no crawl path from the site and no page competes for the head term.
#[component]
pub fn TradeHubPage(lang: Language) -> Element {
    let seo_content = trade_hub_seo(lang);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let body = rsx! {
        {pillars(lang)}

        h2 { class: "eq-seo-h2", { sl(lang, "hub.assets.title") } }
        div { class: "eq-seo-chips",
            for asset in ASSETS.iter() {
                Link {
                    class: "eq-seo-chip",
                    to: Route::TradeAssetRoute { lang, asset: asset.slug.to_string() },
                    "{asset.symbol} · {asset.name}"
                }
            }
        }

        h2 { class: "eq-seo-h2", { sl(lang, "hub.venues.title") } }
        div { class: "eq-seo-chips",
            for venue in VENUES.iter() {
                Link {
                    class: "eq-seo-chip",
                    to: Route::TradeVenueRoute { lang, exchange: venue.slug.to_string() },
                    "{venue.name}"
                }
            }
        }

        h2 { class: "eq-seo-h2", { sl(lang, "hub.cross.title") } }
        div { class: "eq-seo-chips",
            for (asset_slug, venue_slug) in cross_pairs() {
                if let (Some(asset), Some(venue)) = (find_asset(asset_slug), find_venue(venue_slug)) {
                    Link {
                        class: "eq-seo-chip",
                        to: Route::TradeSeoRoute { lang, asset: asset.slug.to_string(), exchange: venue.slug.to_string() },
                        "{asset.symbol} · {venue.name}"
                    }
                }
            }
        }

        {research_block_full(lang)}

        p { class: "eq-seo-p", style: "margin-top: 2rem;", { sl(lang, "hub.compare.cta") } }
        div { class: "eq-seo-chips",
            for competitor in COMPARISONS.iter() {
                // Comparison pages exist in English only, so link to the en-us
                // copy from every locale rather than to a URL with no page.
                Link {
                    class: "eq-seo-chip",
                    to: Route::ComparisonSeoRoute { lang: Language::EnUs, competitor: (*competitor).to_string() },
                    "vs {competitor_name(competitor)}"
                }
            }
        }

        {primary_ctas(lang)}
        {disclaimer(lang)}
    };

    shell(
        lang,
        "badge.hub",
        sl(lang, "hub.h1").to_string(),
        sl(lang, "hub.lede").to_string(),
        body,
    )
}

// ---------------------------------------------------------------------------
// Competitor comparisons
// ---------------------------------------------------------------------------
//
// English only. These pages are argument, not data — a machine-translated
// argument reads worse than no page, and comparison-intent search for this
// category is overwhelmingly English. `comparison_seo` therefore emits an
// en-US canonical with no locale alternates, and the SSG only prerenders the
// en-us copies.

/// Where each competitor genuinely wins. Conceding this is the point: a
/// comparison page that claims a clean sweep reads as marketing and converts
/// like marketing. It is also just true — see `docs/POSITIONING.md`.
pub struct Competitor {
    pub slug: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub model: &'static str,
    /// One paragraph, in their favour.
    pub strength: &'static str,
    /// Who should pick them over us, stated plainly.
    pub pick_them_if: &'static str,
    /// What we do that they do not.
    pub difference: &'static str,
    pub rows: &'static [Row],
}

pub struct Row {
    pub axis: &'static str,
    pub ours: &'static str,
    pub theirs: &'static str,
}

/// Shared rows describing our side. Written once so a product change updates
/// every comparison page at the same time.
const OUR_WALKFORWARD: &str = "Rolling multi-fold walk-forward on data the optimizer never saw — free on every plan";
const OUR_VERDICT: &str = "Yes — reports an explicit APPROVED / REJECTED / NEEDS MORE DATA verdict";
const OUR_MC: &str = "Yes, free tier included";
const OUR_DSR: &str = "Yes — Deflated Sharpe corrects for how many configurations were searched";
const OUR_VENUES: &str = "12 exchange adapters covering spot and USDT-M perpetuals";
const OUR_CUSTODY: &str = "Funds stay on your exchange; encrypted trade-only API keys";
const OUR_ENTRY: &str = "Free tier, then $14.70/mo";

const COMPETITORS: &[Competitor] = &[
    Competitor {
        slug: "cryptohopper",
        name: "Cryptohopper",
        url: "https://www.cryptohopper.com/",
        model: "Cloud SaaS, subscription tiers",
        strength: "Cryptohopper runs the largest marketplace in the category. If you want to buy a signal feed, rent a template, or copy someone else's configuration rather than build your own, nothing else here comes close on selection. Its exchange coverage is broad and its cloud execution has years of production behind it.",
        pick_them_if: "you want a marketplace of ready-made bots and signal providers, and you are comfortable trusting a strategy you did not validate yourself.",
        difference: "We do not sell strategies, and we do not have a marketplace of profitable-looking templates — because we could not validate the ones we built ourselves. What we sell is the test that tells you whether a strategy holds up on data it was never tuned on, and a verdict engine that will tell you the answer is no.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Backtesting; rolling out-of-sample validation not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Multiple-testing correction", ours: OUR_DSR, theirs: "Not documented" },
            Row { axis: "Strategy marketplace", ours: "Marketplace exists; we do not publish validated-profitable presets", theirs: "Yes — the largest in the category" },
            Row { axis: "Market making & arbitrage", ours: "Market making ships, and our own testing says it loses before fees", theirs: "Included on the top subscription tier" },
            Row { axis: "Exchange connections", ours: OUR_VENUES, theirs: "Broad exchange list" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "API keys; funds stay on your exchange" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "Tiered subscription; top tier around $107.50/mo at time of review" },
        ],
    },
    Competitor {
        slug: "3commas",
        name: "3Commas",
        url: "https://3commas.io/",
        model: "Cloud SaaS, subscription tiers",
        strength: "3Commas has the most refined manual-plus-automated hybrid in the category. SmartTrade — placing an order with a stop-loss and multiple take-profit targets attached, across exchanges, from one terminal — is genuinely good, and its DCA bot presets are the reference implementation everyone else copies.",
        pick_them_if: "you mostly trade manually and want a better terminal with automation attached, rather than a research platform that happens to execute.",
        difference: "3Commas is built around the trade. We are built around the question of whether the strategy behind the trade survives contact with data it has not seen. If you already know what you want to run, their terminal is more comfortable. If you want to find out whether it works first, that is the part we built.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Backtesting; rolling out-of-sample validation not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Manual trading terminal", ours: "Automation-first; no comparable manual terminal", theirs: "SmartTrade — the strongest in the category" },
            Row { axis: "DCA / grid presets", ours: "Grid ships; our testing rates it weak, not a validated edge", theirs: "Extensive, well-documented presets" },
            Row { axis: "Futures / perpetuals", ours: "Included, paper-first by default", theirs: "Requires a paid plan — around $50/mo at time of review" },
            Row { axis: "Exchange connections", ours: OUR_VENUES, theirs: "Broad exchange list" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "API keys; funds stay on your exchange" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "Free tier without live futures; paid tiers above it" },
        ],
    },
    Competitor {
        slug: "bitsgap",
        name: "Bitsgap",
        url: "https://bitsgap.com/",
        model: "Cloud SaaS, subscription tiers",
        strength: "Bitsgap's grid bot is the most polished implementation of that specific idea anywhere, and its demo mode lets you watch one run against live prices before you fund it. If a grid is what you want, the setup experience is hard to beat.",
        pick_them_if: "you specifically want grid and DCA bots with the least friction, and you are not looking to validate anything beyond the built-in backtest.",
        difference: "We ship a grid bot too — and then we tell you that in our testing it did not clear the bar we set for calling something an edge. That is an uncomfortable thing to put on a product page, and it is the whole difference between the two platforms.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Backtesting; rolling out-of-sample validation not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "Grid bot", ours: "Ships; rated weak by our own research", theirs: "Best-in-class setup experience" },
            Row { axis: "Paper / demo mode", ours: "Yes — paper-first is the default", theirs: "Yes, demo mode against live prices" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Exchange connections", ours: OUR_VENUES, theirs: "Broad exchange list" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "API keys; funds stay on your exchange" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "Tiered subscription; check current pricing" },
        ],
    },
    Competitor {
        slug: "coinrule",
        name: "Coinrule",
        url: "https://coinrule.com/",
        model: "Cloud SaaS, no-code rule builder",
        strength: "Coinrule is the easiest way to express a trading rule without writing anything. Its if-this-then-that builder and template library get a non-programmer from idea to running automation faster than any other tool in the category, and the free plan is genuinely usable.",
        pick_them_if: "you want to automate a simple, specific rule — take profit at a level, ladder into a dip — and you have no interest in the statistics underneath.",
        difference: "The rule builder is the easy part of this problem. The hard part is that a rule which looks good on the chart you built it against usually falls apart on the next twelve months of data. We put that test in front of you before you deploy, and we let it say no.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Backtesting; rolling out-of-sample validation not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "No-code rule builder", ours: "Guided strategy wizard plus JSON configuration", theirs: "Best-in-class if-this-then-that builder" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Futures / perpetuals", ours: "Included, paper-first by default", theirs: "Primarily spot" },
            Row { axis: "Exchange connections", ours: OUR_VENUES, theirs: "Broad exchange list" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "API keys; funds stay on your exchange" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "Free plan with limited rules; paid tiers above it" },
        ],
    },
    Competitor {
        slug: "pionex",
        name: "Pionex",
        url: "https://www.pionex.com/",
        model: "Exchange with built-in bots",
        strength: "Pionex is not a bot platform you connect to an exchange — it is an exchange with the bots built in, and it does not charge a separate software subscription. For running a grid bot at low cost, that is the cheapest structure available, and there is no API key to configure because there is no third party.",
        pick_them_if: "you want the lowest total cost for a simple bot and you are willing to hold your funds on Pionex itself to get it.",
        difference: "The trade-off is custody and choice. Your coins live on Pionex, you trade only Pionex's markets, and you run the bots Pionex wrote. We connect to the exchange you already chose, hold no funds, and let you build and validate your own strategy rather than picking from a fixed menu.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "Funds are held on Pionex — it is the exchange" },
            Row { axis: "Exchange choice", ours: OUR_VENUES, theirs: "Pionex markets only" },
            Row { axis: "Built-in bots", ours: "Configurable strategies you build and validate", theirs: "Large library of preconfigured bots" },
            Row { axis: "Custom strategies", ours: "Yes — full configuration and JSON import", theirs: "Limited to the provided bot types" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "No separate software subscription; you pay trading fees" },
        ],
    },
    Competitor {
        slug: "wundertrading",
        name: "WunderTrading",
        url: "https://wundertrading.com/",
        model: "Cloud SaaS, TradingView-driven",
        strength: "WunderTrading is the shortest path from a TradingView Pine script to a live order. If your signal already exists as a TradingView alert, its webhook integration turns that into automated execution with very little in between, and its copy-trading marketplace is well developed.",
        pick_them_if: "your strategy already lives in TradingView and you want execution attached to it rather than a second place to develop strategies.",
        difference: "We accept TradingView webhooks too, but we would rather you ran the signal through walk-forward validation first. A Pine script that looks good on the visible chart is precisely the case our verdict engine exists to catch — the alert firing is not evidence that the rule generalizes.",
        rows: &[
            Row { axis: "Rolling walk-forward validation", ours: OUR_WALKFORWARD, theirs: "Not documented" },
            Row { axis: "Explicit rejection verdict", ours: OUR_VERDICT, theirs: "Not documented" },
            Row { axis: "TradingView webhooks", ours: "Supported inbound", theirs: "Core of the product" },
            Row { axis: "Copy trading", ours: "Not offered — removed for compliance positioning", theirs: "Developed marketplace" },
            Row { axis: "Monte Carlo simulation", ours: OUR_MC, theirs: "Not documented" },
            Row { axis: "Exchange connections", ours: OUR_VENUES, theirs: "Broad exchange list" },
            Row { axis: "Custody", ours: OUR_CUSTODY, theirs: "API keys; funds stay on your exchange" },
            Row { axis: "Entry price", ours: OUR_ENTRY, theirs: "Tiered subscription; check current pricing" },
        ],
    },
];

pub fn find_competitor(slug: &str) -> Option<&'static Competitor> {
    COMPETITORS.iter().find(|competitor| competitor.slug == slug)
}

pub fn competitor_name(slug: &str) -> &'static str {
    find_competitor(slug).map(|c| c.name).unwrap_or("this platform")
}

/// Reviewed date, shown on every comparison page. Competitor pricing and
/// features move; an undated comparison quietly becomes a false one.
pub const COMPARISON_REVIEWED: &str = "August 2026";

#[component]
pub fn ComparisonSeoPage(lang: Language, competitor: String) -> Element {
    let Some(data) = find_competitor(&competitor) else {
        return rsx!( CompareHubPage { lang } );
    };

    let seo_content = comparison_seo(lang, data);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let name = data.name;

    let body = rsx! {
        h2 { class: "eq-seo-h2", "What {name} is good at" }
        p { class: "eq-seo-p", "{data.strength}" }
        p { class: "eq-seo-p", style: "margin-top: .9rem;",
            strong { style: "color: var(--text-light);", "Choose {name} if " }
            "{data.pick_them_if}"
        }

        h2 { class: "eq-seo-h2", "Where EpochalQuant is different" }
        p { class: "eq-seo-p", "{data.difference}" }

        h2 { class: "eq-seo-h2", "EpochalQuant vs {name}, line by line" }
        div { class: "table-responsive",
            table { class: "eq-seo-table",
                thead {
                    tr {
                        th { "Decision area" }
                        th { "EpochalQuant" }
                        th { "{name}" }
                    }
                }
                tbody {
                    for row in data.rows.iter() {
                        tr {
                            td { "{row.axis}" }
                            td { "{row.ours}" }
                            td { "{row.theirs}" }
                        }
                    }
                }
            }
        }

        h2 { class: "eq-seo-h2", "Questions worth asking either platform" }
        {faq_list(comparison_faqs(data))}

        h2 { class: "eq-seo-h2", "Other comparisons" }
        div { class: "eq-seo-chips",
            for other in COMPETITORS.iter().filter(|c| c.slug != data.slug) {
                Link {
                    class: "eq-seo-chip",
                    to: Route::ComparisonSeoRoute { lang, competitor: other.slug.to_string() },
                    "vs {other.name}"
                }
            }
            Link { class: "eq-seo-chip", to: Route::TradeHubRoute { lang }, { sl(lang, "cta.hub") } }
        }

        div { class: "eq-seo-cta",
            Link { class: "btn btn-primary", to: Route::RegisterRoute { lang }, "Try EpochalQuant free" }
            Link { class: "btn btn-outline-custom", to: Route::BeginnerGuideRoute { lang }, { sl(lang, "cta.beginner") } }
            Link { class: "btn btn-outline-custom", to: Route::PricingRoute { lang }, { sl(lang, "cta.pricing") } }
        }

        p { class: "eq-seo-note",
            "Comparison reviewed {COMPARISON_REVIEWED} against {name}'s public documentation and pricing pages ("
            a { href: "{data.url}", rel: "nofollow noopener", target: "_blank", style: "color: var(--accent-green-light);", "{data.url}" }
            "). \"Not documented\" means we could not find the capability described in their public material at that time — not that it is impossible on their platform. Features, pricing and exchange support change; confirm current details with each vendor. This is an independent comparison by EpochalQuant, not an endorsement by or affiliation with {name}. "
            { sl(lang, "disclaimer") }
        }
    };

    shell(
        lang,
        "badge.hub",
        format!("EpochalQuant vs {name}"),
        format!("An honest side-by-side for traders choosing an automated crypto trading platform — including where {name} is the better pick. {model}.", model = data.model),
        body,
    )
}

/// `/{lang}/compare` — index of the comparison set.
#[component]
pub fn CompareHubPage(lang: Language) -> Element {
    let seo_content = compare_hub_seo(lang);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let body = rsx! {
        h2 { class: "eq-seo-h2", "Head-to-head breakdowns" }
        div { class: "table-responsive",
            table { class: "eq-seo-table",
                thead {
                    tr {
                        th { "Platform" }
                        th { "Model" }
                        th { "Where it wins" }
                    }
                }
                tbody {
                    for competitor in COMPETITORS.iter() {
                        tr {
                            td {
                                Link {
                                    to: Route::ComparisonSeoRoute { lang, competitor: competitor.slug.to_string() },
                                    style: "color: var(--accent-green-light); text-decoration: none;",
                                    "EpochalQuant vs {competitor.name}"
                                }
                            }
                            td { "{competitor.model}" }
                            td { "{competitor.pick_them_if}" }
                        }
                    }
                }
            }
        }

        h2 { class: "eq-seo-h2", "What we compare on" }
        p { class: "eq-seo-p",
            "Every comparison here leads with what the other platform does better, because most of them do something better. The axis we consistently differ on is validation: whether the platform will run your strategy against data its optimizer never saw, correct for how many configurations you searched, and then tell you the answer is no. That is the test we made free on every plan, and it is the one that stopped us from shipping a catalog of profitable-looking presets."
        }

        div { class: "eq-seo-cta",
            Link { class: "btn btn-primary", to: Route::RegisterRoute { lang }, "Try EpochalQuant free" }
            Link { class: "btn btn-outline-custom", to: Route::TradeHubRoute { lang }, { sl(lang, "cta.hub") } }
            Link { class: "btn btn-outline-custom", to: Route::PricingRoute { lang }, { sl(lang, "cta.pricing") } }
        }

        p { class: "eq-seo-note",
            "Comparisons reviewed {COMPARISON_REVIEWED} against each vendor's public documentation and pricing. Features and pricing change; confirm current details with each vendor. These are independent comparisons by EpochalQuant, with no endorsement by or affiliation with the platforms named. "
            { sl(lang, "disclaimer") }
        }
    };

    shell(
        lang,
        "badge.hub",
        "EpochalQuant compared with other crypto trading platforms".to_string(),
        "Side-by-side breakdowns against the platforms people evaluate alongside us — each one leading with what the other does better.".to_string(),
        body,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn slugs_are_unique() {
        let assets: HashSet<_> = ASSETS.iter().map(|a| a.slug).collect();
        assert_eq!(assets.len(), ASSETS.len(), "duplicate asset slug");
        let venues: HashSet<_> = VENUES.iter().map(|v| v.slug).collect();
        assert_eq!(venues.len(), VENUES.len(), "duplicate venue slug");
        let competitors: HashSet<_> = COMPETITORS.iter().map(|c| c.slug).collect();
        assert_eq!(competitors.len(), COMPETITORS.len(), "duplicate competitor slug");
    }

    /// A venue slug in an asset's availability list that does not resolve would
    /// silently drop that venue from the page and from the prerender list.
    #[test]
    fn asset_venue_lists_resolve() {
        for asset in ASSETS {
            for slug in asset.venues {
                assert!(
                    find_venue(slug).is_some(),
                    "asset {} lists unknown venue {slug}",
                    asset.slug
                );
            }
        }
    }

    /// Tickers carry the search intent and are what broke last time: the ticker
    /// must be uppercase and must not be the title-cased slug.
    #[test]
    fn symbols_are_uppercase_tickers() {
        for asset in ASSETS {
            assert_eq!(
                asset.symbol,
                asset.symbol.to_uppercase(),
                "{} symbol is not an uppercase ticker",
                asset.slug
            );
            assert!(!asset.symbol.is_empty() && !asset.name.is_empty());
        }
    }

    /// `COMPARISONS` drives both the router and the prerender loop; a slug with
    /// no `Competitor` behind it would render the hub instead of a comparison.
    #[test]
    fn comparison_slugs_resolve() {
        for slug in COMPARISONS {
            assert!(find_competitor(slug).is_some(), "no competitor for {slug}");
        }
    }

    /// Every pair we prerender must also be one the pages are allowed to link
    /// to, and vice versa — otherwise pages link at URLs with no file behind
    /// them (a soft 404) or we prerender pages nothing links to.
    #[test]
    fn cross_pairs_and_link_guard_agree() {
        for (asset, venue) in cross_pairs() {
            assert!(
                has_cross_page(asset, venue),
                "prerendered /trade/{asset}/{venue} but the link guard rejects it"
            );
        }
        for asset in ASSETS {
            for venue in VENUES {
                if has_cross_page(asset.slug, venue.slug) {
                    assert!(
                        cross_pairs().contains(&(asset.slug, venue.slug)),
                        "link guard allows /trade/{}/{} but it is never prerendered",
                        asset.slug,
                        venue.slug
                    );
                }
            }
        }
    }

    /// Copy lookups fall back to `""` on a missing key, which renders as an
    /// empty heading rather than failing the build. Check every key the pages
    /// actually read, in every language.
    #[test]
    fn copy_keys_resolve_in_every_language() {
        const KEYS: &[&str] = &[
            "badge.asset", "badge.venue", "badge.hub",
            "asset.h1", "asset.lede", "asset.facts", "asset.where.title", "asset.where.body",
            "asset.class.title",
            "venue.h1", "venue.lede", "venue.facts", "venue.what.title", "venue.what.body",
            "venue.assets.title", "venue.assets.body",
            "cross.h1", "cross.lede", "cross.facts",
            "hub.h1", "hub.lede", "hub.assets.title", "hub.venues.title", "hub.cross.title",
            "hub.compare.cta",
            "label.ticker", "label.network", "label.launched", "label.class", "label.quotes",
            "label.perps", "label.markets", "label.creds", "label.sizing", "label.docs",
            "label.pair", "label.venue_kind",
            "value.no", "value.perp_venues",
            "pillar.test.title", "pillar.test.body", "pillar.custody.title", "pillar.custody.body",
            "pillar.risk.title", "pillar.risk.body",
            "steps.title", "steps.title_venue", "step.1.cex", "step.1.generic", "step.2",
            "step.3", "step.4",
            "research.title", "research.body", "research.hub.title", "research.more",
            "research.fundingfade", "research.signal", "research.grid", "research.mm",
            "research.donchian", "research.shield",
            "faq.title", "faq.title_venue",
            "faq.asset.q1", "faq.asset.a1", "faq.asset.q2", "faq.asset.a2", "faq.asset.q3",
            "faq.asset.a3",
            "faq.venue.q1", "faq.venue.a1", "faq.venue.q2", "faq.venue.a2", "faq.venue.q3",
            "faq.venue.a3",
            "faq.cross.q1", "faq.cross.a1", "faq.cross.q2", "faq.cross.a2", "faq.cross.q3",
            "faq.cross.a3",
            "related.title", "related.assets", "related.venues",
            "cta.start", "cta.connect", "cta.pricing", "cta.hub", "cta.beginner",
            "disclaimer",
        ];
        for lang in [Language::EnUs, Language::PtBr, Language::Es] {
            for key in KEYS {
                assert!(!sl(lang, key).is_empty(), "missing copy for {key} in {lang:?}");
            }
            for class in [
                AssetClass::L1, AssetClass::Pow, AssetClass::L2, AssetClass::DeFi,
                AssetClass::Meme, AssetClass::Infra, AssetClass::Payments,
            ] {
                assert!(!class.name(lang).is_empty());
                assert!(!class.body(lang).is_empty());
                assert!(!class.research_fit(lang).is_empty());
            }
            for kind in [
                VenueKind::Global, VenueKind::Regulated, VenueKind::Derivatives, VenueKind::Breadth,
            ] {
                assert!(!kind.name(lang).is_empty());
                assert!(!kind.body(lang).is_empty());
            }
        }
    }

    /// Google requires FAQ structured data to match text visible on the page.
    /// Both sides read these builders, so the only way they can drift is if a
    /// builder returns a placeholder that never got substituted.
    #[test]
    fn faq_builders_substitute_every_placeholder() {
        let asset = find_asset("solana").expect("solana");
        let venue = find_venue("blofin").expect("blofin");
        for lang in [Language::EnUs, Language::PtBr, Language::Es] {
            let sets = [
                asset_faqs(lang, asset),
                venue_faqs(lang, venue),
                cross_faqs(lang, asset, venue),
            ];
            for set in sets {
                assert_eq!(set.len(), 3);
                for (question, answer) in set {
                    for text in [&question, &answer] {
                        assert!(!text.is_empty());
                        assert!(
                            !text.contains('{') && !text.contains('}'),
                            "unsubstituted placeholder in {lang:?}: {text}"
                        );
                    }
                }
            }
        }
    }
}
