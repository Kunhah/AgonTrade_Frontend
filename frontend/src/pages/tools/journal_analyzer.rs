//! `/tools/trade-journal` — the Trade Journal Analyzer, online.
//!
//! A CSV of closed trades in, the numbers a win rate hides out: profit factor,
//! expectancy, maximum drawdown, and the longest losing streak. Ported from
//! the downloadable analyzer so the two agree, and kept entirely in the
//! browser — a trade history is not something to upload to read.
//!
//! # Parsing choices worth knowing about
//!
//! The delimiter is sniffed rather than asked for, because exports from
//! European locales are semicolon-separated and nobody reads that setting
//! before dragging a file in. Amounts are parsed against the same ambiguity:
//! `1.234,56` and `1,234.56` are both real exports of the same number, and
//! accountancy parentheses mean a loss.

#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
use dioxus::prelude::*;

use crate::components::free_tool_gate::{fetch_quota, AccountWall, QuotaBadge, ToolQuota};
// The run is spent from inside the browser-only path; on a native build
// (SSG prerender, tests) nothing here calls the meter.
#[cfg(target_arch = "wasm32")]
use crate::components::free_tool_gate::{spend, Spend};
use crate::i18n::Language;
use crate::pages::tools::{tools_text, OtherTools, JOURNAL_ANALYZER};
use crate::seo::{apply_seo, journal_tool_seo};

/// Column names an export might use for realised P&L, lower-cased.
const PNL_HEADERS: &[&str] = &[
    "pnl",
    "p&l",
    "profit",
    "net pnl",
    "net_pnl",
    "realized pnl",
    "realized_pnl",
    "realised pnl",
    "closed pnl",
    "closed_pnl",
    "realized profit",
];

/// Column names that order the trades. Optional: without one the file order
/// is used, which is right for an export that is already chronological and
/// wrong only for the drawdown figure on a shuffled file.
const DATE_HEADERS: &[&str] = &[
    "close time",
    "close date",
    "closed at",
    "exit time",
    "date",
    "timestamp",
];

#[derive(Clone, Debug, PartialEq)]
pub struct JournalStats {
    pub trades: usize,
    pub net: f64,
    pub win_rate: f64,
    pub gross_win: f64,
    pub gross_loss: f64,
    /// `None` when there are no losses at all — an infinite profit factor is a
    /// short sample, not a good system, and printing "∞" says so.
    pub profit_factor: Option<f64>,
    pub expectancy: f64,
    pub max_drawdown: f64,
    pub average_win: Option<f64>,
    pub average_loss: Option<f64>,
    pub best: f64,
    pub worst: f64,
    pub longest_win_streak: usize,
    pub longest_loss_streak: usize,
    /// True when the file had no date column, so the drawdown depends on the
    /// order the rows happened to be in.
    pub unordered: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JournalError {
    TooShort,
    NoPnlColumn,
    NoNumbers,
}

/// Split a CSV into rows, honouring quotes and doubled quotes.
fn split_rows(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();

    while let Some(character) = chars.next() {
        match character {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == delimiter && !quoted => {
                row.push(std::mem::take(&mut field));
            }
            '\r' | '\n' if !quoted => {
                if character == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                row.push(std::mem::take(&mut field));
                if row.iter().any(|value| !value.trim().is_empty()) {
                    out.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            c => field.push(c),
        }
    }
    row.push(field);
    if row.iter().any(|value| !value.trim().is_empty()) {
        out.push(row);
    }
    out
}

/// Whichever separator appears most often outside the obvious decimal use.
fn sniff_delimiter(text: &str) -> char {
    let count = |needle: char| text.chars().filter(|c| *c == needle).count();
    let (comma, semicolon, tab) = (count(','), count(';'), count('\t'));
    if semicolon > comma && semicolon >= tab {
        ';'
    } else if tab > comma {
        '\t'
    } else {
        ','
    }
}

/// Parse an amount out of whatever an exchange decided a number looks like.
pub fn parse_amount(value: &str) -> Option<f64> {
    let raw = value.trim();
    let negative = raw.starts_with('(') && raw.ends_with(')');
    let cleaned: String = raw
        .chars()
        .filter(|c| !matches!(c, '(' | ')' | '$' | '€' | '£' | '¥' | ' ' | '\u{a0}' | '\''))
        .collect();
    let last_comma = cleaned.rfind(',');
    let last_dot = cleaned.rfind('.');
    let normalised = match (last_comma, last_dot) {
        // Both present: the rightmost one is the decimal point.
        (Some(comma), Some(dot)) if comma > dot => cleaned.replace('.', "").replace(',', "."),
        (Some(_), Some(_)) => cleaned.replace(',', ""),
        // A lone comma is a decimal point only when it sits in decimal
        // position; otherwise it groups thousands.
        (Some(comma), None) => {
            if cleaned.len() - comma <= 3 {
                cleaned.replacen(',', ".", 1)
            } else {
                cleaned.replace(',', "")
            }
        }
        _ => cleaned,
    };
    let parsed = normalised.parse::<f64>().ok()?;
    if !parsed.is_finite() {
        return None;
    }
    Some(if negative { -parsed.abs() } else { parsed })
}

pub fn analyze(text: &str) -> Result<JournalStats, JournalError> {
    let rows = split_rows(text, sniff_delimiter(text));
    if rows.len() < 2 {
        return Err(JournalError::TooShort);
    }
    let header: Vec<String> = rows[0]
        .iter()
        .map(|value| value.trim().to_lowercase())
        .collect();
    let pnl_index = header
        .iter()
        .position(|name| PNL_HEADERS.contains(&name.as_str()))
        .ok_or(JournalError::NoPnlColumn)?;
    let date_index = header
        .iter()
        .position(|name| DATE_HEADERS.contains(&name.as_str()));

    // (sort key, file order, pnl). The file order breaks ties so equal
    // timestamps keep the order the exchange wrote them in.
    let mut records: Vec<(Option<String>, usize, f64)> = rows[1..]
        .iter()
        .enumerate()
        .filter_map(|(order, row)| {
            let pnl = parse_amount(row.get(pnl_index)?)?;
            let key = date_index
                .and_then(|index| row.get(index))
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty());
            Some((key, order, pnl))
        })
        .collect();
    if records.is_empty() {
        return Err(JournalError::NoNumbers);
    }

    // Sorting on the raw timestamp string is correct for ISO-8601 and every
    // big-endian export, and harmless otherwise: a format it cannot order
    // (US-style `3/7/2026`) sorts to something arbitrary but stable, which is
    // no worse than the file order it replaces. Only the drawdown depends on
    // the sequence, and the page says so when there was no date column at all.
    let ordered = date_index.is_some() && records.iter().all(|(key, _, _)| key.is_some());
    if ordered {
        records.sort_by(|left, right| {
            left.0
                .cmp(&right.0)
                .then_with(|| left.1.cmp(&right.1))
        });
    }

    let pnl: Vec<f64> = records.iter().map(|(_, _, value)| *value).collect();
    let mut equity = 0.0_f64;
    let mut peak = 0.0_f64;
    let mut max_drawdown = 0.0_f64;
    let mut wins: Vec<f64> = Vec::new();
    let mut losses: Vec<f64> = Vec::new();
    let (mut win_streak, mut loss_streak) = (0_usize, 0_usize);
    let (mut longest_win, mut longest_loss) = (0_usize, 0_usize);

    for value in &pnl {
        equity += value;
        peak = peak.max(equity);
        max_drawdown = max_drawdown.max(peak - equity);
        if *value > 0.0 {
            wins.push(*value);
            win_streak += 1;
            loss_streak = 0;
            longest_win = longest_win.max(win_streak);
        } else if *value < 0.0 {
            losses.push(*value);
            loss_streak += 1;
            win_streak = 0;
            longest_loss = longest_loss.max(loss_streak);
        }
        // A scratch trade breaks neither streak: it is not a result.
    }

    let gross_win: f64 = wins.iter().sum();
    let gross_loss: f64 = losses.iter().sum::<f64>().abs();
    let trades = pnl.len();

    Ok(JournalStats {
        trades,
        net: equity,
        win_rate: wins.len() as f64 / trades as f64 * 100.0,
        gross_win,
        gross_loss,
        profit_factor: (gross_loss > 0.0).then(|| gross_win / gross_loss),
        expectancy: equity / trades as f64,
        max_drawdown,
        average_win: (!wins.is_empty()).then(|| gross_win / wins.len() as f64),
        average_loss: (!losses.is_empty()).then(|| -gross_loss / losses.len() as f64),
        best: pnl.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        worst: pnl.iter().copied().fold(f64::INFINITY, f64::min),
        longest_win_streak: longest_win,
        longest_loss_streak: longest_loss,
        unordered: !ordered,
    })
}

fn number(value: f64) -> String {
    if !value.is_finite() {
        return "—".to_string();
    }
    format!("{value:.2}")
}

fn journal_text(lang: Language, key: &'static str) -> &'static str {
    match lang {
        Language::EnUs => match key {
            "title" => "Turn closed trades into a verdict.",
            "subtitle" => "Export your closed positions and drop the file here. The browser reads it — the file is never uploaded, never stored, and never leaves this tab.",
            "pick" => "Choose a CSV of closed trades",
            "hint" => "Comma, semicolon or tab separated. It needs one column named pnl, profit, net pnl, realized pnl or closed pnl; a date column is optional but makes the drawdown meaningful.",
            "error.short" => "That file needs a header row and at least one completed trade.",
            "error.column" => "No P&L column found. Name it pnl, profit, net pnl, realized pnl, or closed pnl.",
            "error.numbers" => "No numeric P&L values in that column.",
            "error.read" => "That file could not be read as text.",
            "out.trades" => "Trades",
            "out.net" => "Net P&L",
            "out.win_rate" => "Win rate",
            "out.gross_win" => "Gross profit",
            "out.gross_loss" => "Gross loss",
            "out.factor" => "Profit factor",
            "out.expectancy" => "Expectancy per trade",
            "out.drawdown" => "Maximum drawdown",
            "out.avg_win" => "Average win",
            "out.avg_loss" => "Average loss",
            "out.best" => "Best trade",
            "out.worst" => "Worst trade",
            "out.streak" => "Longest win / loss streak",
            "note.unordered" => "No date column was found, so the drawdown was measured in the order the rows appear in the file. If that order is not chronological, treat the drawdown as indicative.",
            "note" => "Profit factor and expectancy describe the sample in front of them. A short history flatters both; the platform's walk-forward test is where an edge has to survive out of sample.",
            "infinite" => "no losses in sample",
            _ => key,
        },
        Language::PtBr => match key {
            "title" => "Transforme trades encerrados em um veredito.",
            "subtitle" => "Exporte suas posicoes encerradas e solte o arquivo aqui. O navegador le tudo — o arquivo nunca e enviado, nunca e armazenado e nunca sai desta aba.",
            "pick" => "Escolha um CSV de trades encerrados",
            "hint" => "Separado por virgula, ponto e virgula ou tabulacao. Precisa de uma coluna chamada pnl, profit, net pnl, realized pnl ou closed pnl; a coluna de data e opcional, mas da sentido ao drawdown.",
            "error.short" => "O arquivo precisa de um cabecalho e ao menos um trade encerrado.",
            "error.column" => "Nenhuma coluna de P&L encontrada. Nomeie como pnl, profit, net pnl, realized pnl ou closed pnl.",
            "error.numbers" => "Nenhum valor numerico de P&L nessa coluna.",
            "error.read" => "Nao foi possivel ler esse arquivo como texto.",
            "out.trades" => "Trades",
            "out.net" => "P&L liquido",
            "out.win_rate" => "Taxa de acerto",
            "out.gross_win" => "Lucro bruto",
            "out.gross_loss" => "Prejuizo bruto",
            "out.factor" => "Fator de lucro",
            "out.expectancy" => "Expectancia por trade",
            "out.drawdown" => "Drawdown maximo",
            "out.avg_win" => "Ganho medio",
            "out.avg_loss" => "Perda media",
            "out.best" => "Melhor trade",
            "out.worst" => "Pior trade",
            "out.streak" => "Maior sequencia de ganhos / perdas",
            "note.unordered" => "Nenhuma coluna de data foi encontrada, entao o drawdown seguiu a ordem das linhas no arquivo. Se essa ordem nao for cronologica, trate o numero como indicativo.",
            "note" => "Fator de lucro e expectancia descrevem a amostra a frente deles. Um historico curto favorece ambos; o teste walk-forward da plataforma e onde uma vantagem precisa sobreviver fora da amostra.",
            "infinite" => "sem perdas na amostra",
            _ => journal_text(Language::EnUs, key),
        },
        Language::Es => match key {
            "title" => "Convierte operaciones cerradas en un veredicto.",
            "subtitle" => "Exporta tus posiciones cerradas y suelta el archivo aqui. El navegador lo lee — el archivo nunca se sube, nunca se guarda y nunca sale de esta pestana.",
            "pick" => "Elige un CSV de operaciones cerradas",
            "hint" => "Separado por comas, punto y coma o tabulaciones. Necesita una columna llamada pnl, profit, net pnl, realized pnl o closed pnl; la columna de fecha es opcional pero da sentido al drawdown.",
            "error.short" => "El archivo necesita una fila de cabecera y al menos una operacion cerrada.",
            "error.column" => "No se encontro columna de P&L. Llamala pnl, profit, net pnl, realized pnl o closed pnl.",
            "error.numbers" => "No hay valores numericos de P&L en esa columna.",
            "error.read" => "No se pudo leer ese archivo como texto.",
            "out.trades" => "Operaciones",
            "out.net" => "P&L neto",
            "out.win_rate" => "Porcentaje de aciertos",
            "out.gross_win" => "Beneficio bruto",
            "out.gross_loss" => "Perdida bruta",
            "out.factor" => "Factor de beneficio",
            "out.expectancy" => "Expectativa por operacion",
            "out.drawdown" => "Drawdown maximo",
            "out.avg_win" => "Ganancia media",
            "out.avg_loss" => "Perdida media",
            "out.best" => "Mejor operacion",
            "out.worst" => "Peor operacion",
            "out.streak" => "Mayor racha de ganancias / perdidas",
            "note.unordered" => "No se encontro columna de fecha, asi que el drawdown se midio en el orden de las filas del archivo. Si ese orden no es cronologico, tomalo como indicativo.",
            "note" => "El factor de beneficio y la expectativa describen la muestra que tienen delante. Un historial corto favorece a ambos; el test walk-forward de la plataforma es donde una ventaja debe sobrevivir fuera de muestra.",
            "infinite" => "sin perdidas en la muestra",
            _ => journal_text(Language::EnUs, key),
        },
    }
}

#[component]
pub fn JournalAnalyzerToolPage(lang: Language) -> Element {
    let seo_content = journal_tool_seo(lang);
    use_effect(move || {
        apply_seo(&seo_content);
    });

    let mut stats = use_signal(|| None::<JournalStats>);
    let mut error = use_signal(String::new);
    let mut file_name = use_signal(String::new);
    let mut quota = use_signal(|| ToolQuota::unmetered(JOURNAL_ANALYZER));
    let mut walled = use_signal(|| false);

    use_future(move || async move {
        let current = fetch_quota(JOURNAL_ANALYZER).await;
        walled.set(current.metered && current.requires_account);
        quota.set(current);
    });

    let on_file = move |event: FormEvent| {
        let files = event.files();
        spawn(async move {
            let Some(file) = files.into_iter().next() else {
                return;
            };
            file_name.set(file.name());
            #[cfg(target_arch = "wasm32")]
            {
                let Ok(bytes) = file.read_bytes().await else {
                    error.set(journal_text(lang, "error.read").to_string());
                    return;
                };
                let Ok(text) = String::from_utf8(bytes.to_vec()) else {
                    error.set(journal_text(lang, "error.read").to_string());
                    return;
                };
                // Parse first, spend second: a file the tool cannot read has
                // not used anything up.
                match analyze(&text) {
                    Err(problem) => {
                        stats.set(None);
                        error.set(
                            journal_text(
                                lang,
                                match problem {
                                    JournalError::TooShort => "error.short",
                                    JournalError::NoPnlColumn => "error.column",
                                    JournalError::NoNumbers => "error.numbers",
                                },
                            )
                            .to_string(),
                        );
                    }
                    Ok(report) => {
                        error.set(String::new());
                        match spend(JOURNAL_ANALYZER).await {
                            Spend::Allowed(current) => {
                                quota.set(current);
                                stats.set(Some(report));
                            }
                            Spend::Exhausted(current) => {
                                quota.set(current);
                                walled.set(true);
                                stats.set(None);
                            }
                        }
                    }
                }
            }
        });
    };

    let report = stats.read().clone();
    let is_walled = *walled.read();

    rsx! {
        div { class: "tools-page gradient-bg",
            section { class: "tool-hero",
                div { class: "container",
                    p { class: "agon-kicker", { tools_text(lang, "shell.private") } }
                    h1 { class: "tools-title", { journal_text(lang, "title") } }
                    p { class: "tools-subtitle", { journal_text(lang, "subtitle") } }
                    QuotaBadge { lang, quota: quota.read().clone() }
                }
            }
            section { class: "container tool-body",
                if is_walled {
                    AccountWall { lang }
                } else {
                    div { class: "tool-form agon-panel",
                        label { class: "form-label", { journal_text(lang, "pick") } }
                        input {
                            class: "form-input",
                            r#type: "file",
                            accept: ".csv,text/csv,text/plain",
                            onchange: on_file,
                        }
                        p { class: "tool-note", { journal_text(lang, "hint") } }
                        if !file_name.read().is_empty() {
                            p { class: "tool-file", "{file_name}" }
                        }
                        if !error.read().is_empty() {
                            p { class: "tool-error", "{error}" }
                        }
                    }

                    if let Some(report) = report {
                        div { class: "tool-results agon-panel",
                            StatRow { label: journal_text(lang, "out.trades"), value: report.trades.to_string(), emphasis: false }
                            StatRow { label: journal_text(lang, "out.net"), value: number(report.net), emphasis: true }
                            StatRow { label: journal_text(lang, "out.win_rate"), value: format!("{}%", number(report.win_rate)), emphasis: false }
                            StatRow { label: journal_text(lang, "out.gross_win"), value: number(report.gross_win), emphasis: false }
                            StatRow { label: journal_text(lang, "out.gross_loss"), value: number(-report.gross_loss), emphasis: false }
                            StatRow {
                                label: journal_text(lang, "out.factor"),
                                value: match report.profit_factor {
                                    Some(factor) => number(factor),
                                    None => journal_text(lang, "infinite").to_string(),
                                },
                                emphasis: true,
                            }
                            StatRow { label: journal_text(lang, "out.expectancy"), value: number(report.expectancy), emphasis: true }
                            StatRow { label: journal_text(lang, "out.drawdown"), value: number(report.max_drawdown), emphasis: true }
                            StatRow {
                                label: journal_text(lang, "out.avg_win"),
                                value: report.average_win.map(number).unwrap_or_else(|| "—".to_string()),
                                emphasis: false,
                            }
                            StatRow {
                                label: journal_text(lang, "out.avg_loss"),
                                value: report.average_loss.map(number).unwrap_or_else(|| "—".to_string()),
                                emphasis: false,
                            }
                            StatRow { label: journal_text(lang, "out.best"), value: number(report.best), emphasis: false }
                            StatRow { label: journal_text(lang, "out.worst"), value: number(report.worst), emphasis: false }
                            StatRow {
                                label: journal_text(lang, "out.streak"),
                                value: format!("{} / {}", report.longest_win_streak, report.longest_loss_streak),
                                emphasis: false,
                            }
                            if report.unordered {
                                p { class: "tool-note tool-note--warn", { journal_text(lang, "note.unordered") } }
                            }
                            p { class: "tool-note", { journal_text(lang, "note") } }
                        }
                    }
                }
            }
            OtherTools { lang, current: JOURNAL_ANALYZER.to_string() }
        }
    }
}

#[component]
fn StatRow(label: String, value: String, emphasis: bool) -> Element {
    rsx! {
        div { class: if emphasis { "tool-result tool-result--strong" } else { "tool-result" },
            span { class: "tool-result-label", "{label}" }
            span { class: "tool-result-value", "{value}" }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "date,pnl\n2026-01-01,100\n2026-01-02,-40\n2026-01-03,-30\n2026-01-04,70\n";

    #[test]
    fn the_headline_numbers_match_a_hand_worked_example() {
        let stats = analyze(SAMPLE).expect("valid file");
        assert_eq!(stats.trades, 4);
        assert!((stats.net - 100.0).abs() < 1e-9);
        assert!((stats.win_rate - 50.0).abs() < 1e-9);
        assert!((stats.gross_win - 170.0).abs() < 1e-9);
        assert!((stats.gross_loss - 70.0).abs() < 1e-9);
        assert!((stats.profit_factor.expect("has losses") - 170.0 / 70.0).abs() < 1e-9);
        assert!((stats.expectancy - 25.0).abs() < 1e-9);
        // Equity runs 100, 60, 30, 100: the trough is 70 below the peak.
        assert!((stats.max_drawdown - 70.0).abs() < 1e-9);
        assert_eq!(stats.longest_loss_streak, 2);
        assert_eq!(stats.longest_win_streak, 1);
        assert!(!stats.unordered);
    }

    #[test]
    fn rows_are_ordered_by_date_before_the_drawdown_is_measured() {
        // Same four trades, worst-first in the file. Chronologically the
        // drawdown is 70; in file order it would be 0.
        let shuffled =
            "date,pnl\n2026-01-02,-40\n2026-01-03,-30\n2026-01-01,100\n2026-01-04,70\n";
        let stats = analyze(shuffled).expect("valid file");
        assert!((stats.max_drawdown - 70.0).abs() < 1e-9);
        assert_eq!(stats.longest_loss_streak, 2);
    }

    #[test]
    fn a_file_without_dates_says_so_rather_than_pretending() {
        let stats = analyze("pnl\n100\n-40\n").expect("valid file");
        assert!(stats.unordered);
    }

    #[test]
    fn semicolon_exports_with_european_decimals_parse() {
        let stats = analyze("date;pnl\n2026-01-01;1.234,50\n2026-01-02;-234,50\n")
            .expect("valid file");
        assert_eq!(stats.trades, 2);
        assert!((stats.net - 1_000.0).abs() < 1e-9);
    }

    #[test]
    fn accountancy_parentheses_are_losses() {
        assert_eq!(parse_amount("(1,234.50)"), Some(-1234.5));
        assert_eq!(parse_amount("$2 500"), Some(2500.0));
        assert_eq!(parse_amount("1.234,56"), Some(1234.56));
        // A comma with three digits behind it is a thousands separator, not a
        // three-decimal price: "1,234" is a thousand and change in every
        // export that writes it, and reading it as 1.234 would divide a P&L
        // by a thousand silently.
        assert_eq!(parse_amount("1,234"), Some(1234.0));
        assert_eq!(parse_amount("12,345"), Some(12345.0));
        assert_eq!(parse_amount("-12,34"), Some(-12.34));
        assert_eq!(parse_amount("not a number"), None);
    }

    #[test]
    fn quoted_fields_containing_the_delimiter_survive() {
        let text = "note,pnl\n\"sold, then re-entered\",42\n";
        let stats = analyze(text).expect("valid file");
        assert_eq!(stats.trades, 1);
        assert!((stats.net - 42.0).abs() < 1e-9);
    }

    #[test]
    fn an_all_winners_file_reports_no_profit_factor_rather_than_infinity() {
        let stats = analyze("pnl\n10\n20\n").expect("valid file");
        assert_eq!(stats.profit_factor, None);
        assert_eq!(stats.average_loss, None);
    }

    #[test]
    fn unusable_files_are_named_not_guessed() {
        assert_eq!(analyze("pnl\n"), Err(JournalError::TooShort));
        assert_eq!(analyze("date,size\n2026-01-01,3\n"), Err(JournalError::NoPnlColumn));
        assert_eq!(analyze("pnl\nn/a\n"), Err(JournalError::NoNumbers));
    }
}
