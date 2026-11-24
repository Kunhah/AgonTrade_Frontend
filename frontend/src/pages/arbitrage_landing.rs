#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
//! Public, prerendered landing page for the Arbitrage Terminal
//! (`/{lang}/arbitrage-terminal/`).
//!
//! The terminal itself lives at `/{lang}/arbitrage` behind login and is
//! `noindex`, so before this page the primary product had no indexable URL that
//! said what it is. Every claim below is either one of the approved verified
//! facts (aeo-monitor profile "agontrade", sourced from PRODUCT.md) or behaviour
//! documented in the code it describes:
//!
//!   * net = taker fee on both legs + depth at best price — `home.arbp.*` copy,
//!     `AgonTrade_Arbitrage`
//!   * P2P venues, ad qualification, outlier exclusion, ticket size, fees,
//!     "signals only" — `AgonTrade_Arbitrage/src/p2p_screener.rs`, `p2p_venues.rs`
//!   * withdrawal-capable keys rejected where verifiable —
//!     `AgonTrade_Bot/src/api/credentials.rs` (`enforce_withdrawal_scope`)
//!
//! Do not add exchange counts, prices or performance numbers here without a
//! source: none of them are verified, and the page is written to be quoted.

use dioxus::prelude::*;
use dioxus_router::Link;

use crate::{
    app::Route,
    i18n::{available_languages, Language},
    seo::{apply_seo, SeoAlternateLocale, SeoContent},
};

pub const SLUG: &str = "arbitrage-terminal";

fn page_path(lang: Language) -> String {
    format!("/{}/{}/", lang.as_path(), SLUG)
}

pub fn arbitrage_terminal_seo(lang: Language) -> SeoContent {
    let mut alternates: Vec<SeoAlternateLocale> = available_languages()
        .iter()
        .map(|l| SeoAlternateLocale {
            hreflang: l.hreflang().to_string(),
            path: page_path(*l),
        })
        .collect();
    if let Some(default_lang) = available_languages().first() {
        alternates.push(SeoAlternateLocale {
            hreflang: "x-default".to_string(),
            path: page_path(*default_lang),
        });
    }
    SeoContent {
        title: tx(lang, "meta.title").to_string(),
        description: tx(lang, "meta.description").to_string(),
        path: page_path(lang),
        image: Some("/images/TradingUpscaled.jpeg".to_string()),
        locale: lang.hreflang().to_string(),
        alternates,
    }
}

/// FAQ shown on the page and emitted as FAQPage JSON-LD by the SSG — one source,
/// so the structured data always matches the visible text.
pub fn arbitrage_terminal_faqs(lang: Language) -> Vec<(String, String)> {
    ["1", "2", "3", "4", "5"]
        .iter()
        .map(|n| {
            (
                tx(lang, faq_key("q", n)).to_string(),
                tx(lang, faq_key("a", n)).to_string(),
            )
        })
        .collect()
}

fn faq_key(kind: &str, n: &str) -> &'static str {
    match (kind, n) {
        ("q", "1") => "faq.q1",
        ("q", "2") => "faq.q2",
        ("q", "3") => "faq.q3",
        ("q", "4") => "faq.q4",
        ("q", "5") => "faq.q5",
        ("a", "1") => "faq.a1",
        ("a", "2") => "faq.a2",
        ("a", "3") => "faq.a3",
        ("a", "4") => "faq.a4",
        _ => "faq.a5",
    }
}

#[component]
pub fn ArbitrageTerminalLandingPage(lang: Language) -> Element {
    let seo_content = arbitrage_terminal_seo(lang);
    use_effect({
        let seo_content = seo_content.clone();
        move || apply_seo(&seo_content)
    });

    let terminal_href = format!(
        "/{}/register?next={}",
        lang.as_path(),
        crate::utils::post_login::ARBITRAGE
    );
    // Research articles exist in English only; link the canonical URL.
    let funding_article = "/en-us/answers/funding-rates-explained/";
    let faqs = arbitrage_terminal_faqs(lang);

    rsx! {
        section { class: "gradient-bg eq-seo-shell",
            div { class: "legal-bg-orb legal-bg-orb-left" }
            div { class: "legal-bg-orb legal-bg-orb-right" }
            div { class: "container eq-seo-inner",
                header { class: "eq-seo-hero",
                    span { class: "eq-seo-eyebrow", { tx(lang, "eyebrow") } }
                    h1 { class: "eq-seo-h1", { tx(lang, "h1") } }
                    p { class: "eq-seo-lede", { tx(lang, "lede") } }
                }

                div { class: "eq-seo-cta",
                    a { class: "btn btn-primary-custom", href: "{terminal_href}", { tx(lang, "cta.open") } }
                    Link { class: "btn btn-outline-custom", to: Route::BrokerApiGuideRoute { lang }, { tx(lang, "cta.keys") } }
                }

                h2 { class: "eq-seo-h2", { tx(lang, "net.h2") } }
                p { class: "eq-seo-p", { tx(lang, "net.p1") } }
                p { class: "eq-seo-p", { tx(lang, "net.p2") } }

                h2 { class: "eq-seo-h2", { tx(lang, "matrix.h2") } }
                p { class: "eq-seo-p", { tx(lang, "matrix.p1") } }
                p { class: "eq-seo-p",
                    { tx(lang, "matrix.p2") }
                    " "
                    a { href: "{funding_article}", style: "color: var(--accent-brand-light);", { tx(lang, "matrix.link") } }
                }

                h2 { class: "eq-seo-h2", { tx(lang, "p2p.h2") } }
                p { class: "eq-seo-p", { tx(lang, "p2p.p1") } }
                ul { class: "eq-seo-verdicts",
                    li { { tx(lang, "p2p.li1") } }
                    li { { tx(lang, "p2p.li2") } }
                    li { { tx(lang, "p2p.li3") } }
                    li { { tx(lang, "p2p.li4") } }
                }
                p { class: "eq-seo-p", { tx(lang, "p2p.p2") } }

                h2 { class: "eq-seo-h2", { tx(lang, "keys.h2") } }
                p { class: "eq-seo-p", { tx(lang, "keys.p1") } }

                h2 { class: "eq-seo-h2", { tx(lang, "who.h2") } }
                p { class: "eq-seo-p", { tx(lang, "who.p1") } }

                h2 { class: "eq-seo-h2", { tx(lang, "limits.h2") } }
                p { class: "eq-seo-p", { tx(lang, "limits.p1") } }

                h2 { class: "eq-seo-h2", { tx(lang, "free.h2") } }
                p { class: "eq-seo-p", { tx(lang, "free.p1") } }

                h2 { class: "eq-seo-h2", { tx(lang, "faq.h2") } }
                for (question, answer) in faqs {
                    details { class: "eq-seo-faq",
                        summary { "{question}" }
                        p { "{answer}" }
                    }
                }

                div { class: "eq-seo-cta",
                    a { class: "btn btn-primary-custom", href: "{terminal_href}", { tx(lang, "cta.open") } }
                    Link { class: "btn btn-outline-custom", to: Route::HomeRoute { lang }, { tx(lang, "cta.home") } }
                }

                p { class: "eq-seo-note", { tx(lang, "note") } }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Copy. `AgonTrade` is rewritten to the build's display name by apply_brand.sh.
// ---------------------------------------------------------------------------

fn tx(lang: Language, key: &str) -> &'static str {
    match lang {
        Language::EnUs => en(key),
        Language::PtBr => pt(key),
        Language::Es => es(key),
    }
}

fn en(key: &str) -> &'static str {
    match key {
        "meta.title" => "Arbitrage Terminal: crypto funding rates and spreads, net of fees | AgonTrade",
        "meta.description" => "The AgonTrade Arbitrage Terminal shows funding rates and price spreads across crypto exchanges after taker fees on both legs and order-book depth, plus P2P USDT routes in BRL and ARS.",
        "eyebrow" => "Arbitrage Terminal",
        "h1" => "Crypto funding rates and spreads, net of fees",
        "lede" => "The AgonTrade Arbitrage Terminal shows funding rates and price spreads across crypto exchanges after the taker fee on both legs and the order-book depth at the best price. It also scans P2P USDT routes in Brazilian reais (BRL) and Argentine pesos (ARS) across seven exchanges. Trading runs through your own exchange API keys, so your funds stay in your exchange account.",
        "cta.open" => "Open the free terminal",
        "cta.keys" => "Create a trade-only API key",
        "cta.home" => "See the delayed screen",
        "net.h2" => "What \u{201c}net\u{201d} means in the Arbitrage Terminal",
        "net.p1" => "Every funding rate and price spread in the AgonTrade Arbitrage Terminal is shown net: the taker fee on both legs is subtracted, and the figure is priced at the order-book depth available at the best price. A gap that looks profitable before fees often disappears once both legs pay to cross the market, and the terminal shows that result instead of the gross number.",
        "net.p2" => "When no route clears its fees, the screen says so instead of showing the least-bad gross gap. That is a normal state for a liquid market.",
        "matrix.h2" => "Funding rates and price spreads across exchanges",
        "matrix.p1" => "The terminal lays out perpetual-futures funding rates by asset and exchange, and price gaps between exchanges, so the same opportunity can be compared venue by venue. The taker fees it subtracts are listed with each exchange. The panel on the AgonTrade homepage is the same screen, delayed.",
        "matrix.p2" => "A funding rate is the periodic payment between long and short holders of a perpetual future; a positive rate means longs pay shorts.",
        "matrix.link" => "Read Funding Rates Explained (English).",
        "p2p.h2" => "P2P USDT routes in BRL and ARS",
        "p2p.p1" => "The P2P route scanner reads the public peer-to-peer ad books of seven exchanges \u{2014} Binance, Bybit, OKX, Bitget, KuCoin, HTX and MEXC \u{2014} and ranks routes that buy USDT from an advertiser on one exchange and sell it to an advertiser on another, in Brazilian reais (BRL) or Argentine pesos (ARS). Before a price is read, the scanner filters the books:",
        "p2p.li1" => "Ads are qualified on the advertiser's completion rate and order count, so a tiny ad from a new account priced far under market does not set the route.",
        "p2p.li2" => "Ads priced too far from the cross-exchange median for their currency are excluded and counted, instead of being shown as an opportunity.",
        "p2p.li3" => "Every route is computed for an explicit ticket size; an ad whose minimum or maximum order cannot fill it is skipped. Restrictions an exchange publishes on who may take an ad are shown on the route.",
        "p2p.li4" => "The on-chain withdrawal fee for moving USDT between exchanges, and the maker fee where a route rests an order, are charged in the result.",
        "p2p.p2" => "P2P routes are signals only. A P2P trade settles by a bank transfer between two people, which no bot can place on your behalf.",
        "keys.h2" => "Your keys, your funds",
        "keys.p1" => "The Arbitrage Terminal trades through API keys from your own exchange account, and your funds stay in that account; AgonTrade does not hold them. When you connect a key, AgonTrade checks its permissions where the exchange makes that possible and rejects keys that can withdraw funds. The broker API guide shows how to create a trade-only key on each supported exchange.",
        "who.h2" => "Who the Arbitrage Terminal is for",
        "who.p1" => "The terminal is built for traders who look for funding-rate and spread opportunities across several centralized exchanges and judge them after every fee. It is one of two products on the AgonTrade platform, next to the Bots Terminal; both share one login, one set of exchange keys and the same risk controls, and they are sold separately.",
        "limits.h2" => "What the terminal does not promise",
        "limits.p1" => "AgonTrade does not promise profits or returns. A net spread is a measurement of the market at the time of the snapshot, not a forecast: prices, funding, fees and order-book depth change between the screen and an order. AgonTrade's own funding research is published with its limits \u{2014} the Funding fade strategy, for example, stays in paper trading until it is re-audited.",
        "free.h2" => "Free access",
        "free.p1" => "Delayed terminal data is free with a permanent daily quota, and there is no time-limited trial. A free AgonTrade account keeps access.",
        "faq.h2" => "Arbitrage Terminal: common questions",
        "faq.q1" => "What does \u{201c}net of fees\u{201d} mean for a crypto spread?",
        "faq.a1" => "It means the taker fee on both legs has been subtracted and the spread is priced at the order-book depth available at the best price. AgonTrade shows that net figure rather than the gross price gap.",
        "faq.q2" => "Which exchanges does the P2P USDT scanner cover?",
        "faq.a2" => "Seven exchanges: Binance, Bybit, OKX, Bitget, KuCoin, HTX and MEXC, for routes in Brazilian reais (BRL) and Argentine pesos (ARS).",
        "faq.q3" => "Can AgonTrade execute P2P trades for me?",
        "faq.a3" => "No. P2P routes are signals only, because a P2P trade settles by a bank transfer between two people, which no bot can place on your behalf.",
        "faq.q4" => "Does AgonTrade hold my funds?",
        "faq.a4" => "No. Trading runs through API keys from your own exchange account and your funds stay there. Keys that AgonTrade can verify as able to withdraw funds are rejected when you connect them.",
        "faq.q5" => "Is crypto arbitrage risk-free?",
        "faq.a5" => "No. A net spread is a snapshot, not a forecast; prices, funding, fees and depth can change before both legs fill. AgonTrade does not promise profits or returns.",
        "note" => "Delayed past market data, not a forecast. Not investment advice.",
        _ => "",
    }
}

fn pt(key: &str) -> &'static str {
    match key {
        "meta.title" => "Terminal de Arbitragem: funding e spreads cripto, líquidos de taxas | AgonTrade",
        "meta.description" => "O Terminal de Arbitragem da AgonTrade mostra taxas de funding e spreads entre corretoras cripto depois da taxa taker nas duas pernas e da profundidade do livro, além de rotas P2P de USDT em BRL e ARS.",
        "eyebrow" => "Terminal de Arbitragem",
        "h1" => "Funding e spreads cripto, líquidos de taxas",
        "lede" => "O Terminal de Arbitragem da AgonTrade mostra taxas de funding e spreads de preço entre corretoras cripto depois da taxa taker nas duas pernas e da profundidade do livro de ofertas no melhor preço. Ele também varre rotas P2P de USDT em reais (BRL) e pesos argentinos (ARS) em sete corretoras. As operações rodam pelas suas próprias chaves de API, então seus fundos ficam na sua conta da corretora.",
        "cta.open" => "Abrir o terminal gratuito",
        "cta.keys" => "Criar uma chave de API só de trade",
        "cta.home" => "Ver a tela com atraso",
        "net.h2" => "O que \u{201c}líquido\u{201d} significa no Terminal de Arbitragem",
        "net.p1" => "Toda taxa de funding e todo spread de preço no Terminal de Arbitragem da AgonTrade aparece líquido: a taxa taker das duas pernas é descontada, e o valor é calculado na profundidade do livro disponível no melhor preço. Uma diferença que parece lucrativa antes das taxas muitas vezes desaparece quando as duas pernas pagam para cruzar o mercado, e o terminal mostra esse resultado em vez do número bruto.",
        "net.p2" => "Quando nenhuma rota cobre suas taxas, a tela diz isso em vez de mostrar a menor diferença bruta. Esse é um estado normal em um mercado líquido.",
        "matrix.h2" => "Taxas de funding e spreads de preço entre corretoras",
        "matrix.p1" => "O terminal organiza as taxas de funding de futuros perpétuos por ativo e corretora, e as diferenças de preço entre corretoras, para que a mesma oportunidade possa ser comparada corretora por corretora. As taxas taker descontadas aparecem junto de cada corretora. O painel na página inicial da AgonTrade é a mesma tela, com atraso.",
        "matrix.p2" => "A taxa de funding é o pagamento periódico entre quem está comprado e quem está vendido em um futuro perpétuo; uma taxa positiva significa que os comprados pagam os vendidos.",
        "matrix.link" => "Leia Funding Rates Explained (em inglês).",
        "p2p.h2" => "Rotas P2P de USDT em BRL e ARS",
        "p2p.p1" => "O scanner de rotas P2P lê os livros públicos de anúncios peer-to-peer de sete corretoras \u{2014} Binance, Bybit, OKX, Bitget, KuCoin, HTX e MEXC \u{2014} e ordena rotas que compram USDT de um anunciante em uma corretora e vendem para um anunciante em outra, em reais (BRL) ou pesos argentinos (ARS). Antes de ler qualquer preço, o scanner filtra os livros:",
        "p2p.li1" => "Os anúncios são qualificados pela taxa de conclusão e pelo número de ordens do anunciante, para que um anúncio pequeno de uma conta nova, muito abaixo do mercado, não defina a rota.",
        "p2p.li2" => "Anúncios com preço longe demais da mediana entre corretoras para a sua moeda são excluídos e contados, em vez de aparecerem como oportunidade.",
        "p2p.li3" => "Cada rota é calculada para um valor de ordem explícito; um anúncio cujo mínimo ou máximo não comporta esse valor é ignorado. As restrições que uma corretora publica sobre quem pode aceitar um anúncio aparecem na rota.",
        "p2p.li4" => "A taxa de saque on-chain para mover USDT entre corretoras, e a taxa maker quando a rota deixa uma ordem no livro, entram no resultado.",
        "p2p.p2" => "As rotas P2P são apenas sinais. Uma operação P2P é liquidada por transferência bancária entre duas pessoas, o que nenhum bot pode fazer por você.",
        "keys.h2" => "Suas chaves, seus fundos",
        "keys.p1" => "O Terminal de Arbitragem opera pelas chaves de API da sua própria conta na corretora, e seus fundos ficam nessa conta; a AgonTrade não os custodia. Quando você conecta uma chave, a AgonTrade verifica as permissões onde a corretora permite e rejeita chaves que podem sacar fundos. O guia de API de corretoras mostra como criar uma chave só de trade em cada corretora suportada.",
        "who.h2" => "Para quem é o Terminal de Arbitragem",
        "who.p1" => "O terminal foi feito para traders que procuram oportunidades de funding e spread entre várias corretoras centralizadas e as avaliam depois de todas as taxas. Ele é um dos dois produtos da plataforma AgonTrade, ao lado do Terminal de Robôs; os dois compartilham login, chaves de corretora e controles de risco, e são vendidos separadamente.",
        "limits.h2" => "O que o terminal não promete",
        "limits.p1" => "A AgonTrade não promete lucro nem retorno. Um spread líquido é uma medição do mercado no momento da captura, não uma previsão: preços, funding, taxas e profundidade do livro mudam entre a tela e a ordem. A própria pesquisa de funding da AgonTrade é publicada com seus limites \u{2014} a estratégia Funding fade, por exemplo, segue apenas em paper trading até ser reauditada.",
        "free.h2" => "Acesso gratuito",
        "free.p1" => "Os dados do terminal com atraso são gratuitos, com uma cota diária permanente, e não existe teste com prazo para acabar. Uma conta gratuita da AgonTrade mantém o acesso.",
        "faq.h2" => "Terminal de Arbitragem: perguntas frequentes",
        "faq.q1" => "O que significa um spread cripto \u{201c}líquido de taxas\u{201d}?",
        "faq.a1" => "Significa que a taxa taker das duas pernas foi descontada e que o spread é calculado na profundidade do livro disponível no melhor preço. A AgonTrade mostra esse valor líquido, não a diferença bruta de preço.",
        "faq.q2" => "Quais corretoras o scanner P2P de USDT cobre?",
        "faq.a2" => "Sete corretoras: Binance, Bybit, OKX, Bitget, KuCoin, HTX e MEXC, para rotas em reais (BRL) e pesos argentinos (ARS).",
        "faq.q3" => "A AgonTrade executa operações P2P por mim?",
        "faq.a3" => "Não. As rotas P2P são apenas sinais, porque uma operação P2P é liquidada por transferência bancária entre duas pessoas, o que nenhum bot pode fazer por você.",
        "faq.q4" => "A AgonTrade fica com os meus fundos?",
        "faq.a4" => "Não. As operações rodam pelas chaves de API da sua própria conta na corretora e seus fundos ficam lá. Chaves que a AgonTrade consegue verificar como capazes de sacar fundos são rejeitadas na conexão.",
        "faq.q5" => "Arbitragem de cripto é livre de risco?",
        "faq.a5" => "Não. Um spread líquido é uma foto do mercado, não uma previsão; preços, funding, taxas e profundidade podem mudar antes de as duas pernas serem executadas. A AgonTrade não promete lucro nem retorno.",
        "note" => "Dados de mercado passados e com atraso, não uma previsão. Não é recomendação de investimento.",
        _ => "",
    }
}

fn es(key: &str) -> &'static str {
    match key {
        "meta.title" => "Terminal de Arbitraje: funding y spreads cripto, netos de comisiones | AgonTrade",
        "meta.description" => "El Terminal de Arbitraje de AgonTrade muestra tasas de funding y spreads entre exchanges cripto después de la comisión taker en ambas patas y de la profundidad del libro, además de rutas P2P de USDT en BRL y ARS.",
        "eyebrow" => "Terminal de Arbitraje",
        "h1" => "Funding y spreads cripto, netos de comisiones",
        "lede" => "El Terminal de Arbitraje de AgonTrade muestra tasas de funding y spreads de precio entre exchanges cripto después de la comisión taker en ambas patas y de la profundidad del libro de órdenes al mejor precio. También analiza rutas P2P de USDT en reales brasileños (BRL) y pesos argentinos (ARS) en siete exchanges. Las operaciones pasan por tus propias claves de API, así que tus fondos se quedan en tu cuenta del exchange.",
        "cta.open" => "Abrir el terminal gratuito",
        "cta.keys" => "Crear una clave de API solo de trading",
        "cta.home" => "Ver la pantalla con retraso",
        "net.h2" => "Qué significa \u{201c}neto\u{201d} en el Terminal de Arbitraje",
        "net.p1" => "Cada tasa de funding y cada spread de precio en el Terminal de Arbitraje de AgonTrade se muestra neto: se resta la comisión taker de ambas patas y la cifra se calcula con la profundidad del libro disponible al mejor precio. Una diferencia que parece rentable antes de comisiones a menudo desaparece cuando ambas patas pagan por cruzar el mercado, y el terminal muestra ese resultado en lugar del número bruto.",
        "net.p2" => "Cuando ninguna ruta cubre sus comisiones, la pantalla lo dice en lugar de mostrar la diferencia bruta menos mala. Es un estado normal en un mercado líquido.",
        "matrix.h2" => "Tasas de funding y spreads de precio entre exchanges",
        "matrix.p1" => "El terminal organiza las tasas de funding de futuros perpetuos por activo y exchange, y las diferencias de precio entre exchanges, para comparar la misma oportunidad exchange por exchange. Las comisiones taker que resta aparecen junto a cada exchange. El panel de la página de inicio de AgonTrade es la misma pantalla, con retraso.",
        "matrix.p2" => "La tasa de funding es el pago periódico entre posiciones largas y cortas de un futuro perpetuo; una tasa positiva significa que los largos pagan a los cortos.",
        "matrix.link" => "Lee Funding Rates Explained (en inglés).",
        "p2p.h2" => "Rutas P2P de USDT en BRL y ARS",
        "p2p.p1" => "El escáner de rutas P2P lee los libros públicos de anuncios peer-to-peer de siete exchanges \u{2014} Binance, Bybit, OKX, Bitget, KuCoin, HTX y MEXC \u{2014} y ordena rutas que compran USDT a un anunciante en un exchange y lo venden a un anunciante en otro, en reales brasileños (BRL) o pesos argentinos (ARS). Antes de leer un precio, el escáner filtra los libros:",
        "p2p.li1" => "Los anuncios se califican por la tasa de finalización y el número de órdenes del anunciante, para que un anuncio pequeño de una cuenta nueva, muy por debajo del mercado, no defina la ruta.",
        "p2p.li2" => "Los anuncios con un precio demasiado lejos de la mediana entre exchanges para su moneda se excluyen y se cuentan, en lugar de mostrarse como oportunidad.",
        "p2p.li3" => "Cada ruta se calcula para un monto de orden explícito; se omite un anuncio cuyo mínimo o máximo no puede cubrirlo. Las restricciones que un exchange publica sobre quién puede tomar un anuncio aparecen en la ruta.",
        "p2p.li4" => "La comisión de retiro on-chain para mover USDT entre exchanges, y la comisión maker cuando la ruta deja una orden en el libro, se incluyen en el resultado.",
        "p2p.p2" => "Las rutas P2P son solo señales. Una operación P2P se liquida con una transferencia bancaria entre dos personas, algo que ningún bot puede hacer por ti.",
        "keys.h2" => "Tus claves, tus fondos",
        "keys.p1" => "El Terminal de Arbitraje opera con claves de API de tu propia cuenta en el exchange, y tus fondos se quedan en esa cuenta; AgonTrade no los custodia. Cuando conectas una clave, AgonTrade revisa sus permisos donde el exchange lo permite y rechaza las claves que pueden retirar fondos. La guía de API de exchanges muestra cómo crear una clave solo de trading en cada exchange compatible.",
        "who.h2" => "Para quién es el Terminal de Arbitraje",
        "who.p1" => "El terminal está hecho para traders que buscan oportunidades de funding y spread entre varios exchanges centralizados y las evalúan después de todas las comisiones. Es uno de los dos productos de la plataforma AgonTrade, junto al Terminal de Bots; ambos comparten inicio de sesión, claves de exchange y controles de riesgo, y se venden por separado.",
        "limits.h2" => "Lo que el terminal no promete",
        "limits.p1" => "AgonTrade no promete ganancias ni rendimientos. Un spread neto es una medición del mercado en el momento de la captura, no un pronóstico: precios, funding, comisiones y profundidad del libro cambian entre la pantalla y la orden. La propia investigación de funding de AgonTrade se publica con sus límites \u{2014} la estrategia Funding fade, por ejemplo, sigue solo en paper trading hasta que se vuelva a auditar.",
        "free.h2" => "Acceso gratuito",
        "free.p1" => "Los datos del terminal con retraso son gratuitos, con una cuota diaria permanente, y no hay prueba con fecha de vencimiento. Una cuenta gratuita de AgonTrade mantiene el acceso.",
        "faq.h2" => "Terminal de Arbitraje: preguntas frecuentes",
        "faq.q1" => "¿Qué significa un spread cripto \u{201c}neto de comisiones\u{201d}?",
        "faq.a1" => "Significa que se restó la comisión taker de ambas patas y que el spread se calcula con la profundidad del libro disponible al mejor precio. AgonTrade muestra esa cifra neta, no la diferencia bruta de precio.",
        "faq.q2" => "¿Qué exchanges cubre el escáner P2P de USDT?",
        "faq.a2" => "Siete exchanges: Binance, Bybit, OKX, Bitget, KuCoin, HTX y MEXC, para rutas en reales brasileños (BRL) y pesos argentinos (ARS).",
        "faq.q3" => "¿AgonTrade ejecuta operaciones P2P por mí?",
        "faq.a3" => "No. Las rutas P2P son solo señales, porque una operación P2P se liquida con una transferencia bancaria entre dos personas, algo que ningún bot puede hacer por ti.",
        "faq.q4" => "¿AgonTrade custodia mis fondos?",
        "faq.a4" => "No. Las operaciones pasan por claves de API de tu propia cuenta en el exchange y tus fondos se quedan ahí. Las claves que AgonTrade puede verificar como capaces de retirar fondos se rechazan al conectarlas.",
        "faq.q5" => "¿El arbitraje de cripto está libre de riesgo?",
        "faq.a5" => "No. Un spread neto es una foto del mercado, no un pronóstico; precios, funding, comisiones y profundidad pueden cambiar antes de que se ejecuten ambas patas. AgonTrade no promete ganancias ni rendimientos.",
        "note" => "Datos de mercado pasados y con retraso, no un pronóstico. No es asesoramiento de inversión.",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_copy_in_every_language() {
        let keys = [
            "meta.title", "meta.description", "eyebrow", "h1", "lede", "cta.open", "cta.keys",
            "cta.home", "net.h2", "net.p1", "net.p2", "matrix.h2", "matrix.p1", "matrix.p2",
            "matrix.link", "p2p.h2", "p2p.p1", "p2p.li1", "p2p.li2", "p2p.li3", "p2p.li4",
            "p2p.p2", "keys.h2", "keys.p1", "who.h2", "who.p1", "limits.h2", "limits.p1",
            "free.h2", "free.p1", "faq.h2", "faq.q1", "faq.a1", "faq.q2", "faq.a2", "faq.q3",
            "faq.a3", "faq.q4", "faq.a4", "faq.q5", "faq.a5", "note",
        ];
        for lang in [Language::EnUs, Language::PtBr, Language::Es] {
            for key in keys {
                assert!(!tx(lang, key).is_empty(), "missing {key} for {lang:?}");
            }
        }
    }
}
