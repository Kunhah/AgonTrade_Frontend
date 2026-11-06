// Research Data panel (dashboard Data workspace → "Data layer" tab).
//
// Three tabs over the unified data layer:
//   Catalog       — GET  /api/research/catalog?symbol=…  (what series exist)
//   Feature Screen— POST /api/research/feature-screen    (walk-forward IC per
//                   column + optional permutation p-values — the productized
//                   `ml_test --ic`)
//   My Datasets   — GET/POST/DELETE /api/datasets        (CSV uploads usable
//                   as ext: features)
//
// All payloads are serde_json::Value or small local mirrors — never bot-crate
// types (WASM build must not pull tokio/Decimal).

use dioxus::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::utils::http::{rest_json, rest_upload_csv};

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct CatalogEntryDto {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default)]
    first_ms: Option<i64>,
    #[serde(default)]
    last_ms: Option<i64>,
    #[serde(default)]
    rows: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct CatalogResponse {
    #[serde(default)]
    core: Vec<CatalogEntryDto>,
    #[serde(default)]
    user: Vec<CatalogEntryDto>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct ScreenColumnDto {
    #[serde(default)]
    name: String,
    #[serde(default)]
    mean_ic: f64,
    #[serde(default)]
    ic_t: f64,
    #[serde(default)]
    sign_stability: f64,
    #[serde(default)]
    perm_p: Option<f64>,
    #[serde(default)]
    coverage_pct: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct ScreenResponse {
    #[serde(default)]
    samples: usize,
    #[serde(default)]
    columns: Vec<ScreenColumnDto>,
    #[serde(default)]
    notes: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct DatasetDto {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    columns: Vec<String>,
    #[serde(default)]
    row_count: i64,
    #[serde(default)]
    size_bytes: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
struct DatasetsResponse {
    #[serde(default)]
    datasets: Vec<DatasetDto>,
    #[serde(default)]
    limits: Value,
}

fn fmt_ms(ms: Option<i64>) -> String {
    match ms {
        Some(v) if v > 0 => {
            let days_ago = (js_now_ms().saturating_sub(v)) / 86_400_000;
            let (y, m, d) = crate::components::bot_live_data::civil_from_days(v.div_euclid(86_400_000));
            if days_ago > 0 {
                format!("{y:04}-{m:02}-{d:02} ({days_ago}d ago)")
            } else {
                format!("{y:04}-{m:02}-{d:02}")
            }
        }
        _ => "—".to_string(),
    }
}

#[cfg(target_arch = "wasm32")]
fn js_now_ms() -> i64 {
    js_sys::Date::now() as i64
}
#[cfg(not(target_arch = "wasm32"))]
fn js_now_ms() -> i64 {
    0
}

/// Verdict chip mirroring the ml_test screen's honesty vocabulary.
fn verdict_for(col: &ScreenColumnDto) -> (&'static str, &'static str) {
    let significant = col.perm_p.map_or(col.ic_t.abs() >= 2.5, |p| p <= 0.05);
    if col.mean_ic.abs() >= 0.02 && col.sign_stability >= 0.75 && significant {
        ("stable signal", "#22c55e")
    } else if col.mean_ic.abs() >= 0.015 && col.sign_stability >= 0.6 {
        ("weak/marginal", "#eab308")
    } else {
        ("noise", "#94a3b8")
    }
}

/// FRED/daily macro series the data layer serves as `{"kind":"macro","dataset":…}`.
pub const MACRO_SERIES: [&str; 8] = ["SP500", "NASDAQCOM", "VIXCLS", "DTWEXBGS", "DGS10", "DGS2", "FNG", "SSUPPLY"];

pub const AXES: [(&str, &str); 5] = [
    ("funding", "Funding (rate, z, cum)"),
    ("taker_flow", "Order flow / OFI"),
    ("open_interest", "Open interest"),
    ("basis", "Spot–perp basis"),
    ("liquidations", "Liquidations"),
];

#[component]
pub fn ResearchDataPanel() -> Element {
    let mut tab = use_signal(|| 0usize);
    let mut symbol = use_signal(|| "BTCUSDT".to_string());

    // Catalog state
    let mut catalog = use_signal(CatalogResponse::default);
    let mut catalog_status = use_signal(String::new);

    // Feature-screen state
    let mut timeframe = use_signal(|| "1h".to_string());
    let mut horizon = use_signal(|| "12".to_string());
    let mut permutations_on = use_signal(|| false);
    let mut include_macro = use_signal(|| true);
    let mut axis_on = use_signal(|| AXES.iter().map(|(k, _)| (k.to_string(), true)).collect::<Vec<_>>());
    let mut dataset_on = use_signal(Vec::<String>::new);
    let mut screen = use_signal(ScreenResponse::default);
    let mut screen_status = use_signal(String::new);

    // Datasets state
    let mut datasets = use_signal(DatasetsResponse::default);
    let mut upload_name = use_signal(String::new);
    let mut upload_csv = use_signal(String::new);
    let mut dataset_status = use_signal(String::new);

    let mut load_catalog = move |_: ()| {
        let sym = symbol.read().trim().to_uppercase();
        if sym.is_empty() {
            return;
        }
        catalog_status.set("Loading…".to_string());
        spawn(async move {
            match rest_json::<CatalogResponse>(
                "GET",
                &format!("/api/research/catalog?symbol={sym}"),
                None,
            )
            .await
            {
                Ok(resp) => {
                    catalog.set(resp);
                    catalog_status.set(String::new());
                }
                Err(e) => catalog_status.set(format!("Catalog failed: {e}")),
            }
        });
    };

    // The catalogue for the default symbol is there on arrival, not behind a
    // button.
    use_hook(move || load_catalog(()));

    let load_datasets = move || {
        spawn(async move {
            if let Ok(resp) = rest_json::<DatasetsResponse>("GET", "/api/datasets", None).await {
                datasets.set(resp);
            }
        });
    };

    let run_screen = move |_| {
        let sym = symbol.read().trim().to_uppercase();
        if sym.is_empty() {
            return;
        }
        let mut specs: Vec<Value> = Vec::new();
        for (kind, enabled) in axis_on.read().iter() {
            if *enabled {
                specs.push(json!({ "kind": kind }));
            }
        }
        if *include_macro.read() {
            for series in MACRO_SERIES {
                specs.push(json!({ "kind": "macro", "dataset": series }));
            }
        }
        for slug in dataset_on.read().iter() {
            specs.push(json!({ "kind": "custom", "dataset": slug }));
        }
        if specs.is_empty() {
            screen_status.set("Select at least one data axis.".to_string());
            return;
        }
        let body = json!({
            "symbol": sym,
            "timeframe": timeframe.read().clone(),
            "horizon": horizon.read().trim().parse::<usize>().unwrap_or(12),
            "permutations": if *permutations_on.read() { 200 } else { 0 },
            "specs": specs,
        });
        screen_status.set("Running walk-forward IC screen…".to_string());
        spawn(async move {
            match rest_json::<ScreenResponse>(
                "POST",
                "/api/research/feature-screen",
                Some(body.to_string()),
            )
            .await
            {
                Ok(resp) => {
                    screen.set(resp);
                    screen_status.set(String::new());
                }
                Err(e) => screen_status.set(format!("Screen failed: {e}")),
            }
        });
    };

    let do_upload = move |_| {
        let name = upload_name.read().trim().to_string();
        let csv = upload_csv.read().clone();
        if name.is_empty() || csv.trim().is_empty() {
            dataset_status.set("Provide a name and CSV content.".to_string());
            return;
        }
        dataset_status.set("Uploading…".to_string());
        spawn(async move {
            match rest_upload_csv("/api/datasets", csv, &name, None).await {
                Ok(bytes) => {
                    let ext_keys = serde_json::from_slice::<Value>(&bytes)
                        .ok()
                        .and_then(|v| v.get("ext_keys").cloned())
                        .map(|k| k.to_string())
                        .unwrap_or_default();
                    dataset_status.set(format!("Uploaded. Usable as {ext_keys}"));
                    upload_csv.set(String::new());
                    if let Ok(resp) =
                        rest_json::<DatasetsResponse>("GET", "/api/datasets", None).await
                    {
                        datasets.set(resp);
                    }
                }
                Err(e) => dataset_status.set(format!("Upload rejected: {e}")),
            }
        });
    };

    rsx! {
        div { class: "dex-research-card", style: "margin-top: 16px;",
            div { style: "color: #f8fafc; font-weight: 800; font-size: 1.02rem;", "Research Data" }
            p { style: "color: rgba(148,163,184,0.66); font-size: 0.82rem; margin: 0.3rem 0 0.9rem; line-height: 1.5; max-width: 90ch;",
                "Every data axis the platform knows — exchange microstructure, macro, your own uploads — screened with the same walk-forward IC rigor the internal research uses. No cherry-picking: noise is labeled noise."
            }

            // Symbol + tabs — same controls the rest of the dashboard uses.
            div { style: "display: flex; gap: 0.55rem; align-items: center; flex-wrap: wrap; margin-bottom: 0.9rem;",
                div { style: "display: flex; flex-direction: column; gap: 0.15rem;",
                    span { style: "color: rgba(148,163,184,0.62); font-size: 0.72rem;", "Symbol" }
                    input {
                        class: "dex-trade-input",
                        style: "max-width: 150px;",
                        value: "{symbol}",
                        placeholder: "BTCUSDT",
                        oninput: move |e| symbol.set(e.value()),
                    }
                }
                div { style: "display: flex; gap: 0.45rem; flex-wrap: wrap; margin-top: 1.05rem;",
                    for (i, label) in ["Catalog", "Feature Screen", "My Datasets"].iter().enumerate() {
                        button {
                            r#type: "button",
                            class: if *tab.read() == i { "dex-workspace-tab active" } else { "dex-workspace-tab" },
                            onclick: move |_| {
                                tab.set(i);
                                // Screen tab needs the dataset list for the
                                // "my:" checkboxes; Datasets tab obviously too.
                                if i >= 1 { load_datasets(); }
                            },
                            "{label}"
                        }
                    }
                }
            }

            // ---------------- Catalog tab ----------------
            if *tab.read() == 0 {
                div {
                    button { r#type: "button", class: "dex-research-action backtest", onclick: move |_| load_catalog(()),
                        i { class: "fas fa-database" }
                        span { "Load catalog" }
                    }
                    if !catalog_status.read().is_empty() {
                        p { style: "opacity:.8;", "{catalog_status}" }
                    }
                    if !catalog.read().core.is_empty() {
                        div { style: "overflow-x:auto;",
                            table { style: "width:100%; font-size:.85rem; border-collapse:collapse;",
                                thead {
                                    tr {
                                        th { style: "text-align:left; padding:4px;", "Series" }
                                        th { style: "text-align:left; padding:4px;", "Feature columns" }
                                        th { style: "text-align:left; padding:4px;", "First" }
                                        th { style: "text-align:left; padding:4px;", "Last" }
                                        th { style: "text-align:right; padding:4px;", "Rows" }
                                    }
                                }
                                tbody {
                                    for entry in catalog.read().core.iter().chain(catalog.read().user.iter()).cloned() {
                                        tr { style: "border-top:1px solid var(--border-color,#2a2a3a);",
                                            td { style: "padding:4px; white-space:nowrap;", "{entry.kind} · {entry.name}" }
                                            td { style: "padding:4px; opacity:.85;", {entry.columns.join(", ")} }
                                            td { style: "padding:4px; white-space:nowrap;", {fmt_ms(entry.first_ms)} }
                                            td { style: "padding:4px; white-space:nowrap;", {fmt_ms(entry.last_ms)} }
                                            td { style: "padding:4px; text-align:right;",
                                                {entry.rows.map(|r| r.to_string()).unwrap_or_else(|| "—".to_string())}
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---------------- Feature Screen tab ----------------
            if *tab.read() == 1 {
                div {
                    div { style: "display:flex; gap:12px; flex-wrap:wrap; align-items:center; margin-bottom:8px;",
                        label { "Timeframe "
                            select {
                                value: "{timeframe}",
                                onchange: move |e| timeframe.set(e.value()),
                                option { value: "1h", "1h" }
                                option { value: "4h", "4h" }
                                option { value: "1d", "1d" }
                            }
                        }
                        label { "Horizon (bars) "
                            input {
                                style: "max-width:70px;",
                                value: "{horizon}",
                                oninput: move |e| horizon.set(e.value()),
                            }
                        }
                        label {
                            input {
                                r#type: "checkbox",
                                checked: *permutations_on.read(),
                                onchange: move |e| permutations_on.set(e.checked()),
                            }
                            " permutation test (slower, adds p-values)"
                        }
                    }
                    div { style: "display:flex; gap:12px; flex-wrap:wrap; margin-bottom:8px;",
                        for (idx, (_, label)) in AXES.iter().enumerate() {
                            label {
                                input {
                                    r#type: "checkbox",
                                    checked: axis_on.read()[idx].1,
                                    onchange: move |e| {
                                        let mut v = axis_on.write();
                                        v[idx].1 = e.checked();
                                    },
                                }
                                " {label}"
                            }
                        }
                        label {
                            input {
                                r#type: "checkbox",
                                checked: *include_macro.read(),
                                onchange: move |e| include_macro.set(e.checked()),
                            }
                            " Macro (FRED, daily — use 1d timeframe)"
                        }
                        for ds in datasets.read().datasets.iter().cloned() {
                            {
                                let slug = ds.slug.clone();
                                let checked = dataset_on.read().contains(&slug);
                                let ds_name = ds.name.clone();
                                rsx! {
                                    label {
                                        input {
                                            r#type: "checkbox",
                                            checked: checked,
                                            onchange: move |e| {
                                                let mut v = dataset_on.write();
                                                if e.checked() {
                                                    if !v.contains(&slug) { v.push(slug.clone()); }
                                                } else {
                                                    v.retain(|s| s != &slug);
                                                }
                                            },
                                        }
                                        " my: {ds_name}"
                                    }
                                }
                            }
                        }
                    }
                    button { r#type: "button", class: "dex-research-action montecarlo", onclick: run_screen,
                        i { class: "fas fa-magnifying-glass-chart" }
                        span { "Run IC screen" }
                    }
                    if !screen_status.read().is_empty() {
                        p { style: "opacity:.8;", "{screen_status}" }
                    }
                    if !screen.read().columns.is_empty() {
                        p { style: "font-size:.8rem; opacity:.7;",
                            "Spearman IC of each column vs the signed forward return, across 8 chronological folds. Honest read: |IC| ≥ 0.02 with ≥75% sign stability and t ≥ 2.5 (or perm p ≤ 0.05) is worth a deeper look — everything else is noise. {screen.read().samples} samples."
                        }
                        div { style: "overflow-x:auto;",
                            table { style: "width:100%; font-size:.85rem; border-collapse:collapse;",
                                thead {
                                    tr {
                                        th { style: "text-align:left; padding:4px;", "Column" }
                                        th { style: "text-align:right; padding:4px;", "mean IC" }
                                        th { style: "text-align:right; padding:4px;", "t" }
                                        th { style: "text-align:right; padding:4px;", "sign st." }
                                        th { style: "text-align:right; padding:4px;", "perm p" }
                                        th { style: "text-align:right; padding:4px;", "coverage" }
                                        th { style: "text-align:left; padding:4px;", "verdict" }
                                    }
                                }
                                tbody {
                                    for col in screen.read().columns.iter().cloned() {
                                        tr { style: "border-top:1px solid var(--border-color,#2a2a3a);",
                                            td { style: "padding:4px;", "{col.name}" }
                                            td { style: "padding:4px; text-align:right;", {format!("{:+.4}", col.mean_ic)} }
                                            td { style: "padding:4px; text-align:right;", {format!("{:+.2}", col.ic_t)} }
                                            td { style: "padding:4px; text-align:right;", {format!("{:.0}%", col.sign_stability * 100.0)} }
                                            td { style: "padding:4px; text-align:right;",
                                                {col.perm_p.map(|p| format!("{p:.3}")).unwrap_or_else(|| "—".to_string())}
                                            }
                                            td { style: "padding:4px; text-align:right;", {format!("{:.0}%", col.coverage_pct)} }
                                            td { style: "padding:4px;",
                                                span {
                                                    style: format!("color:{};", verdict_for(&col).1),
                                                    {verdict_for(&col).0}
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        for note in screen.read().notes.iter().cloned() {
                            p { style: "font-size:.75rem; opacity:.6; margin:2px 0;", "note: {note}" }
                        }
                        // Copy-paste bridge into an ML bot: the exact
                        // ml_config JSON for the screened columns (only the
                        // ones that showed signal — noise is not suggested).
                        {
                            let mut specs: Vec<Value> = Vec::new();
                            for (kind, enabled) in axis_on.read().iter() {
                                if *enabled { specs.push(json!({ "kind": kind })); }
                            }
                            if *include_macro.read() {
                                for series in MACRO_SERIES {
                                    specs.push(json!({ "kind": "macro", "dataset": series }));
                                }
                            }
                            for slug in dataset_on.read().iter() {
                                specs.push(json!({ "kind": "custom", "dataset": slug }));
                            }
                            let promising: Vec<String> = screen
                                .read()
                                .columns
                                .iter()
                                .filter(|c| verdict_for(c).0 != "noise")
                                .map(|c| format!("ext:{}", c.name))
                                .collect();
                            let keys: Vec<Value> = ["return", "rsi"]
                                .iter()
                                .map(|k| json!(k))
                                .chain(promising.iter().map(|k| json!(k)))
                                .collect();
                            let snippet = serde_json::to_string_pretty(&json!({
                                "ml_config": {
                                    "enabled": true,
                                    "feature_keys": keys,
                                    "feature_specs": specs,
                                    "data_timeframe": timeframe.read().clone(),
                                }
                            }))
                            .unwrap_or_default();
                            rsx! {
                                details { style: "margin-top:10px;",
                                    summary { style: "cursor:pointer; font-size:.85rem;",
                                        if promising.is_empty() {
                                            "Use in an ML bot (JSON) — nothing cleared the signal bar on this screen; snippet includes indicator features only"
                                        } else {
                                            "Use in an ML bot (JSON) — {promising.len()} column(s) worth testing"
                                        }
                                    }
                                    p { style: "font-size:.75rem; opacity:.7; margin:6px 0;",
                                        "Paste into your bot's indicator_config (see the Bot JSON guide, ML section). Training and live inference resolve these specs identically. An IC screen is a hypothesis, not an edge — the ML validation gate and paper trading still have to pass."
                                    }
                                    pre { style: "font-size:.75rem; overflow-x:auto; user-select:all; background:rgba(148,163,184,0.08); padding:8px; border-radius:8px;",
                                        "{snippet}"
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ---------------- My Datasets tab ----------------
            if *tab.read() == 2 {
                div {
                    p { style: "font-size:.8rem; opacity:.7;",
                        "Upload a CSV (header row; first column = unix timestamp in seconds or ms, strictly increasing; other columns numeric). Columns become ext: features usable in the screen, ML training and backtests."
                    }
                    div { style: "display:flex; gap:8px; flex-wrap:wrap; align-items:center; margin-bottom:8px;",
                        input {
                            style: "max-width:220px;",
                            placeholder: "Dataset name",
                            value: "{upload_name}",
                            oninput: move |e| upload_name.set(e.value()),
                        }
                        input {
                            r#type: "file",
                            accept: ".csv,text/csv",
                            onchange: move |evt| {
                                let files = evt.files();
                                spawn(async move {
                                    if let Some(file) = files.into_iter().next() {
                                        if let Ok(text) = file.read_string().await {
                                            if upload_name.read().trim().is_empty() {
                                                upload_name.set(
                                                    file.name().trim_end_matches(".csv").to_string(),
                                                );
                                            }
                                            upload_csv.set(text);
                                        }
                                    }
                                });
                            },
                        }
                        button { r#type: "button", class: "dex-research-action backtest", onclick: do_upload,
                            i { class: "fas fa-upload" }
                            span { "Upload" }
                        }
                    }
                    if !dataset_status.read().is_empty() {
                        p { style: "opacity:.8; font-size:.85rem;", "{dataset_status}" }
                    }
                    if !datasets.read().datasets.is_empty() {
                        p { style: "font-size:.75rem; opacity:.6;",
                            "Each column c of a dataset s yields three ML feature keys: ext:user_s_c_lvl (level z-score), ext:user_s_c_chg (change), ext:user_s_c_chgz (change z-score). Tick the dataset in the Feature Screen tab to test them for signal."
                        }
                        table { style: "width:100%; font-size:.85rem; border-collapse:collapse;",
                            thead {
                                tr {
                                    th { style: "text-align:left; padding:4px;", "Name" }
                                    th { style: "text-align:left; padding:4px;", "Columns" }
                                    th { style: "text-align:right; padding:4px;", "Rows" }
                                    th { style: "text-align:right; padding:4px;", "Size" }
                                    th { style: "padding:4px;", "" }
                                }
                            }
                            tbody {
                                for ds in datasets.read().datasets.iter().cloned() {
                                    {
                                    let del_id = ds.id.clone();
                                    rsx! {
                                    tr { style: "border-top:1px solid var(--border-color,#2a2a3a);",
                                        td { style: "padding:4px;", "{ds.name} ({ds.slug})" }
                                        td { style: "padding:4px; opacity:.85;", {ds.columns.join(", ")} }
                                        td { style: "padding:4px; text-align:right;", "{ds.row_count}" }
                                        td { style: "padding:4px; text-align:right;", {format!("{:.1} KB", ds.size_bytes as f64 / 1024.0)} }
                                        td { style: "padding:4px; text-align:right;",
                                            button {
                                                style: "color:#ef4444;",
                                                onclick: move |_| {
                                                    let id = del_id.clone();
                                                    spawn(async move {
                                                        let _ = rest_json::<Value>(
                                                            "DELETE",
                                                            &format!("/api/datasets/{id}"),
                                                            None,
                                                        )
                                                        .await;
                                                        if let Ok(resp) = rest_json::<DatasetsResponse>(
                                                            "GET",
                                                            "/api/datasets",
                                                            None,
                                                        )
                                                        .await
                                                        {
                                                            datasets.set(resp);
                                                        }
                                                    });
                                                },
                                                "delete"
                                            }
                                        }
                                    }
                                    }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
