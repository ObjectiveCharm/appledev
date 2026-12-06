use crate::error::AppError;
use clap::ValueEnum;
use serde_json::{json, Map, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum OutputFormat {
    /// Clean pretty JSON (flattened JSON:API records by default)
    Json,
    /// One JSON object per line (ideal for streaming / jq / agents)
    Jsonl,
    /// Untouched raw Apple API response JSON
    Raw,
    /// Compact human-readable table
    Table,
}

#[derive(Debug, Clone)]
pub struct OutputOptions {
    pub format: OutputFormat,
    pub compact: bool,
    pub select: Option<Vec<String>>,
}

impl OutputOptions {
    pub fn resolve(
        format_flag: Option<OutputFormat>,
        json_flag: bool,
        compact: bool,
        select: Option<String>,
    ) -> Self {
        let format = if json_flag {
            OutputFormat::Json
        } else {
            format_flag.unwrap_or(OutputFormat::Json)
        };
        let select = select.map(|s| {
            s.split(',')
                .map(|part| part.trim().to_string())
                .filter(|p| !p.is_empty())
                .collect()
        });
        Self {
            format,
            compact,
            select,
        }
    }
}

/// Flatten Apple JSON:API resource objects (`{id, type, attributes: {...}, relationships: {...}}`)
/// into agent-friendly flat objects (`{id, type, ...attributes}`) while keeping raw available via `--format raw`.
pub fn simplify_json_api(value: &Value) -> Value {
    if let Some(obj) = value.as_object() {
        if let Some(data) = obj.get("data") {
            let simplified_data = match data {
                Value::Array(items) => Value::Array(items.iter().map(flatten_resource).collect()),
                Value::Object(_) => flatten_resource(data),
                other => other.clone(),
            };
            let mut out = Map::new();
            out.insert("data".into(), simplified_data);
            if let Some(meta) = obj.get("meta") {
                out.insert("meta".into(), meta.clone());
            }
            if let Some(links) = obj.get("links") {
                if links.get("next").is_some() {
                    out.insert("links".into(), links.clone());
                }
            }
            if let Some(included) = obj.get("included").and_then(|v| v.as_array()) {
                if !included.is_empty() {
                    out.insert(
                        "included".into(),
                        Value::Array(included.iter().map(flatten_resource).collect()),
                    );
                }
            }
            return Value::Object(out);
        }
    }
    value.clone()
}

pub fn flatten_resource(res: &Value) -> Value {
    let Some(obj) = res.as_object() else {
        return res.clone();
    };
    if !obj.contains_key("attributes") && !obj.contains_key("type") {
        return res.clone();
    }
    let mut flat = Map::new();
    if let Some(id) = obj.get("id") {
        flat.insert("id".into(), id.clone());
    }
    if let Some(ty) = obj.get("type") {
        flat.insert("type".into(), ty.clone());
    }
    if let Some(attrs) = obj.get("attributes").and_then(|a| a.as_object()) {
        for (k, v) in attrs {
            flat.insert(k.clone(), v.clone());
        }
    }
    flat.into()
}

/// Project dot-separated field paths (e.g. `id,bundleId,name`) over a Value or its `data` array/object.
pub fn apply_select(value: Value, paths: &[String]) -> Value {
    if paths.is_empty() {
        return value;
    }
    if let Some(obj) = value.as_object() {
        if let Some(data) = obj.get("data") {
            let projected = match data {
                Value::Array(items) => {
                    Value::Array(items.iter().map(|it| project_object(it, paths)).collect())
                }
                Value::Object(_) => project_object(data, paths),
                other => other.clone(),
            };
            let mut out = Map::new();
            out.insert("data".into(), projected);
            if let Some(meta) = obj.get("meta") {
                out.insert("meta".into(), meta.clone());
            }
            return Value::Object(out);
        }
    }
    if let Some(arr) = value.as_array() {
        return Value::Array(arr.iter().map(|it| project_object(it, paths)).collect());
    }
    project_object(&value, paths)
}

fn project_object(item: &Value, paths: &[String]) -> Value {
    let mut out = Map::new();
    for path in paths {
        let mut cursor = item;
        let mut found = true;
        for seg in path.split('.') {
            if let Some(next) = cursor.get(seg) {
                cursor = next;
            } else {
                found = false;
                break;
            }
        }
        out.insert(
            path.clone(),
            if found { cursor.clone() } else { Value::Null },
        );
    }
    Value::Object(out)
}

pub fn print_value(value: Value, opts: &OutputOptions) -> crate::error::Result<()> {
    let prepared = match opts.format {
        OutputFormat::Raw => value,
        OutputFormat::Json | OutputFormat::Jsonl | OutputFormat::Table => {
            let simplified = simplify_json_api(&value);
            if let Some(ref fields) = opts.select {
                apply_select(simplified, fields)
            } else {
                simplified
            }
        }
    };

    match opts.format {
        OutputFormat::Json | OutputFormat::Raw => {
            let rendered = if opts.compact {
                serde_json::to_string(&prepared)?
            } else {
                serde_json::to_string_pretty(&prepared)?
            };
            println!("{rendered}");
        }
        OutputFormat::Jsonl => {
            if let Some(arr) = prepared.get("data").and_then(|d| d.as_array()) {
                for item in arr {
                    println!("{}", serde_json::to_string(item)?);
                }
            } else if let Some(arr) = prepared.as_array() {
                for item in arr {
                    println!("{}", serde_json::to_string(item)?);
                }
            } else {
                println!("{}", serde_json::to_string(&prepared)?);
            }
        }
        OutputFormat::Table => {
            print_table(&prepared);
        }
    }
    Ok(())
}

fn print_table(val: &Value) {
    let rows: Vec<&Map<String, Value>> = if let Some(arr) = val.get("data").and_then(|d| d.as_array())
    {
        arr.iter().filter_map(|v| v.as_object()).collect()
    } else if let Some(arr) = val.as_array() {
        arr.iter().filter_map(|v| v.as_object()).collect()
    } else if let Some(obj) = val.get("data").and_then(|d| d.as_object()) {
        vec![obj]
    } else if let Some(obj) = val.as_object() {
        vec![obj]
    } else {
        println!("{val}");
        return;
    };

    if rows.is_empty() {
        println!("(empty)");
        return;
    }

    // Pick up to 7 readable scalar columns
    let mut cols: Vec<String> = Vec::new();
    for preferred in [
        "id",
        "name",
        "bundleId",
        "identifier",
        "versionString",
        "version",
        "platform",
        "status",
        "appStoreState",
        "processingState",
        "certificateType",
        "profileState",
        "udid",
        "email",
        "rating",
        "title",
    ] {
        if rows.iter().any(|r| r.contains_key(preferred)) && !cols.contains(&preferred.to_string())
        {
            cols.push(preferred.to_string());
        }
    }
    for key in rows[0].keys() {
        if cols.len() >= 7 {
            break;
        }
        if !cols.contains(key) {
            let is_scalar = rows[0]
                .get(key)
                .map(|v| !v.is_object() && !v.is_array())
                .unwrap_or(true);
            if is_scalar {
                cols.push(key.clone());
            }
        }
    }

    let mut widths: Vec<usize> = cols.iter().map(|c| c.len()).collect();
    let rendered_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|row| {
            cols.iter()
                .enumerate()
                .map(|(i, col)| {
                    let s = scalar_to_string(row.get(col));
                    let truncated: String = if s.chars().count() > 48 {
                        format!("{}…", s.chars().take(47).collect::<String>())
                    } else {
                        s
                    };
                    widths[i] = widths[i].max(truncated.chars().count());
                    truncated
                })
                .collect()
        })
        .collect();

    let header: String = cols
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{:<width$}", c, width = widths[i]))
        .collect::<Vec<_>>()
        .join("  ");
    println!("{header}");
    let sep: String = widths
        .iter()
        .map(|w| "-".repeat(*w))
        .collect::<Vec<_>>()
        .join("  ");
    println!("{sep}");
    for row in rendered_rows {
        let line = row
            .iter()
            .enumerate()
            .map(|(i, cell)| format!("{:<width$}", cell, width = widths[i]))
            .collect::<Vec<_>>()
            .join("  ");
        println!("{line}");
    }
}

fn scalar_to_string(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => "-".into(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(other) => other.to_string(),
    }
}

pub fn print_error(err: &AppError) {
    let structured = err.to_structured();
    let payload = json!({ "error": structured });
    if let Ok(s) = serde_json::to_string_pretty(&payload) {
        eprintln!("{s}");
    } else {
        eprintln!("error: {err}");
    }
}

/// Parse Apple's TSV sales/finance reports into a JSON array of objects.
pub fn parse_tsv_to_json(tsv: &str) -> Value {
    let mut lines = tsv.lines().filter(|l| !l.trim().is_empty());
    let Some(header_line) = lines.next() else {
        return Value::Array(vec![]);
    };
    let headers: Vec<&str> = header_line.split('\t').map(|s| s.trim()).collect();
    let rows: Vec<Value> = lines
        .map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            let mut obj = Map::new();
            for (idx, h) in headers.iter().enumerate() {
                let v = cols.get(idx).copied().unwrap_or("").trim();
                obj.insert((*h).to_string(), Value::String(v.to_string()));
            }
            Value::Object(obj)
        })
        .collect();
    Value::Array(rows)
}
