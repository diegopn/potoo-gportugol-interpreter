use super::*;

pub(super) fn parse_integer_prefix(input: &str) -> i64 {
    let token = numeric_prefix(input, false);
    token
        .parse::<i64>()
        .map(|value| i64::from(value as i32))
        .unwrap_or(0)
}

pub(super) fn round_gpt_real(value: f64) -> f64 {
    if value == 0.0 || !value.is_finite() {
        return value;
    }

    // GPT 1.4.0's interpreted arithmetic retains six significant decimal digits.
    format!("{value:.5e}").parse().unwrap_or(value)
}

pub(super) fn parse_real_prefix(input: &str) -> f64 {
    let token = numeric_prefix(input, true);
    token.parse().unwrap_or(0.0)
}

pub(super) fn numeric_prefix(input: &str, decimal: bool) -> &str {
    let input = input.trim_start();
    let bytes = input.as_bytes();
    let mut cursor = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        cursor += 1;
    }
    let mut digits = 0;
    while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
        cursor += 1;
        digits += 1;
    }
    if decimal && bytes.get(cursor) == Some(&b'.') {
        cursor += 1;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return "";
    }
    let mut end = cursor;
    if decimal && matches!(bytes.get(cursor), Some(b'e' | b'E')) {
        let exponent_start = cursor;
        cursor += 1;
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        let exponent_digits = cursor;
        while bytes.get(cursor).is_some_and(u8::is_ascii_digit) {
            cursor += 1;
        }
        if cursor > exponent_digits {
            end = cursor;
        } else {
            end = exponent_start;
        }
    }
    &input[..end]
}

pub(super) fn parse_logical(input: &str) -> bool {
    !matches!(input, "" | "falso" | "0")
}

pub(super) fn literal_length(value: &Value) -> usize {
    match value {
        Value::Literal(text) => text.len(),
        _ => 0,
    }
}

pub(super) fn literal_equal(left: &Value, right: &Value) -> bool {
    let left = match left {
        Value::Literal(value) => value.as_str(),
        Value::NullLiteral => "",
        _ => return false,
    };
    let right = match right {
        Value::Literal(value) => value.as_str(),
        Value::NullLiteral => "",
        _ => return false,
    };
    left == right
}

pub(super) fn array_size(dimensions: &[usize]) -> Option<usize> {
    dimensions
        .iter()
        .try_fold(1_usize, |total, dimension| total.checked_mul(*dimension))
}

pub(super) fn snapshot_value(value: &Value) -> String {
    match value {
        Value::Array { dimensions, .. } => format!(
            "[{}]",
            dimensions
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(" × ")
        ),
        _ => value.output_text().unwrap_or_default(),
    }
}
