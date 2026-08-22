//! Turning an arbitrary market-analytics response into something renderable.
//!
//! The backend serves around forty analytics tools and publishes a catalogue of
//! them at `/api/market/capabilities`. The dashboard drives its menu from that
//! catalogue rather than from a hard-coded list, which means it has to be able
//! to render a tool it has never seen — including one added after this build
//! shipped.
//!
//! So this module takes any JSON object and sorts it into scalars, tables,
//! lists and prose. Three fields are lifted out of that treatment and given
//! fixed positions on the screen: `coverage`, `caveat` and provenance. They are
//! the fields a reader most needs and least looks for, so they must not have to
//! compete with the numbers for attention.
//!
//! This file is pure logic with no Dioxus and no `wasm32` gating, so it is
//! testable on a normal machine — which matters, because the alternative is
//! discovering that a table renders sideways only in a browser.

use serde_json::Value;

/// Rows past this are not drawn. A footprint returns hundreds of buckets and
/// nobody reads them; the table says it was truncated rather than just ending.
pub const MAX_ROWS: usize = 60;

/// A string longer than this is prose, not a value, and belongs in `notes`.
const PROSE_LENGTH: usize = 90;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub name: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// True when rows were dropped to bound what the page has to draw.
    pub truncated: bool,
    pub total_rows: usize,
}

/// One tool response, arranged for display.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rendered {
    pub scalars: Vec<(String, String)>,
    pub tables: Vec<Table>,
    pub lists: Vec<(String, Vec<String>)>,
    pub notes: Vec<(String, String)>,
    pub caveat: Option<String>,
    pub coverage: Option<String>,
    /// True when any part of the response was `modelled` rather than measured.
    pub has_modelled: bool,
}

impl Rendered {
    pub fn from_value(value: &Value) -> Rendered {
        let mut out = Rendered::default();
        let Some(object) = value.as_object() else {
            return out;
        };

        out.caveat = object.get("caveat").and_then(Value::as_str).map(str::to_string);
        out.coverage = object
            .get("coverage")
            .and_then(|coverage| coverage.get("statement"))
            .and_then(Value::as_str)
            .map(str::to_string);

        for (key, entry) in object {
            // These have fixed homes on the screen. Rendering them again in the
            // generic body would show every caveat twice.
            if matches!(
                key.as_str(),
                "success" | "disclaimer" | "caveat" | "coverage" | "generated_at_ms"
            ) {
                continue;
            }
            match entry {
                Value::Null => {}
                Value::Bool(flag) => {
                    out.scalars.push((label(key), if *flag { "yes".into() } else { "no".into() }))
                }
                Value::Number(_) => out.scalars.push((label(key), format_scalar(key, entry))),
                Value::String(text) => {
                    if text.trim().is_empty() {
                        continue;
                    }
                    if text == "modelled" {
                        out.has_modelled = true;
                    }
                    if text.chars().count() > PROSE_LENGTH {
                        out.notes.push((label(key), text.clone()));
                    } else {
                        out.scalars.push((label(key), text.clone()));
                    }
                }
                Value::Array(items) => push_array(&mut out, key, items),
                Value::Object(nested) => {
                    // One level of flattening. Deeper nesting is rare here, and
                    // a three-level generic renderer produces something nobody
                    // can read.
                    for (inner_key, inner) in nested {
                        let name = format!("{} · {}", label(key), label(inner_key));
                        match inner {
                            Value::Number(_) => {
                                out.scalars.push((name, format_scalar(inner_key, inner)))
                            }
                            Value::Bool(flag) => {
                                out.scalars.push((name, if *flag { "yes".into() } else { "no".into() }))
                            }
                            Value::String(text) if text.chars().count() <= PROSE_LENGTH => {
                                out.scalars.push((name, text.clone()))
                            }
                            Value::String(text) => out.notes.push((name, text.clone())),
                            Value::Array(items) => push_array(&mut out, inner_key, items),
                            _ => {}
                        }
                    }
                }
            }
        }

        out.scalars.sort_by(|left, right| left.0.cmp(&right.0));
        out
    }

    pub fn is_empty(&self) -> bool {
        self.scalars.is_empty()
            && self.tables.is_empty()
            && self.lists.is_empty()
            && self.notes.is_empty()
    }
}

fn push_array(out: &mut Rendered, key: &str, items: &[Value]) {
    if items.is_empty() {
        return;
    }
    if items.iter().all(|item| item.is_object()) {
        // Union of keys across the sampled rows, so a column present on only
        // some rows still appears rather than being dropped because the first
        // row happened not to have it.
        let mut columns: Vec<String> = Vec::new();
        for item in items.iter().take(MAX_ROWS) {
            if let Some(object) = item.as_object() {
                for column in object.keys() {
                    if !columns.contains(column) {
                        columns.push(column.clone());
                    }
                }
            }
        }
        // Drop prose columns: a cell holding two sentences makes the whole
        // table unreadable, and those fields are in `notes` anyway.
        columns.retain(|column| {
            !items.iter().take(8).any(|item| {
                item.get(column)
                    .and_then(Value::as_str)
                    .is_some_and(|text| text.chars().count() > PROSE_LENGTH)
            })
        });
        if columns.is_empty() {
            return;
        }
        let rows: Vec<Vec<String>> = items
            .iter()
            .take(MAX_ROWS)
            .map(|item| {
                columns
                    .iter()
                    .map(|column| {
                        item.get(column).map(|value| format_scalar(column, value)).unwrap_or_default()
                    })
                    .collect()
            })
            .collect();
        out.tables.push(Table {
            name: label(key),
            columns: columns.iter().map(|column| label(column)).collect(),
            rows,
            truncated: items.len() > MAX_ROWS,
            total_rows: items.len(),
        });
    } else {
        let values: Vec<String> = items.iter().take(MAX_ROWS).map(cell).collect();
        out.lists.push((label(key), values));
    }
}

/// Format one value, using the key to decide how.
///
/// A field named `*_ms` is a millisecond timestamp, and rendering it as a
/// number gives "1.70B", which tells a reader nothing.
pub fn format_scalar(key: &str, value: &Value) -> String {
    if (key.ends_with("_ms") || key == "timestamp") && !key.ends_with("_pct_ms") {
        if let Some(millis) = value.as_i64() {
            return format_timestamp(millis);
        }
    }
    cell(value)
}

/// A millisecond timestamp as a readable UTC date and time.
///
/// Out-of-range values fall back to the raw number rather than to an epoch
/// date: "1970-01-01" beside a live market reads as data rather than as the
/// failure it is.
pub fn format_timestamp(millis: i64) -> String {
    // Deliberately hand-rolled rather than pulling chrono into the wasm bundle
    // for one format call. Civil-from-days is the standard algorithm.
    if !(-62_135_596_800_000..=253_402_300_799_000).contains(&millis) {
        return millis.to_string();
    }
    let seconds = millis.div_euclid(1_000);
    let days = seconds.div_euclid(86_400);
    let time_of_day = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        time_of_day / 3_600,
        (time_of_day % 3_600) / 60
    )
}

/// Howard Hinnant's `civil_from_days`, days since the Unix epoch to Y/M/D.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let shifted = days + 719_468;
    let era = if shifted >= 0 { shifted } else { shifted - 146_096 } / 146_097;
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let internal_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * internal_month + 2) / 5 + 1) as u32;
    let month = if internal_month < 10 { internal_month + 3 } else { internal_month - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn cell(value: &Value) -> String {
    match value {
        Value::Null => "—".to_string(),
        Value::Bool(flag) => if *flag { "yes" } else { "no" }.to_string(),
        Value::Number(_) => format_number(value),
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(cell).collect::<Vec<_>>().join(", "),
        Value::Object(_) => "…".to_string(),
    }
}

/// Numbers at a precision a table can hold, and never in exponent form.
pub fn format_number(value: &Value) -> String {
    let Some(number) = value.as_f64() else {
        return value.to_string();
    };
    if !number.is_finite() {
        return "—".to_string();
    }
    let magnitude = number.abs();
    if magnitude >= 1_000_000_000.0 {
        format!("{:.2}B", number / 1_000_000_000.0)
    } else if magnitude >= 1_000_000.0 {
        format!("{:.2}M", number / 1_000_000.0)
    } else if magnitude >= 1_000.0 {
        format!("{number:.0}")
    } else if magnitude >= 1.0 {
        format!("{number:.2}")
    } else if magnitude >= 0.0001 {
        format!("{number:.4}")
    } else if magnitude == 0.0 {
        "0".to_string()
    } else {
        format!("{number:.8}")
    }
}

/// `open_interest_usd` → `Open interest usd`.
pub fn label(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for (index, part) in key.split('_').enumerate() {
        if index > 0 {
            out.push(' ');
        }
        let mut characters = part.chars();
        if let Some(first) = characters.next() {
            if index == 0 {
                out.extend(first.to_uppercase());
            } else {
                out.push(first);
            }
            out.push_str(characters.as_str());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scalars_tables_lists_and_prose_are_separated() {
        let value = json!({
            "success": true,
            "disclaimer": "ignored here",
            "symbol": "BTCUSDT",
            "spot": 64250.5,
            "caveat": "A long explanation that belongs in its own fixed place on the screen.",
            "coverage": { "statement": "binance answered." },
            "clusters_below": [
                { "price": 60000.0, "notional": 1234567.0, "side": "long" },
                { "price": 58000.0, "notional": 987654.0, "side": "long" }
            ],
            "warnings": ["one", "two"],
            "method": "A sentence comfortably longer than ninety characters, which should be filed as prose rather than crammed into a value column somewhere on the page.",
        });
        let rendered = Rendered::from_value(&value);
        assert!(rendered.scalars.iter().any(|(key, value)| key == "Symbol" && value == "BTCUSDT"));
        assert!(rendered.scalars.iter().any(|(key, value)| key == "Spot" && value == "64250"));
        assert_eq!(rendered.tables.len(), 1);
        assert_eq!(rendered.tables[0].rows.len(), 2);
        assert_eq!(rendered.lists.len(), 1);
        assert!(rendered.notes.iter().any(|(key, _)| key == "Method"));
        assert_eq!(rendered.coverage.as_deref(), Some("binance answered."));
        assert!(rendered.caveat.is_some());
        // The envelope must not be duplicated into the body.
        assert!(!rendered.scalars.iter().any(|(key, _)| key == "Success" || key == "Disclaimer"));
    }

    #[test]
    fn tables_are_bounded_and_report_the_true_row_count() {
        let rows: Vec<Value> =
            (0..MAX_ROWS + 25).map(|index| json!({ "index": index, "value": index as f64 })).collect();
        let rendered = Rendered::from_value(&json!({ "bins": rows }));
        let table = &rendered.tables[0];
        assert_eq!(table.rows.len(), MAX_ROWS);
        assert!(table.truncated);
        assert_eq!(table.total_rows, MAX_ROWS + 25);
    }

    /// Dropping a column because the first row lacked it hides exactly the
    /// optional fields that carry the interesting information.
    #[test]
    fn table_columns_are_the_union_across_rows() {
        let rendered = Rendered::from_value(&json!({
            "rows": [
                { "venue": "binance", "funding_bps": 1.0 },
                { "venue": "kucoin" }
            ]
        }));
        let table = &rendered.tables[0];
        assert_eq!(table.columns.len(), 2, "{:?}", table.columns);
        let funding = table
            .columns
            .iter()
            .position(|column| column == "Funding bps")
            .expect("funding column");
        assert_eq!(table.rows[0][funding], "1.00");
        assert_eq!(table.rows[1][funding], "", "the missing cell should be blank, not shifted");
    }

    #[test]
    fn a_modelled_response_is_flagged() {
        assert!(Rendered::from_value(&json!({ "provenance": "modelled" })).has_modelled);
        assert!(!Rendered::from_value(&json!({ "provenance": "observed" })).has_modelled);
    }

    #[test]
    fn numbers_never_render_in_exponent_form() {
        for value in [1e-9, 1e12, 0.0, -1234.5, 0.00012345] {
            let text = format_number(&json!(value));
            assert!(!text.contains('e') && !text.contains('E'), "`{text}` for {value}");
        }
        assert_eq!(format_number(&json!(2_500_000_000.0_f64)), "2.50B");
        assert_eq!(format_number(&json!(0.0)), "0");
    }

    /// Verified against known instants — this is a hand-rolled calendar and
    /// an off-by-one in it would misdate every row on the screen.
    #[test]
    fn timestamps_convert_to_the_right_calendar_date() {
        assert_eq!(format_timestamp(0), "1970-01-01 00:00");
        assert_eq!(format_timestamp(1_700_000_000_000), "2023-11-14 22:13");
        assert_eq!(format_timestamp(1_009_843_200_000), "2002-01-01 00:00");
        // A leap day, which is where a naive conversion breaks.
        assert_eq!(format_timestamp(1_582_934_400_000), "2020-02-29 00:00");
        // Out of range falls back to the raw number rather than to 1970.
        assert_eq!(format_timestamp(i64::MAX), i64::MAX.to_string());
    }

    #[test]
    fn timestamp_columns_render_as_times() {
        let rendered = Rendered::from_value(&json!({
            "rows": [{ "time_ms": 1_700_000_000_000_i64, "notional": 1000.0 }]
        }));
        let table = &rendered.tables[0];
        let column = table.columns.iter().position(|name| name == "Time ms").expect("column");
        assert!(table.rows[0][column].starts_with("2023-"), "{:?}", table.rows[0]);
    }

    #[test]
    fn an_empty_or_non_object_response_renders_as_empty() {
        assert!(Rendered::from_value(&json!({})).is_empty());
        assert!(Rendered::from_value(&json!(null)).is_empty());
        assert!(Rendered::from_value(&json!([1, 2, 3])).is_empty());
    }
}
