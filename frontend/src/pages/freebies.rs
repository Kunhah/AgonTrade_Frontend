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
            "hero.eyebrow" => "Free offline tool + guides · no card",
            "hero.title" => "Size the risk before",
            "hero.title_emphasis" => "you place the trade.",
            "hero.subtitle1" => "Download the AgonTrade Trade Risk Card: a small offline calculator that turns your account size, entry, stop, and risk limit into a position size, maximum loss, and target price.",
            "hero.subtitle2" => "It is a separate free tool alongside Vision, not a trial of the platform. Keep the file, use it offline, and use the guides below when you are ready to test an idea properly.",
            "pill.1" => "Free offline download",
            "pill.2" => "No account or API key",
            "pill.3" => "Position size from a stop",
            "pill.4" => "Works on phone or desktop",
            "pill.5" => "Unsubscribe anytime",
            "list.1" => "Calculate the dollar amount you are willing to lose before entering",
            "list.2" => "Turn a stop distance into a position size and notional value",
            "list.3" => "Check the 1R, 2R, or custom target before taking the risk",
            "list.4" => "Keep Vision and the three guides for the next step: inspect, test, then decide",
            "card.title" => "Send me the free tool + guides",
            "card.body" => "Get the offline Trade Risk Card, the Vision download, and three practical guides in one email. Or download either tool immediately below.",
            "form.name" => "Name",
            "form.email" => "Email",
            "form.account" => "Also create my free AgonTrade account (3 bots, 10 backtests a day, paper trading).",
            "form.newsletter" => "Email me new strategy research, including the ideas that failed.",
            "form.error" => "Add your email so we know where to send them.",
            "form.hint" => "Both boxes are optional. Unsubscribe anytime.",
            "form.submit" => "Send the free tools + guides",
            "form.skip" => "Skip this — just create my free account",
            "form.member" => "Already a member?",
            "form.login" => "Log in",
            "risk.badge" => "The new micro-tool",
            "online.badge" => "No download needed",
            "online.title" => "Or run them here, in the browser.",
            "online.body" => "The sizer and the journal analyzer also work as pages on this site, alongside two more: a buy-and-hold portfolio backtest and the chart reader. No account, no zip file — a daily free allowance, and a free account when you want past it.",
            "online.cta" => "Open the free tools",
            "risk.title" => "Know your size before you know your story.",
            "risk.body" => "A single offline file for the decision that is easiest to get wrong under pressure: how much to buy or sell when your stop defines the loss you can accept.",
            "risk.point1.title" => "Set the loss limit",
            "risk.point1.body" => "Enter account equity and the percentage you can afford to lose on this one idea.",
            "risk.point2.title" => "Add entry and stop",
            "risk.point2.body" => "The card converts the distance between them into a unit size and total notional.",
            "risk.point3.title" => "Check the payoff",
            "risk.point3.body" => "See a target at 1R, 2R, or any multiple before you commit capital.",
            "risk.cta" => "Download the Trade Risk Card (.zip)",
            "risk.note" => "Standard ZIP · extract and open the included file in any browser · works offline · no data leaves your device",
            "journal.badge" => "Also free: review your trades",
            "journal.title" => "Turn closed trades into a verdict.",
            "journal.body" => "The Trade Journal Analyzer reads a CSV of completed P&L and calculates the numbers a win-rate screenshot leaves out: profit factor, expectancy, drawdown, and streaks.",
            "journal.point1.title" => "Drop in a CSV",
            "journal.point1.body" => "Export your closed trades, or keep a simple file with one P&L value per row.",
            "journal.point2.title" => "Read the whole result",
            "journal.point2.body" => "See net P&L, win rate, average win and loss, profit factor, and maximum drawdown.",
            "journal.point3.title" => "Keep it private",
            "journal.point3.body" => "The browser reads the file locally. It is never uploaded, saved, or sent to us.",
            "journal.cta" => "Download the Journal Analyzer (.zip)",
            "journal.note" => "Standard ZIP · works offline after extraction · accepts comma, semicolon, or tab CSV files",
            "vision.badge" => "Also free: chart reader",
            "vision.title" => "One chart in. Evidence out.",
            "vision.body" => "Vision does one job exceptionally well: it measures a chart image, reconstructs the visible price series, and runs a clear market scan over it. No exchange key, no funded account, no opaque confidence score.",
            "vision.point1.title" => "Capture",
            "vision.point1.body" => "Use a screenshot or a camera photo of any candlestick chart.",
            "vision.point2.title" => "Inspect",
            "vision.point2.body" => "Get the recovered bars, structure, plan, invalidation, and quality warnings.",
            "vision.point3.title" => "Take it further",
            "vision.point3.body" => "Export CSV, then use the full platform when you are ready to test the idea.",
            "vision.cta" => "Download Vision for Android",
            "vision.note" => "Android 7+ · arm64 phones · free account includes 20 readings a day",
            "vision.secondary" => "See installation details",
            "library.badge" => "The workflow guides",
            "library.title" => "Make the reading useful",
            "library.body" => "The downloadable reader gives you evidence. These three guides help you turn it into a safe, testable process.",
            "library.card1.title" => "Find your strategy in 1 minute",
            "library.card1.body" => "Answer a few questions about how you want to trade and get matched to a preset — with each one labelled honestly as validated or experimental.",
            "library.card2.title" => "Connect your exchange safely",
            "library.card2.body" => "Exactly which API permissions to switch on, and which to leave off. Keys carrying withdrawal rights are rejected at connect time, by design.",
            "library.card3.title" => "Every bot option, explained",
            "library.card3.body" => "The full configuration reference: what each field does, sensible starting values, and the raw JSON the engine actually reads.",
            "library.read" => "Read it now",
            "library.email" => "Email me the free tools + guides",
            "library.note" => "One email with the offline Risk Card, Vision, and all three guide links.",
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
            "status.sent" => "Sent. Check your inbox for both tools and the three guides.",
            "error.web_only" => "Emailing the guides is only supported in the web build.",
            _ => key,
        },
        Language::PtBr => match key {
            "error.vault_email" => "Adicione seu e-mail acima e enviaremos os guias para la.",
            "hero.eyebrow" => "Ferramenta offline + guias · sem cartão",
            "hero.title" => "Defina o risco antes de",
            "hero.title_emphasis" => "entrar na operação.",
            "hero.subtitle1" => "Baixe o Cartão de Risco AgonTrade: uma pequena calculadora offline que transforma saldo, entrada, stop e limite de risco em tamanho de posição, perda máxima e preço-alvo.",
            "hero.subtitle2" => "É uma ferramenta separada e gratuita ao lado do Vision, não um teste da plataforma. Guarde o arquivo e use offline quando precisar.",
            "pill.1" => "Download offline grátis",
            "pill.2" => "Sem conta ou chave de API",
            "pill.3" => "Tamanho pela distância do stop",
            "pill.4" => "Funciona no celular ou desktop",
            "pill.5" => "Cancele quando quiser",
            "list.1" => "Leia OHLC e volume relativo de uma captura ou foto pela câmera",
            "list.2" => "Veja setup, invalidação e evidência contrária em uma única leitura",
            "list.3" => "Exporte a série recuperada como CSV para sua própria análise",
            "list.4" => "Use os três guias para levar uma ideia de gráfico a um processo testado",
            "card.title" => "Envie as ferramentas + os guias",
            "card.body" => "Receba o Cartão de Risco offline, o Vision e os três guias práticos em um único e-mail. Ou baixe as ferramentas agora logo abaixo.",
            "form.name" => "Nome",
            "form.email" => "E-mail",
            "form.account" => "Tambem quero minha conta gratuita na AgonTrade (3 bots, 10 backtests por dia, paper trading).",
            "form.newsletter" => "Quero receber novas pesquisas de estrategia, inclusive as ideias que falharam.",
            "form.error" => "Adicione seu e-mail para sabermos onde enviar.",
            "form.hint" => "As duas caixas sao opcionais. Cancele quando quiser.",
            "form.submit" => "Enviar ferramentas + guias",
            "form.skip" => "Pular isto — quero so a conta gratuita",
            "form.member" => "Ja e membro?",
            "form.login" => "Entrar",
            "risk.badge" => "A nova micro-ferramenta",
            "online.badge" => "Sem download",
            "online.title" => "Ou use tudo aqui, no navegador.",
            "online.body" => "O calculador de tamanho e o analisador de diario tambem funcionam como paginas neste site, junto de mais dois: um backtest de carteira comprar e segurar e o leitor de graficos. Sem conta, sem zip — um limite gratuito diario e uma conta gratuita quando quiser ir alem.",
            "online.cta" => "Abrir as ferramentas gratuitas",
            "risk.title" => "Saiba o tamanho antes da narrativa.",
            "risk.body" => "Um arquivo offline para a decisão que é mais fácil errar sob pressão: quanto comprar ou vender quando o stop define a perda aceitável.",
            "risk.point1.title" => "Defina a perda",
            "risk.point1.body" => "Informe o saldo e a porcentagem que pode perder nesta ideia.",
            "risk.point2.title" => "Informe entrada e stop",
            "risk.point2.body" => "O cartão converte a distância entre eles em unidades e valor nocional.",
            "risk.point3.title" => "Confira o retorno",
            "risk.point3.body" => "Veja um alvo em 1R, 2R ou qualquer múltiplo antes de comprometer capital.",
            "risk.cta" => "Baixar o Cartão de Risco (.zip)",
            "risk.note" => "ZIP padrão · extraia e abra o arquivo incluído em qualquer navegador · funciona offline · seus dados não saem do dispositivo",
            "journal.badge" => "Também grátis: revise suas operações",
            "journal.title" => "Transforme operações fechadas em um veredito.",
            "journal.body" => "O Analisador de Diário lê um CSV de P&L realizado e calcula o que uma captura de taxa de acerto não mostra: fator de lucro, expectativa, drawdown e sequências.",
            "journal.point1.title" => "Adicione um CSV",
            "journal.point1.body" => "Exporte as operações fechadas ou mantenha um arquivo simples com um valor de P&L por linha.",
            "journal.point2.title" => "Leia o resultado completo",
            "journal.point2.body" => "Veja P&L líquido, taxa de acerto, ganho e perda médios, fator de lucro e drawdown máximo.",
            "journal.point3.title" => "Mantenha privado",
            "journal.point3.body" => "O navegador lê o arquivo localmente. Ele nunca é enviado ou salvo por nós.",
            "journal.cta" => "Baixar o Analisador de Diário (.zip)",
            "journal.note" => "ZIP padrão · funciona offline após extrair · aceita CSV separado por vírgula, ponto e vírgula ou tabulação",
            "vision.badge" => "Também grátis: leitor de gráficos",
            "vision.title" => "Um gráfico entra. Evidência sai.",
            "vision.body" => "O Vision faz uma coisa muito bem: mede uma imagem de gráfico, reconstrói a série de preço visível e executa uma leitura clara do mercado. Sem chave de corretora, conta com saldo ou pontuação opaca de confiança.",
            "vision.point1.title" => "Capture",
            "vision.point1.body" => "Use uma captura de tela ou foto pela câmera de qualquer gráfico de candles.",
            "vision.point2.title" => "Inspecione",
            "vision.point2.body" => "Receba as barras recuperadas, estrutura, plano, invalidação e avisos de qualidade.",
            "vision.point3.title" => "Vá além",
            "vision.point3.body" => "Exporte CSV e use a plataforma completa quando estiver pronto para testar a ideia.",
            "vision.cta" => "Baixar Vision para Android",
            "vision.note" => "Android 7+ · celulares arm64 · conta grátis inclui 20 leituras por dia",
            "vision.secondary" => "Ver detalhes de instalação",
            "library.badge" => "Os guias de processo",
            "library.title" => "Faça a leitura valer",
            "library.body" => "O leitor baixável entrega evidência. Estes três guias ajudam você a transformá-la em um processo seguro e testável.",
            "library.card1.title" => "Encontre sua estrategia em 1 minuto",
            "library.card1.body" => "Responda algumas perguntas sobre como voce quer operar e receba um preset compativel — cada um marcado com honestidade como validado ou experimental.",
            "library.card2.title" => "Conecte sua corretora com seguranca",
            "library.card2.body" => "Exatamente quais permissoes de API ativar e quais deixar desligadas. Chaves com permissao de saque sao recusadas na conexao, de proposito.",
            "library.card3.title" => "Cada opcao do bot, explicada",
            "library.card3.body" => "A referencia completa de configuracao: o que cada campo faz, valores iniciais sensatos e o JSON bruto que o motor le de verdade.",
            "library.read" => "Ler agora",
            "library.email" => "Enviar ferramentas + os guias",
            "library.note" => "Um e-mail com o Cartão de Risco offline, o Vision e os links para os três guias.",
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
            "status.sent" => "Enviado. Veja as duas ferramentas e os três guias na sua caixa de entrada.",
            "error.web_only" => "O envio dos guias por e-mail so e suportado na versao web.",
            _ => freebies_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "error.vault_email" => "Agrega tu correo arriba y te enviamos las guias ahi.",
            "hero.eyebrow" => "Herramienta offline + guías · sin tarjeta",
            "hero.title" => "Define el riesgo antes de",
            "hero.title_emphasis" => "abrir la operación.",
            "hero.subtitle1" => "Descarga la Tarjeta de Riesgo AgonTrade: una pequeña calculadora offline que convierte saldo, entrada, stop y límite de riesgo en tamaño de posición, pérdida máxima y precio objetivo.",
            "hero.subtitle2" => "Es una herramienta gratis separada junto a Vision, no una prueba de la plataforma. Guarda el archivo y úsalo sin conexión cuando lo necesites.",
            "pill.1" => "Descarga offline gratis",
            "pill.2" => "Sin cuenta ni clave API",
            "pill.3" => "Tamaño desde el stop",
            "pill.4" => "Funciona en móvil y escritorio",
            "pill.5" => "Puedes darte de baja cuando quieras",
            "list.1" => "Lee OHLC y volumen relativo desde una captura o foto con cámara",
            "list.2" => "Ve el setup, la invalidación y la evidencia en contra en un solo análisis",
            "list.3" => "Exporta la serie recuperada como CSV para tu propio análisis",
            "list.4" => "Usa las tres guías para llevar una idea de gráfico a un proceso probado",
            "card.title" => "Envíame las herramientas + las guías",
            "card.body" => "Recibe la Tarjeta de Riesgo offline, Vision y las tres guías prácticas en un correo. O descarga las herramientas al instante más abajo.",
            "form.name" => "Nombre",
            "form.email" => "Correo",
            "form.account" => "Tambien quiero mi cuenta gratuita de AgonTrade (3 bots, 10 backtests al dia, paper trading).",
            "form.newsletter" => "Quiero recibir nuevas investigaciones de estrategia, incluidas las ideas que fallaron.",
            "form.error" => "Agrega tu correo para saber a donde enviarlas.",
            "form.hint" => "Ambas casillas son opcionales. Puedes darte de baja cuando quieras.",
            "form.submit" => "Enviar herramientas + guías",
            "form.skip" => "Omitir esto — solo quiero la cuenta gratuita",
            "form.member" => "Ya eres miembro?",
            "form.login" => "Ingresar",
            "risk.badge" => "La nueva micro-herramienta",
            "online.badge" => "Sin descarga",
            "online.title" => "O usalas aqui, en el navegador.",
            "online.body" => "El calculador de tamano y el analizador de diario tambien funcionan como paginas en este sitio, junto a dos mas: un backtest de cartera de comprar y mantener y el lector de graficos. Sin cuenta, sin zip — un limite gratuito diario y una cuenta gratuita cuando quieras pasarlo.",
            "online.cta" => "Abrir las herramientas gratuitas",
            "risk.title" => "Conoce el tamaño antes de la historia.",
            "risk.body" => "Un solo archivo offline para la decisión que es más fácil equivocarse bajo presión: cuánto comprar o vender cuando el stop define la pérdida aceptable.",
            "risk.point1.title" => "Define la pérdida",
            "risk.point1.body" => "Introduce saldo y el porcentaje que puedes perder en esta idea.",
            "risk.point2.title" => "Añade entrada y stop",
            "risk.point2.body" => "La tarjeta convierte la distancia entre ellos en unidades y valor nocional.",
            "risk.point3.title" => "Comprueba la recompensa",
            "risk.point3.body" => "Ve un objetivo en 1R, 2R o cualquier múltiplo antes de comprometer capital.",
            "risk.cta" => "Descargar la Tarjeta de Riesgo (.zip)",
            "risk.note" => "ZIP estándar · extrae y abre el archivo incluido en cualquier navegador · funciona offline · tus datos no salen del dispositivo",
            "journal.badge" => "También gratis: revisa tus operaciones",
            "journal.title" => "Convierte operaciones cerradas en un veredicto.",
            "journal.body" => "El Analizador de Diario lee un CSV de P&L realizado y calcula lo que una captura de tasa de acierto no muestra: factor de beneficio, expectativa, drawdown y rachas.",
            "journal.point1.title" => "Añade un CSV",
            "journal.point1.body" => "Exporta tus operaciones cerradas o guarda un archivo simple con un valor de P&L por fila.",
            "journal.point2.title" => "Lee el resultado completo",
            "journal.point2.body" => "Ve P&L neto, tasa de acierto, ganancia y pérdida medias, factor de beneficio y drawdown máximo.",
            "journal.point3.title" => "Mantén la privacidad",
            "journal.point3.body" => "El navegador lee el archivo localmente. Nunca se carga ni se guarda con nosotros.",
            "journal.cta" => "Descargar el Analizador de Diario (.zip)",
            "journal.note" => "ZIP estándar · funciona offline tras extraer · acepta CSV con coma, punto y coma o tabulación",
            "vision.badge" => "También gratis: lector de gráficos",
            "vision.title" => "Entra un gráfico. Sale evidencia.",
            "vision.body" => "Vision hace una cosa muy bien: mide una imagen de gráfico, reconstruye la serie de precios visible y ejecuta un análisis claro del mercado. Sin clave de exchange, cuenta con fondos ni porcentaje de confianza opaco.",
            "vision.point1.title" => "Captura",
            "vision.point1.body" => "Usa una captura de pantalla o una foto con cámara de cualquier gráfico de velas.",
            "vision.point2.title" => "Inspecciona",
            "vision.point2.body" => "Obtén las barras recuperadas, estructura, plan, invalidación y avisos de calidad.",
            "vision.point3.title" => "Llévalo más lejos",
            "vision.point3.body" => "Exporta CSV y usa la plataforma completa cuando estés listo para probar la idea.",
            "vision.cta" => "Descargar Vision para Android",
            "vision.note" => "Android 7+ · teléfonos arm64 · cuenta gratuita con 20 lecturas al día",
            "vision.secondary" => "Ver detalles de instalación",
            "library.badge" => "Las guías de proceso",
            "library.title" => "Haz útil la lectura",
            "library.body" => "El lector descargable te entrega evidencia. Estas tres guías te ayudan a convertirla en un proceso seguro y comprobable.",
            "library.card1.title" => "Encuentra tu estrategia en 1 minuto",
            "library.card1.body" => "Responde unas preguntas sobre como quieres operar y recibe un preset compatible — cada uno etiquetado con honestidad como validado o experimental.",
            "library.card2.title" => "Conecta tu exchange con seguridad",
            "library.card2.body" => "Exactamente que permisos de API activar y cuales dejar apagados. Las claves con permiso de retiro se rechazan al conectar, a proposito.",
            "library.card3.title" => "Cada opcion del bot, explicada",
            "library.card3.body" => "La referencia completa de configuracion: que hace cada campo, valores iniciales sensatos y el JSON crudo que el motor realmente lee.",
            "library.read" => "Leer ahora",
            "library.email" => "Enviarme las herramientas + las guías",
            "library.note" => "Un correo con la Tarjeta de Riesgo offline, Vision y los enlaces a las tres guías.",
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
            "status.sent" => "Enviado. Revisa tu bandeja de entrada para las dos herramientas y las tres guías.",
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
                                    Icon { name: icon, size: 18 }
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

            // The same tools without the download step. A visitor who came
            // here for a file often just wanted the answer the file gives, so
            // the online versions are offered before the zips, not after them.
            section { class: "freebies-section reveal-on-scroll",
                div { class: "container freebies-online",
                    div { class: "eq-index",
                        span { class: "eq-index__rule" }
                        span { { freebies_text(language, "online.badge") } }
                        span { class: "eq-index__rule" }
                    }
                    h2 { class: "eq-display eq-display--lg", { freebies_text(language, "online.title") } }
                    p { class: "eq-lede", { freebies_text(language, "online.body") } }
                    Link {
                        class: "btn btn-primary-custom",
                        to: Route::ToolsHubRoute { lang: language },
                        { freebies_text(language, "online.cta") }
                    }
                }
            }

            // The Risk Card is the new freebie: a deliberately narrow, local
            // tool that is useful before a visitor is ready for the platform.
            // It is a direct download rather than an email gate.
            section { class: "freebies-section freebies-vision reveal-on-scroll eq-band eq-band--glow",
                div { class: "container freebies-vision-grid",
                    div { class: "freebies-vision-copy reveal-item",
                        div { class: "eq-index",
                            span { class: "eq-index__rule" }
                            span { class: "eq-index__num", "01" }
                            span { { freebies_text(language, "risk.badge") } }
                            span { class: "eq-index__rule" }
                        }
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "risk.title") } }
                        p { class: "eq-lede", { freebies_text(language, "risk.body") } }
                        div { class: "freebies-vision-actions",
                            a {
                                class: "btn btn-primary-custom",
                                href: "/static/downloads/agontrade-trade-risk-card.zip",
                                download: "agontrade-trade-risk-card.zip",
                                Icon { name: "arrow-right" }
                                { freebies_text(language, "risk.cta") }
                            }
                        }
                        p { class: "freebies-vision-note", { freebies_text(language, "risk.note") } }
                    }
                    div { class: "freebies-vision-flow eq-panel reveal-item",
                        { vision_step(language, "shield", "01", "risk.point1.title", "risk.point1.body") }
                        { vision_step(language, "sliders", "02", "risk.point2.title", "risk.point2.body") }
                        { vision_step(language, "check", "03", "risk.point3.title", "risk.point3.body") }
                    }
                }
            }

            section { class: "freebies-section freebies-vision reveal-on-scroll eq-band eq-band--mesh",
                div { class: "container freebies-vision-grid",
                    div { class: "freebies-vision-copy reveal-item",
                        div { class: "eq-index",
                            span { class: "eq-index__rule" }
                            span { class: "eq-index__num", "02" }
                            span { { freebies_text(language, "journal.badge") } }
                            span { class: "eq-index__rule" }
                        }
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "journal.title") } }
                        p { class: "eq-lede", { freebies_text(language, "journal.body") } }
                        div { class: "freebies-vision-actions",
                            a {
                                class: "btn btn-primary-custom",
                                href: "/static/downloads/agontrade-trade-journal-analyzer.zip",
                                download: "agontrade-trade-journal-analyzer.zip",
                                Icon { name: "arrow-right" }
                                { freebies_text(language, "journal.cta") }
                            }
                        }
                        p { class: "freebies-vision-note", { freebies_text(language, "journal.note") } }
                    }
                    div { class: "freebies-vision-flow eq-panel reveal-item",
                        { vision_step(language, "upload", "01", "journal.point1.title", "journal.point1.body") }
                        { vision_step(language, "activity", "02", "journal.point2.title", "journal.point2.body") }
                        { vision_step(language, "lock", "03", "journal.point3.title", "journal.point3.body") }
                    }
                }
            }

            // Vision remains an independently useful free app, so it follows
            // the new offline tool as a companion offer rather than masquerading
            // as the new freebie.
            section { class: "freebies-section freebies-vision reveal-on-scroll eq-band eq-band--glow",
                div { class: "container freebies-vision-grid",
                    div { class: "freebies-vision-copy reveal-item",
                        div { class: "eq-index",
                            span { class: "eq-index__rule" }
                            span { class: "eq-index__num", "03" }
                            span { { freebies_text(language, "vision.badge") } }
                            span { class: "eq-index__rule" }
                        }
                        h2 { class: "eq-display eq-display--lg", { freebies_text(language, "vision.title") } }
                        p { class: "eq-lede", { freebies_text(language, "vision.body") } }
                        div { class: "freebies-vision-actions",
                            a {
                                class: "btn btn-primary-custom",
                                href: "/static/downloads/agontrade-vision-android-arm64.apk",
                                download: "agontrade-vision-android-arm64.apk",
                                Icon { name: "arrow-right" }
                                { freebies_text(language, "vision.cta") }
                            }
                            // DOWNLOAD-HIDDEN (owner, 2026-11-26; AG-051): /download is not linked
                            // until the Android app launches. Restore this Link with it.
                            // Link {
                            //     class: "btn btn-outline-custom",
                            //     to: Route::DownloadRoute { lang: language },
                            //     { freebies_text(language, "vision.secondary") }
                            // }
                        }
                        p { class: "freebies-vision-note", { freebies_text(language, "vision.note") } }
                    }
                    div { class: "freebies-vision-flow eq-panel reveal-item",
                        { vision_step(language, "camera", "01", "vision.point1.title", "vision.point1.body") }
                        { vision_step(language, "search", "02", "vision.point2.title", "vision.point2.body") }
                        { vision_step(language, "download", "03", "vision.point3.title", "vision.point3.body") }
                    }
                }
            }

            // The guides are real pages in this app rather than PDFs. Each card
            // opens directly, so the page delivers value without an email gate.
            section { class: "freebies-section reveal-on-scroll eq-band eq-band--mesh",
                div { class: "container",
                    div { class: "eq-index reveal-item",
                        span { class: "eq-index__rule" }
                        span { class: "eq-index__num", "04" }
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
                        span { class: "eq-index__num", "05" }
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
                    Icon { name: icon, size: 18 }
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

/// A compact three-step explanation of the downloadable, single-purpose tool.
/// It keeps the promise concrete without turning the freebie into a feature list
/// for the full trading platform.
fn vision_step(
    lang: Language,
    icon: &'static str,
    index: &'static str,
    title_key: &'static str,
    body_key: &'static str,
) -> Element {
    rsx! {
        div { class: "freebies-vision-step",
            div { class: "freebies-vision-step__icon",
                Icon { name: icon, size: 18 }
            }
            div {
                span { class: "freebies-vision-step__index", "{index}" }
                h3 { { freebies_text(lang, title_key) } }
                p { { freebies_text(lang, body_key) } }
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
                Icon { name: icon, size: 18 }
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
