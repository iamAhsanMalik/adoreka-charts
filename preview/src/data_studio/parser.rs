//! Pure-Rust, zero-dependency, panic-free CSV, TSV, pipe-CSV, and JSON table parser
//! for the client-side `Data Studio` playground.

use std::collections::BTreeMap;
use std::fmt;

/// Safety cap on parsed rows so accidental multi-hundred-megabyte uploads
/// never exhaust browser WASM linear memory.
pub const MAX_STUDIO_ROWS: usize = 50_000;

/// Detected input format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataFormat {
    Csv,
    Tsv,
    SemicolonCsv,
    PipeCsv,
    Json,
}

impl DataFormat {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::SemicolonCsv => "CSV (;)",
            Self::PipeCsv => "CSV (|)",
            Self::Json => "JSON",
        }
    }
}

/// Tabular dataset produced from CSV, TSV, pipe-CSV, or JSON input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataTable {
    pub format: DataFormat,
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub truncated: bool,
}

impl DataTable {
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn col_count(&self) -> usize {
        self.headers.len()
    }

    /// Serializes this table back into RFC-4180 UTF-8 CSV for download.
    pub fn to_csv_string(&self) -> String {
        let mut out = String::new();
        write_csv_row(&mut out, &self.headers);
        for row in &self.rows {
            write_csv_row(&mut out, row);
        }
        out
    }
}

fn write_csv_row(out: &mut String, cells: &[String]) {
    for (idx, cell) in cells.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        if cell.contains([',', '"', '\n', '\r']) {
            out.push('"');
            for ch in cell.chars() {
                if ch == '"' {
                    out.push('"');
                }
                out.push(ch);
            }
            out.push('"');
        } else {
            out.push_str(cell);
        }
    }
    out.push('\n');
}

/// Structured parse error with human-readable message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
}

impl ParseError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Auto-detects JSON vs delimited text (CSV / TSV / semicolon / pipe CSV) and parses
/// into a [`DataTable`], treating the first row as column headers.
pub fn parse_table(raw: &str) -> Result<DataTable, ParseError> {
    parse_table_with_options(raw, true)
}

/// Auto-detects JSON vs delimited text and parses into a [`DataTable`].
/// When `has_header` is `false` on delimited text, synthetic headers (`Column 1`, ...)
/// are generated and the first row is preserved as data.
pub fn parse_table_with_options(raw: &str, has_header: bool) -> Result<DataTable, ParseError> {
    let input = raw.strip_prefix('\u{feff}').unwrap_or(raw).trim();
    if input.is_empty() {
        return Err(ParseError::new(
            "Input is empty. Paste CSV, TSV, or JSON data, or choose a sample preset.",
        ));
    }

    if input.starts_with('[') || input.starts_with('{') {
        parse_json_table(input)
    } else {
        parse_delimited_table(input, has_header)
    }
}

// ---------------------------------------------------------------------------
// Delimited (RFC-4180 CSV / TSV / semicolon / pipe CSV)
// ---------------------------------------------------------------------------

fn detect_delimiter(input: &str) -> (u8, DataFormat) {
    let first_line = input.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let mut in_quotes = false;
    let mut commas = 0usize;
    let mut tabs = 0usize;
    let mut semis = 0usize;
    let mut pipes = 0usize;

    for &b in first_line.as_bytes() {
        match b {
            b'"' => in_quotes = !in_quotes,
            b',' if !in_quotes => commas += 1,
            b'\t' if !in_quotes => tabs += 1,
            b';' if !in_quotes => semis += 1,
            b'|' if !in_quotes => pipes += 1,
            _ => {}
        }
    }

    let candidates = [
        (tabs, b'\t', DataFormat::Tsv),
        (semis, b';', DataFormat::SemicolonCsv),
        (pipes, b'|', DataFormat::PipeCsv),
        (commas, b',', DataFormat::Csv),
    ];

    candidates
        .into_iter()
        .filter(|(count, _, _)| *count > 0)
        .max_by_key(|(count, _, _)| *count)
        .map_or((b',', DataFormat::Csv), |(_, delim, fmt)| (delim, fmt))
}

fn parse_delimited_records(input: &str, delim: u8) -> Result<(Vec<Vec<String>>, bool), ParseError> {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut truncated = false;

    while i < len {
        // Skip empty lines between records.
        while i < len && matches!(bytes[i], b'\r' | b'\n') {
            i += 1;
        }
        if i >= len {
            break;
        }
        if records.len() > MAX_STUDIO_ROWS {
            truncated = true;
            break;
        }

        let mut row: Vec<String> = Vec::new();
        loop {
            if i < len && bytes[i] == b'"' {
                // Quoted field (RFC 4180).
                i += 1;
                let mut field = String::new();
                let mut closed = false;
                while i < len {
                    if bytes[i] == b'"' {
                        if i + 1 < len && bytes[i + 1] == b'"' {
                            field.push('"');
                            i += 2;
                        } else {
                            i += 1;
                            closed = true;
                            break;
                        }
                    } else {
                        let ch = input[i..].chars().next().unwrap_or('\0');
                        field.push(ch);
                        i += ch.len_utf8();
                    }
                }
                if !closed {
                    return Err(ParseError::new(format!(
                        "Unclosed double quote on row {}.",
                        records.len() + 1
                    )));
                }
                // Consume optional trailing spaces before delimiter/newline.
                while i < len && bytes[i] == b' ' {
                    i += 1;
                }
                row.push(field.trim().to_string());
            } else {
                // Unquoted field.
                let start = i;
                while i < len && bytes[i] != delim && bytes[i] != b'\n' && bytes[i] != b'\r' {
                    i += 1;
                }
                row.push(input[start..i].trim().to_string());
            }

            if i < len && bytes[i] == delim {
                i += 1;
                // Trailing delimiter at end of line produces an empty cell.
                if i >= len || bytes[i] == b'\n' || bytes[i] == b'\r' {
                    row.push(String::new());
                    break;
                }
            } else {
                break;
            }
        }

        // Consume line ending.
        if i < len && bytes[i] == b'\r' {
            i += 1;
        }
        if i < len && bytes[i] == b'\n' {
            i += 1;
        }

        if row.iter().any(|c| !c.is_empty()) {
            records.push(row);
        }
    }

    Ok((records, truncated))
}

fn parse_delimited_table(input: &str, has_header: bool) -> Result<DataTable, ParseError> {
    let (delim, format) = detect_delimiter(input);
    let (mut records, truncated) = parse_delimited_records(input, delim)?;
    if records.is_empty() {
        return Err(ParseError::new("No rows found in delimited input."));
    }

    let (headers, col_count) = if has_header {
        let raw_headers = records.remove(0);
        let col_count = raw_headers
            .len()
            .max(records.iter().map(Vec::len).max().unwrap_or(0));
        if col_count == 0 {
            return Err(ParseError::new("No columns detected in header row."));
        }
        let headers = (0..col_count)
            .map(|idx| {
                raw_headers
                    .get(idx)
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Column {}", idx + 1))
            })
            .collect();
        (headers, col_count)
    } else {
        let col_count = records.iter().map(Vec::len).max().unwrap_or(0);
        if col_count == 0 {
            return Err(ParseError::new("No columns detected in input."));
        }
        let headers = (0..col_count)
            .map(|idx| format!("Column {}", idx + 1))
            .collect();
        (headers, col_count)
    };

    if records.is_empty() {
        return Err(ParseError::new(
            "Header row found, but at least one data row is required.",
        ));
    }

    let rows = records
        .into_iter()
        .map(|mut row| {
            row.resize(col_count, String::new());
            row
        })
        .collect();

    Ok(DataTable {
        format,
        headers,
        rows,
        truncated,
    })
}

// ---------------------------------------------------------------------------
// Minimal RFC-8259 JSON parser (zero external dependencies)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum JsonVal {
    Null,
    Bool(bool),
    Number(String),
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

impl JsonVal {
    fn to_cell_string(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Bool(b) => b.to_string(),
            Self::Number(n) => n.clone(),
            Self::Str(s) => s.clone(),
            Self::Array(items) => format!("[{} items]", items.len()),
            Self::Object(entries) => format!("{{{} keys}}", entries.len()),
        }
    }
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    const MAX_DEPTH: usize = 32;

    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonVal, ParseError> {
        self.skip_ws();
        let b = self
            .peek()
            .ok_or_else(|| ParseError::new("Unexpected end of JSON input."))?;
        match b {
            b'"' => self.parse_string().map(JsonVal::Str),
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b't' => self.expect_literal("true", JsonVal::Bool(true)),
            b'f' => self.expect_literal("false", JsonVal::Bool(false)),
            b'n' => self.expect_literal("null", JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number(),
            _ => Err(ParseError::new(format!(
                "Unexpected character '{}' at byte {} in JSON.",
                b as char, self.pos
            ))),
        }
    }

    fn expect_literal(&mut self, lit: &str, val: JsonVal) -> Result<JsonVal, ParseError> {
        if self.src[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(ParseError::new(format!(
                "Invalid JSON token at byte {}.",
                self.pos
            )))
        }
    }

    fn parse_string(&mut self) -> Result<String, ParseError> {
        if self.peek() != Some(b'"') {
            return Err(ParseError::new(format!(
                "Expected '\"' at byte {}.",
                self.pos
            )));
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            match b {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let esc = self
                        .peek()
                        .ok_or_else(|| ParseError::new("Unterminated escape in JSON string."))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hex = self.src.get(self.pos..self.pos + 4).ok_or_else(|| {
                                ParseError::new("Incomplete \\uXXXX escape in JSON string.")
                            })?;
                            let code = u16::from_str_radix(hex, 16).map_err(|_| {
                                ParseError::new(format!("Invalid \\u{hex} escape in JSON string."))
                            })?;
                            self.pos += 4;
                            if let Some(ch) = char::from_u32(u32::from(code)) {
                                out.push(ch);
                            }
                        }
                        _ => {
                            return Err(ParseError::new(format!(
                                "Unsupported escape '\\{}' in JSON string.",
                                esc as char
                            )));
                        }
                    }
                }
                0x00..=0x1f => {
                    return Err(ParseError::new(
                        "Unescaped control character in JSON string.",
                    ));
                }
                _ => {
                    let ch = self.src[self.pos..].chars().next().unwrap_or('\0');
                    out.push(ch);
                    self.pos += ch.len_utf8();
                }
            }
        }
        Err(ParseError::new("Unterminated JSON string."))
    }

    fn parse_number(&mut self) -> Result<JsonVal, ParseError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return Err(ParseError::new(format!(
                "Invalid JSON number at byte {start}."
            )));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(ParseError::new(format!(
                    "Invalid JSON fraction at byte {start}."
                )));
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(ParseError::new(format!(
                    "Invalid JSON exponent at byte {start}."
                )));
            }
        }
        Ok(JsonVal::Number(self.src[start..self.pos].to_string()))
    }

    fn parse_array(&mut self) -> Result<JsonVal, ParseError> {
        if self.depth >= Self::MAX_DEPTH {
            return Err(ParseError::new("JSON nesting depth exceeds limit."));
        }
        self.depth += 1;
        self.pos += 1; // '['
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(JsonVal::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(JsonVal::Array(items));
                }
                _ => {
                    return Err(ParseError::new(format!(
                        "Expected ',' or ']' in JSON array at byte {}.",
                        self.pos
                    )));
                }
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonVal, ParseError> {
        if self.depth >= Self::MAX_DEPTH {
            return Err(ParseError::new("JSON nesting depth exceeds limit."));
        }
        self.depth += 1;
        self.pos += 1; // '{'
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(JsonVal::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err(ParseError::new(format!(
                    "Expected ':' after key '{key}' at byte {}.",
                    self.pos
                )));
            }
            self.pos += 1;
            let val = self.parse_value()?;
            entries.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(JsonVal::Object(entries));
                }
                _ => {
                    return Err(ParseError::new(format!(
                        "Expected ',' or '}}' in JSON object at byte {}.",
                        self.pos
                    )));
                }
            }
        }
    }
}

fn parse_json_table(input: &str) -> Result<DataTable, ParseError> {
    let mut parser = JsonParser::new(input);
    let root = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos < parser.bytes.len() {
        return Err(ParseError::new(format!(
            "Trailing characters after JSON value at byte {}.",
            parser.pos
        )));
    }

    match root {
        JsonVal::Array(items) => json_array_to_table(items),
        JsonVal::Object(entries) => json_columnar_to_table(entries),
        _ => Err(ParseError::new(
            "JSON root must be an array of objects ([{...}]) or a columnar object ({col: [...]}).",
        )),
    }
}

fn json_array_to_table(items: Vec<JsonVal>) -> Result<DataTable, ParseError> {
    if items.is_empty() {
        return Err(ParseError::new("JSON array is empty."));
    }

    let truncated = items.len() > MAX_STUDIO_ROWS;
    let slice = if truncated {
        &items[..MAX_STUDIO_ROWS]
    } else {
        &items[..]
    };

    let mut headers: Vec<String> = Vec::new();
    let mut header_index: BTreeMap<String, usize> = BTreeMap::new();

    for item in slice {
        let JsonVal::Object(entries) = item else {
            return Err(ParseError::new(
                "JSON array items must be objects (e.g., [{\"month\": \"Jan\", \"sales\": 120}]).",
            ));
        };
        for (key, _) in entries {
            if !header_index.contains_key(key) {
                let idx = headers.len();
                headers.push(key.clone());
                header_index.insert(key.clone(), idx);
            }
        }
    }

    if headers.is_empty() {
        return Err(ParseError::new("JSON objects contain no fields."));
    }

    let col_count = headers.len();
    let mut rows = Vec::with_capacity(slice.len());
    for item in slice {
        let JsonVal::Object(entries) = item else {
            continue;
        };
        let mut row = vec![String::new(); col_count];
        for (key, val) in entries {
            if let Some(&idx) = header_index.get(key) {
                row[idx] = val.to_cell_string();
            }
        }
        rows.push(row);
    }

    Ok(DataTable {
        format: DataFormat::Json,
        headers,
        rows,
        truncated,
    })
}

fn json_columnar_to_table(entries: Vec<(String, JsonVal)>) -> Result<DataTable, ParseError> {
    if entries.is_empty() {
        return Err(ParseError::new("JSON object is empty."));
    }

    let mut headers = Vec::with_capacity(entries.len());
    let mut columns: Vec<Vec<String>> = Vec::with_capacity(entries.len());
    let mut max_rows = 0usize;

    for (key, val) in entries {
        let JsonVal::Array(arr) = val else {
            return Err(ParseError::new(format!(
                "Columnar JSON expects arrays for each key, but '{key}' is not an array."
            )));
        };
        max_rows = max_rows.max(arr.len());
        headers.push(key);
        columns.push(
            arr.into_iter()
                .take(MAX_STUDIO_ROWS)
                .map(|v| v.to_cell_string())
                .collect(),
        );
    }

    if max_rows == 0 {
        return Err(ParseError::new("Columnar JSON arrays are empty."));
    }

    let truncated = max_rows > MAX_STUDIO_ROWS;
    let row_count = max_rows.min(MAX_STUDIO_ROWS);
    let mut rows = Vec::with_capacity(row_count);
    for r in 0..row_count {
        let row = columns
            .iter()
            .map(|col| col.get(r).cloned().unwrap_or_default())
            .collect();
        rows.push(row);
    }

    Ok(DataTable {
        format: DataFormat::Json,
        headers,
        rows,
        truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc4180_csv_with_quotes_and_bom() {
        let csv = "\u{feff}Month,\"Revenue, USD\",Notes\nJan,1200,\"Good \"\"Q1\"\" start\"\nFeb,1450,Steady\n";
        let table = parse_table(csv).expect("valid csv");
        assert_eq!(table.format, DataFormat::Csv);
        assert_eq!(table.headers, vec!["Month", "Revenue, USD", "Notes"]);
        assert_eq!(table.rows.len(), 2);
        assert_eq!(table.rows[0], vec!["Jan", "1200", "Good \"Q1\" start"]);
        assert_eq!(table.rows[1], vec!["Feb", "1450", "Steady"]);
    }

    #[test]
    fn detects_tsv_semicolon_and_pipe_csv() {
        let tsv = "Quarter\tMRR\tChurn\nQ1\t100\t5\nQ2\t140\t4\n";
        let t = parse_table(tsv).expect("valid tsv");
        assert_eq!(t.format, DataFormat::Tsv);
        assert_eq!(t.col_count(), 3);
        assert_eq!(t.row_count(), 2);

        let semi = "City;Temp;Humidity\nKL;32;78\nPenang;31;74\n";
        let s = parse_table(semi).expect("valid semicolon csv");
        assert_eq!(s.format, DataFormat::SemicolonCsv);
        assert_eq!(s.rows[0], vec!["KL", "32", "78"]);

        let pipe = "Region|Users|ARR\nAPAC|1200|48000\nEMEA|950|39000\n";
        let p = parse_table(pipe).expect("valid pipe csv");
        assert_eq!(p.format, DataFormat::PipeCsv);
        assert_eq!(p.headers, vec!["Region", "Users", "ARR"]);
        assert_eq!(p.rows[1], vec!["EMEA", "950", "39000"]);
    }

    #[test]
    fn supports_headerless_csv_with_synthetic_column_names() {
        let csv = "Jan,100\nFeb,140\nMar,185\n";
        let table = parse_table_with_options(csv, false).expect("headerless csv");
        assert_eq!(table.headers, vec!["Column 1", "Column 2"]);
        assert_eq!(table.row_count(), 3);
        assert_eq!(table.rows[0], vec!["Jan", "100"]);
    }

    #[test]
    fn parses_json_array_of_objects_with_missing_keys() {
        let json = r#"[
            {"month": "Jan", "revenue": 120, "cost": 40},
            {"month": "Feb", "revenue": 155, "profit": 95}
        ]"#;
        let table = parse_table(json).expect("valid json array");
        assert_eq!(table.format, DataFormat::Json);
        assert_eq!(table.headers, vec!["month", "revenue", "cost", "profit"]);
        assert_eq!(table.rows[0], vec!["Jan", "120", "40", ""]);
        assert_eq!(table.rows[1], vec!["Feb", "155", "", "95"]);
    }

    #[test]
    fn parses_json_columnar_object() {
        let json = r#"{"day": ["Mon", "Tue"], "orders": [42, 58]}"#;
        let table = parse_table(json).expect("valid columnar json");
        assert_eq!(table.format, DataFormat::Json);
        assert_eq!(table.headers, vec!["day", "orders"]);
        assert_eq!(table.rows[0], vec!["Mon", "42"]);
        assert_eq!(table.rows[1], vec!["Tue", "58"]);
    }

    #[test]
    fn rejects_empty_and_malformed_inputs_without_panicking() {
        assert!(parse_table("   \n  ").is_err());
        assert!(parse_table("HeaderOnly").is_err());
        assert!(parse_table("a,b\n\"unclosed,1").is_err());
        assert!(parse_table("[{\"a\": 1}").is_err());
        assert!(parse_table("[]").is_err());
    }
}
