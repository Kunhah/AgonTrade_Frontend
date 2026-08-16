#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;
use dioxus_router::{use_navigator, Link};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::spawn_local;
#[cfg(target_arch = "wasm32")]
use crate::utils::grpc_proxy::grpc_text;

use crate::app::Route;
use crate::components::icon::Icon;
use crate::components::upsell_popup::UpsellPopup;
use crate::i18n::Language;
use crate::seo::{apply_seo, freebies_seo};

fn freebies_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "error.vault_email" => "Add your email above and we'll send the guides there.",
            "hero.eyebrow" => "Free guides · no account needed",
            "hero.title" => "Learn the workflow first.",
            "hero.title_emphasis" => "Automate it second.",
            "hero.subtitle1" => "Three guides that take you from \"which strategy suits me\" to a configured bot: picking a preset, connecting an exchange without handing over withdrawal rights, and every configuration option down to the raw JSON.",
            "hero.subtitle2" => "All three are open below — no signup wall, nothing to download. Leave your email only if you'd rather read them later.",
            "pill.1" => "Free to read right now",
            "pill.2" => "No signup wall",
            "pill.3" => "3 guides",
            "pill.4" => "Written by the developer",
            "pill.5" => "Unsubscribe anytime",
            "list.1" => "Match a strategy to how you actually want to trade",
            "list.2" => "Connect an exchange with read-and-trade keys only",
            "list.3" => "Configure a bot end to end, wizard or raw JSON",
            "list.4" => "Know which presets cleared validation — and which didn't",
            "card.title" => "Get the guides by email",
            "card.body" => "Optional. They're already open further down this page — this just puts the links somewhere you can find them again.",
            "form.name" => "Name",
            "form.email" => "Email",
            "form.account" => "Also create my free EpochalQuant account (3 bots, 10 backtests a day, paper trading).",
            "form.newsletter" => "Email me new strategy research, including the ideas that failed.",
            "form.error" => "Add your email so we know where to send them.",
            "form.hint" => "Both boxes are optional. Unsubscribe anytime.",
            "form.submit" => "Send me the guides",
            "form.skip" => "Skip this — just create my free account",
            "form.member" => "Already a member?",
            "form.login" => "Log in",
            "library.badge" => "The guides",
            "library.title" => "The three guides",
            "library.body" => "These are pages in the product, not PDFs. They stay current because they ship with the software.",
            "library.card1.title" => "Find your strategy in 1 minute",
            "library.card1.body" => "Answer a few questions about how you want to trade and get matched to a preset — with each one labelled honestly as validated or experimental.",
            "library.card2.title" => "Connect your exchange safely",
            "library.card2.body" => "Exactly which API permissions to switch on, and which to leave off. Keys carrying withdrawal rights are rejected at connect time, by design.",
            "library.card3.title" => "Every bot option, explained",
            "library.card3.body" => "The full configuration reference: what each field does, sensible starting values, and the raw JSON the engine actually reads.",
            "library.read" => "Read it now",
            "library.email" => "Email me all three",
            "library.note" => "We'll send the links to your inbox — nothing to download.",
            "steps.badge" => "First week",
            "steps.title" => "What your first week looks like",
            "steps.body" => "The guides make more sense with the product open beside them. Here's the order that works.",
            "steps.card1.title" => "Read and create an account",
            "steps.card1.body" => "The free tier is permanent: 3 bots, 10 backtests a day, paper trading. No card.",
            "steps.card2.title" => "Backtest, then walk it forward",
            "steps.card2.body" => "A backtest alone proves nothing. Walk-forward is what decides whether your idea survives.",
            "steps.card3.title" => "Paper trade before you fund it",
            "steps.card3.body" => "Live mode only unlocks once a strategy has paper-traded and passed walk-forward on its current config.",
            "bonus.title" => "What actually lands in your inbox",
            "bonus.body" => "Not a daily blast. We write when there's a result worth reading — and we publish the failures too, because a research platform that only reports its wins isn't one.",
            "bonus.list1" => "New strategy research, with the verdict attached",
            "bonus.list2" => "Ideas we rejected, and the numbers that killed them",
            "bonus.list3" => "Product changes that affect bots you have running",
            "bonus.how" => "How it works",
            "bonus.step1.title" => "Read the guides",
            "bonus.step1.body" => "Open right now, free, no email required.",
            "bonus.step2.title" => "Create a free account",
            "bonus.step2.body" => "Takes about a minute. The free tier doesn't expire.",
            "bonus.step3.title" => "Test before you trade",
            "bonus.step3.body" => "Backtest, walk-forward, paper. Then decide.",
            "bonus.cta" => "Create a free account",
            "status.sent" => "Sent. Check your inbox for the three links.",
            "error.web_only" => "Emailing the guides is only supported in the web build.",
            _ => key,
        },
        Language::PtBr => match key {
            "error.vault_email" => "Adicione seu e-mail acima e enviaremos os guias para la.",
            "hero.eyebrow" => "Guias gratuitos · sem precisar de conta",
            "hero.title" => "Primeiro entenda o processo.",
            "hero.title_emphasis" => "Automatize depois.",
            "hero.subtitle1" => "Tres guias que levam de \"qual estrategia combina comigo\" ate um bot configurado: escolher um preset, conectar a corretora sem entregar permissao de saque, e cada opcao de configuracao ate o JSON bruto.",
            "hero.subtitle2" => "Os tres estao abertos logo abaixo — sem cadastro obrigatorio, nada para baixar. Deixe seu e-mail so se preferir ler depois.",
            "pill.1" => "Gratis para ler agora",
            "pill.2" => "Sem cadastro obrigatorio",
            "pill.3" => "3 guias",
            "pill.4" => "Escritos pelo desenvolvedor",
            "pill.5" => "Cancele quando quiser",
            "list.1" => "Encontre a estrategia que combina com seu jeito de operar",
            "list.2" => "Conecte a corretora com chaves so de leitura e ordem",
            "list.3" => "Configure um bot de ponta a ponta, no formulario ou no JSON",
            "list.4" => "Saiba quais presets passaram na validacao — e quais nao passaram",
            "card.title" => "Receba os guias por e-mail",
            "card.body" => "Opcional. Eles ja estao abertos mais abaixo nesta pagina — isto so guarda os links onde voce consiga achar de novo.",
            "form.name" => "Nome",
            "form.email" => "E-mail",
            "form.account" => "Tambem quero minha conta gratuita na EpochalQuant (3 bots, 10 backtests por dia, paper trading).",
            "form.newsletter" => "Quero receber novas pesquisas de estrategia, inclusive as ideias que falharam.",
            "form.error" => "Adicione seu e-mail para sabermos onde enviar.",
            "form.hint" => "As duas caixas sao opcionais. Cancele quando quiser.",
            "form.submit" => "Enviar os guias",
            "form.skip" => "Pular isto — quero so a conta gratuita",
            "form.member" => "Ja e membro?",
            "form.login" => "Entrar",
            "library.badge" => "Os guias",
            "library.title" => "Os tres guias",
            "library.body" => "Sao paginas dentro do produto, nao PDFs. Ficam sempre atualizadas porque acompanham o software.",
            "library.card1.title" => "Encontre sua estrategia em 1 minuto",
            "library.card1.body" => "Responda algumas perguntas sobre como voce quer operar e receba um preset compativel — cada um marcado com honestidade como validado ou experimental.",
            "library.card2.title" => "Conecte sua corretora com seguranca",
            "library.card2.body" => "Exatamente quais permissoes de API ativar e quais deixar desligadas. Chaves com permissao de saque sao recusadas na conexao, de proposito.",
            "library.card3.title" => "Cada opcao do bot, explicada",
            "library.card3.body" => "A referencia completa de configuracao: o que cada campo faz, valores iniciais sensatos e o JSON bruto que o motor le de verdade.",
            "library.read" => "Ler agora",
            "library.email" => "Enviar os tres por e-mail",
            "library.note" => "Mandamos os links para sua caixa de entrada — nada para baixar.",
            "steps.badge" => "Primeira semana",
            "steps.title" => "Como e a sua primeira semana",
            "steps.body" => "Os guias fazem mais sentido com o produto aberto ao lado. Esta e a ordem que funciona.",
            "steps.card1.title" => "Leia e crie uma conta",
            "steps.card1.body" => "O plano gratuito e permanente: 3 bots, 10 backtests por dia, paper trading. Sem cartao.",
            "steps.card2.title" => "Backtest e depois walk-forward",
            "steps.card2.body" => "Um backtest sozinho nao prova nada. O walk-forward e o que decide se sua ideia sobrevive.",
            "steps.card3.title" => "Opere no papel antes de por dinheiro",
            "steps.card3.body" => "O modo ao vivo so libera depois que a estrategia rodou no papel e passou no walk-forward da configuracao atual.",
            "bonus.title" => "O que realmente chega na sua caixa de entrada",
            "bonus.body" => "Nao e disparo diario. Escrevemos quando ha um resultado que vale a leitura — e publicamos tambem os fracassos, porque uma plataforma de pesquisa que so conta as vitorias nao e uma plataforma de pesquisa.",
            "bonus.list1" => "Novas pesquisas de estrategia, com o veredito junto",
            "bonus.list2" => "Ideias que rejeitamos e os numeros que as derrubaram",
            "bonus.list3" => "Mudancas no produto que afetam bots que voce ja tem rodando",
            "bonus.how" => "Como funciona",
            "bonus.step1.title" => "Leia os guias",
            "bonus.step1.body" => "Abertos agora, gratis, sem pedir e-mail.",
            "bonus.step2.title" => "Crie uma conta gratuita",
            "bonus.step2.body" => "Leva cerca de um minuto. O plano gratuito nao expira.",
            "bonus.step3.title" => "Teste antes de operar",
            "bonus.step3.body" => "Backtest, walk-forward, papel. Depois decida.",
            "bonus.cta" => "Criar uma conta gratuita",
            "status.sent" => "Enviado. Veja os tres links na sua caixa de entrada.",
            "error.web_only" => "O envio dos guias por e-mail so e suportado na versao web.",
            _ => freebies_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "error.vault_email" => "Agrega tu correo arriba y te enviamos las guias ahi.",
            "hero.eyebrow" => "Guias gratuitas · sin necesidad de cuenta",
            "hero.title" => "Primero entiende el proceso.",
            "hero.title_emphasis" => "Automatiza despues.",
            "hero.subtitle1" => "Tres guias que van de \"que estrategia me conviene\" hasta un bot configurado: elegir un preset, conectar el exchange sin entregar permisos de retiro, y cada opcion de configuracion hasta el JSON crudo.",
            "hero.subtitle2" => "Las tres estan abiertas mas abajo — sin registro obligatorio, nada que descargar. Deja tu correo solo si prefieres leerlas despues.",
            "pill.1" => "Gratis para leer ahora",
            "pill.2" => "Sin registro obligatorio",
            "pill.3" => "3 guias",
            "pill.4" => "Escritas por el desarrollador",
            "pill.5" => "Puedes darte de baja cuando quieras",
            "list.1" => "Encuentra la estrategia que encaja con tu forma de operar",
            "list.2" => "Conecta el exchange con claves de solo lectura y ordenes",
            "list.3" => "Configura un bot de principio a fin, en el formulario o en JSON",
            "list.4" => "Descubre que presets pasaron la validacion y cuales no",
            "card.title" => "Recibe las guias por correo",
            "card.body" => "Opcional. Ya estan abiertas mas abajo en esta pagina — esto solo guarda los enlaces donde puedas volver a encontrarlos.",
            "form.name" => "Nombre",
            "form.email" => "Correo",
            "form.account" => "Tambien quiero mi cuenta gratuita de EpochalQuant (3 bots, 10 backtests al dia, paper trading).",
            "form.newsletter" => "Quiero recibir nuevas investigaciones de estrategia, incluidas las ideas que fallaron.",
            "form.error" => "Agrega tu correo para saber a donde enviarlas.",
            "form.hint" => "Ambas casillas son opcionales. Puedes darte de baja cuando quieras.",
            "form.submit" => "Enviarme las guias",
            "form.skip" => "Omitir esto — solo quiero la cuenta gratuita",
            "form.member" => "Ya eres miembro?",
            "form.login" => "Ingresar",
            "library.badge" => "Las guias",
            "library.title" => "Las tres guias",
            "library.body" => "Son paginas dentro del producto, no PDFs. Se mantienen al dia porque viajan con el software.",
            "library.card1.title" => "Encuentra tu estrategia en 1 minuto",
            "library.card1.body" => "Responde unas preguntas sobre como quieres operar y recibe un preset compatible — cada uno etiquetado con honestidad como validado o experimental.",
            "library.card2.title" => "Conecta tu exchange con seguridad",
            "library.card2.body" => "Exactamente que permisos de API activar y cuales dejar apagados. Las claves con permiso de retiro se rechazan al conectar, a proposito.",
            "library.card3.title" => "Cada opcion del bot, explicada",
            "library.card3.body" => "La referencia completa de configuracion: que hace cada campo, valores iniciales sensatos y el JSON crudo que el motor realmente lee.",
            "library.read" => "Leer ahora",
            "library.email" => "Enviarme las tres",
            "library.note" => "Te mandamos los enlaces a tu bandeja de entrada — nada que descargar.",
            "steps.badge" => "Primera semana",
            "steps.title" => "Como es tu primera semana",
            "steps.body" => "Las guias se entienden mejor con el producto abierto al lado. Este es el orden que funciona.",
            "steps.card1.title" => "Lee y crea una cuenta",
            "steps.card1.body" => "El plan gratuito es permanente: 3 bots, 10 backtests al dia, paper trading. Sin tarjeta.",
            "steps.card2.title" => "Backtest y luego walk-forward",
            "steps.card2.body" => "Un backtest por si solo no prueba nada. El walk-forward es lo que decide si tu idea sobrevive.",
            "steps.card3.title" => "Opera en papel antes de poner dinero",
            "steps.card3.body" => "El modo en vivo solo se desbloquea cuando la estrategia opero en papel y paso el walk-forward de su configuracion actual.",
            "bonus.title" => "Que llega de verdad a tu bandeja de entrada",
            "bonus.body" => "No es un envio diario. Escribimos cuando hay un resultado que vale la pena leer — y publicamos tambien los fracasos, porque una plataforma de investigacion que solo cuenta sus aciertos no lo es.",
            "bonus.list1" => "Nuevas investigaciones de estrategia, con el veredicto incluido",
            "bonus.list2" => "Ideas que rechazamos y los numeros que las tumbaron",
            "bonus.list3" => "Cambios del producto que afectan bots que ya tienes corriendo",
            "bonus.how" => "Como funciona",
            "bonus.step1.title" => "Lee las guias",
            "bonus.step1.body" => "Abiertas ahora, gratis, sin pedir correo.",
            "bonus.step2.title" => "Crea una cuenta gratuita",
            "bonus.step2.body" => "Toma alrededor de un minuto. El plan gratuito no caduca.",
            "bonus.step3.title" => "Prueba antes de operar",
            "bonus.step3.body" => "Backtest, walk-forward, papel. Despues decide.",
            "bonus.cta" => "Crear una cuenta gratuita",
            "status.sent" => "Enviado. Revisa tu bandeja de entrada para los tres enlaces.",
            "error.web_only" => "El envio de las guias por correo solo esta disponible en la version web.",
            _ => freebies_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn FreebiesPage(lang: Language) -> Element {
    let language = lang;
    let navigator = use_navigator();
    let seo_content = freebies_seo(language);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let name = use_signal(String::new);
    let email = use_signal(String::new);
    let account_consent = use_signal(|| false);
    let newsletter_consent = use_signal(|| false);
    let show_error = use_signal(|| false);
    let show_upsell = use_signal(|| false);
    let freebies_message = use_signal(|| Option::<String>::None);
    let freebies_error = use_signal(|| Option::<String>::None);

    // The card's own button sends the guides, so an address is all it needs.
    // Creating an account is the opt-in check-box below, not a precondition —
    // gating the send on it made a card titled "email me the guides" refuse to
    // email anyone the guides.
    let can_continue = !email.read().trim().is_empty();

    let toggle_account = {
        let mut account_consent = account_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *account_consent.read();
            account_consent.set(!current);
            show_error.set(false);
        }
    };

    let toggle_newsletter = {
        let mut newsletter_consent = newsletter_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let current = *newsletter_consent.read();
            newsletter_consent.set(!current);
            show_error.set(false);
        }
    };

    let go_to_register = move |_| {
        navigator.push(Route::RegisterRoute { lang: language });
    };

    let mut show_error_for_name = show_error.clone();
    let mut show_error_for_email = show_error.clone();
    let mut name_input = name.clone();
    let mut email_input = email.clone();

    let open_upsell = {
        let mut show_upsell = show_upsell.clone();
        let mut freebies_message = freebies_message.clone();
        let mut freebies_error = freebies_error.clone();
        let email = email.clone();
        #[cfg(target_arch = "wasm32")]
        let name = name.clone();
        #[cfg(target_arch = "wasm32")]
        let newsletter_consent = newsletter_consent.clone();
        #[cfg(target_arch = "wasm32")]
        let account_consent = account_consent.clone();
        let mut show_error = show_error.clone();
        move |_| {
            let email_value = email.read().trim().to_string();
            if email_value.is_empty() {
                show_error.set(true);
                freebies_error.set(Some(freebies_text(language, "error.vault_email").to_string()));
                return;
            }
            freebies_error.set(None);
            freebies_message.set(None);
            #[cfg(target_arch = "wasm32")]
            {
                let name_value = name.read().trim().to_string();
                let subscribe = *newsletter_consent.read();
                // Someone who ticked "also create my account" has already told us
                // where they want to end up, so send them there instead of
                // interrupting with a modal that asks the same question again.
                let wants_account = *account_consent.read();
                let mut show_upsell = show_upsell.clone();
                let mut freebies_message = freebies_message.clone();
                let mut freebies_error = freebies_error.clone();
                spawn_local(async move {
                    match send_freebies_email(language, &email_value, &name_value, subscribe).await {
                        Ok(message) => {
                            freebies_message.set(Some(message));
                            if wants_account {
                                navigator.push(Route::RegisterRoute { lang: language });
                            } else {
                                show_upsell.set(true);
                            }
                        }
                        Err(err) => {
                            freebies_error.set(Some(err));
                        }
                    }
                });
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                show_upsell.set(true);
            }
        }
    };

    let close_upsell = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
        }
    };

    let upsell_cta = {
        let mut show_upsell = show_upsell.clone();
        move |_| {
            show_upsell.set(false);
            navigator.push(Route::RegisterRoute { lang: language });
        }
    };

    rsx! {
        div { class: "freebies-page gradient-bg",
            UpsellPopup {
                lang: language,
                show: *show_upsell.read(),
                on_close: close_upsell,
                on_cta: upsell_cta,
            }
            section { class: "freebies-hero reveal-on-scroll",
                div { class: "container freebies-hero-grid",
                    div { class: "freebies-hero-copy fade-in-up reveal-item",
                        p { class: "eq-kicker freebies-eyebrow", { freebies_text(language, "hero.eyebrow") } }
                        h1 { class: "freebies-title",
                            { freebies_text(language, "hero.title") }
                            " "
                            span { { freebies_text(language, "hero.title_emphasis") } }
                        }
                        p { class: "freebies-subtitle",
                            { freebies_text(language, "hero.subtitle1") }
                        }
                        p { class: "freebies-subtitle freebies-subtitle--quiet",
                            { freebies_text(language, "hero.subtitle2") }
                        }
                        div { class: "freebies-offer",
                            for (icon, key) in [
                                ("book-open", "pill.1"),
                                ("unlock", "pill.2"),
                                ("layers", "pill.3"),
                                ("code", "pill.4"),
                                ("mail-open", "pill.5"),
                            ] {
                                div { class: "freebies-pill",
                                    i { class: icon }
                                    span { { freebies_text(language, key) } }
                                }
                            }
                        }
                        ul { class: "freebies-list",
                            li { { freebies_text(language, "list.1") } }
                            li { { freebies_text(language, "list.2") } }
                            li { { freebies_text(language, "list.3") } }
                            li { { freebies_text(language, "list.4") } }
                        }
                    }
                    // No `float-card` here any more: the card is sticky now, and a
                    // form that bobs up and down while you type in it is hostile.
                    div { class: "freebies-hero-card eq-panel reveal-item",
                        div { class: "freebies-card-header",
                            h3 { { freebies_text(language, "card.title") } }
                            p { { freebies_text(language, "card.body") } }
                        }
                        form { class: "freebies-form",
                            div { class: "form-group",
                                label { class: "form-label", { freebies_text(language, "form.name") } }
                                input {
                                    class: "form-input",
                                    r#type: "text",
                                    value: "{name.read()}",
                                    oninput: move |evt| {
                                        name_input.set(evt.value());
                                        show_error_for_name.set(false);
                                    },
                                    placeholder: "Taylor",
                                }
                            }
                            div { class: "form-group",
                                label { class: "form-label", { freebies_text(language, "form.email") } }
                                input {
                                    class: "form-input",
                                    r#type: "email",
                                    value: "{email.read()}",
                                    oninput: move |evt| {
                                        email_input.set(evt.value());
                                        show_error_for_email.set(false);
                                    },
                                    placeholder: "you@example.com",
                                }
                            }
                            // `label` rather than `div` so the whole row is a hit
                            // target — the checkbox alone is a ~16px tap target.
                            label { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *account_consent.read(),
                                    onclick: toggle_account,
                                }
                                span { { freebies_text(language, "form.account") } }
                            }
                            label { class: "consent-row",
                                input {
                                    r#type: "checkbox",
                                    checked: *newsletter_consent.read(),
                                    onclick: toggle_newsletter,
                                }
                                span { { freebies_text(language, "form.newsletter") } }
                            }
                            if *show_error.read() {
                                p { class: "form-hint error", { freebies_text(language, "form.error") } }
                            } else {
                                p { class: "form-hint", { freebies_text(language, "form.hint") } }
                            }
                            button {
                                class: "btn btn-primary-custom freebies-submit",
                                r#type: "button",
                                disabled: !can_continue,
                                onclick: open_upsell,
                                { freebies_text(language, "form.submit") }
                            }
                            // Skipping the email entirely is a legitimate path —
                            // the guides are readable without one — so signup gets
                            // its own quiet route out of the card.
                            button {
                                class: "freebies-skip",
                                r#type: "button",
                                onclick: go_to_register,
                                { freebies_text(language, "form.skip") }
                            }
                            p { class: "form-disclaimer",
                                { freebies_text(language, "form.member") }
                                " "
                                Link { to: Route::LoginRoute { lang: language }, { freebies_text(language, "form.login") } }
                            }
                        }
                    }
                }
            }

            // The three guides are real pages in this app, not downloadable assets.
            // Each card links straight to its route so the page delivers on its promise
            // without an email gate; the "email me all three" button below is a
            // convenience, not the paywall it used to be.
            section { class: "freebies-section reveal-on-scroll eq-band eq-band--mesh",
                div { class: "container",
                    div { class: "eq-index reveal-item",
                        span { class: "eq-index__rule" }
                        span { class: "eq-index__num", "01" }
                        span { { freebies_text(language, "library.badge") } }
                        span { class: "eq-index__rule" }
                    }
                    div { class: "freebies-section-title reveal-item",
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "library.title") } }
                        p { class: "eq-lede", { freebies_text(language, "library.body") } }
                    }
                    div { class: "freebies-grid",
                        { guide_card(
                            language,
                            "compass",
                            "01",
                            "library.card1.title",
                            "library.card1.body",
                            Route::BeginnerGuideRoute { lang: language },
                        ) }
                        { guide_card(
                            language,
                            "key",
                            "02",
                            "library.card2.title",
                            "library.card2.body",
                            Route::BrokerApiGuideRoute { lang: language },
                        ) }
                        { guide_card(
                            language,
                            "sliders",
                            "03",
                            "library.card3.title",
                            "library.card3.body",
                            Route::BotJsonGuideRoute { lang: language },
                        ) }
                    }
                    div { class: "freebies-cta",
                        button {
                            class: "btn btn-outline-custom freebies-ebook-cta",
                            r#type: "button",
                            onclick: open_upsell,
                            Icon { name: "send" }
                            { freebies_text(language, "library.email") }
                        }
                        p { class: "freebies-cta-note", { freebies_text(language, "library.note") } }
                        if let Some(message) = freebies_message.read().clone() {
                            p { class: "freebies-cta-note freebies-cta-note--ok", "{message}" }
                        }
                        if let Some(message) = freebies_error.read().clone() {
                            p { class: "form-hint error", "{message}" }
                        }
                    }
                }
            }

            section { class: "freebies-section reveal-on-scroll eq-band eq-band--tape",
                div { class: "container",
                    div { class: "eq-index reveal-item",
                        span { class: "eq-index__rule" }
                        span { class: "eq-index__num", "02" }
                        span { { freebies_text(language, "steps.badge") } }
                        span { class: "eq-index__rule" }
                    }
                    div { class: "freebies-section-title reveal-item",
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "steps.title") } }
                        p { class: "eq-lede", { freebies_text(language, "steps.body") } }
                    }
                    // A connected track rather than three loose cards: these steps
                    // are strictly ordered (you cannot paper trade something you
                    // have not walked forward), and the rail says so visually.
                    ol { class: "freebies-track",
                        { track_step(language, "user-plus", "01", "steps.card1.title", "steps.card1.body") }
                        { track_step(language, "flask", "02", "steps.card2.title", "steps.card2.body") }
                        { track_step(language, "shield-check", "03", "steps.card3.title", "steps.card3.body") }
                    }
                }
            }

            section { class: "freebies-section freebies-bonus reveal-on-scroll eq-band eq-band--glow",
                div { class: "container freebies-bonus-grid",
                    div { class: "freebies-bonus-copy reveal-item",
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "bonus.title") } }
                        p { { freebies_text(language, "bonus.body") } }
                        ul { class: "freebies-bonus-list",
                            li { { freebies_text(language, "bonus.list1") } }
                            li { { freebies_text(language, "bonus.list2") } }
                            li { { freebies_text(language, "bonus.list3") } }
                        }
                    }
                    div { class: "freebies-bonus-card eq-panel eq-panel--accent reveal-item",
                        h3 { class: "eq-display eq-display--md", { freebies_text(language, "bonus.how") } }
                        div { class: "freebies-steps",
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "01" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step1.title") } }
                                    p { { freebies_text(language, "bonus.step1.body") } }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "02" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step2.title") } }
                                    p { { freebies_text(language, "bonus.step2.body") } }
                                }
                            }
                            div { class: "freebies-step",
                                span { class: "freebies-step-number", "03" }
                                div {
                                    h4 { { freebies_text(language, "bonus.step3.title") } }
                                    p { { freebies_text(language, "bonus.step3.body") } }
                                }
                            }
                        }
                        Link { class: "btn btn-outline-custom freebies-secondary", to: Route::RegisterRoute { lang: language }, { freebies_text(language, "bonus.cta") } }
                    }
                }
            }
        }
    }
}

/// One of the three guides. The whole card is a link — the guide is the point of
/// the page, so nothing about reaching it should require aiming at a small
/// "read more" target.
fn guide_card(
    lang: Language,
    icon: &'static str,
    index: &'static str,
    title_key: &'static str,
    body_key: &'static str,
    to: Route,
) -> Element {
    rsx! {
        Link { class: "freebies-card freebies-card--guide reveal-item", to,
            div { class: "freebies-card-top",
                div { class: "freebies-card-icon",
                    i { class: icon }
                }
                span { class: "freebies-card-index", "{index}" }
            }
            h3 { { freebies_text(lang, title_key) } }
            p { { freebies_text(lang, body_key) } }
            span { class: "freebies-card-read",
                { freebies_text(lang, "library.read") }
                Icon { name: "arrow-right" }
            }
        }
    }
}

/// One rung of the "first week" track. An `<li>` inside an ordered list rather
/// than a card, because the sequence is the message — the CSS draws a rail
/// through the markers to make that legible at a glance.
fn track_step(
    lang: Language,
    icon: &'static str,
    index: &'static str,
    title_key: &'static str,
    body_key: &'static str,
) -> Element {
    rsx! {
        li { class: "freebies-track__step reveal-item",
            div { class: "freebies-track__marker",
                i { class: icon }
            }
            div { class: "freebies-track__body",
                span { class: "freebies-track__index", "{index}" }
                h3 { class: "freebies-track__title", { freebies_text(lang, title_key) } }
                p { class: "freebies-track__copy", { freebies_text(lang, body_key) } }
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
async fn send_freebies_email(
    language: Language,
    email: &str,
    name: &str,
    subscribe_newsletter: bool,
) -> Result<String, String> {
    let body = serde_json::json!({
        "email": email,
        "name": if name.is_empty() { None } else { Some(name) },
        "subscribe_newsletter": subscribe_newsletter,
        // The guides are localised routes, so the mail needs to know which
        // locale to link; without this a pt-BR reader gets English links.
        "lang": language.as_path(),
    });
    let _ = grpc_text("POST", "/api/freebies/send", Some(body.to_string())).await?;
    Ok(freebies_text(language, "status.sent").to_string())
}

#[cfg(not(target_arch = "wasm32"))]
async fn send_freebies_email(
    language: Language,
    _email: &str,
    _name: &str,
    _subscribe_newsletter: bool,
) -> Result<String, String> {
    Err(freebies_text(language, "error.web_only").into())
}
