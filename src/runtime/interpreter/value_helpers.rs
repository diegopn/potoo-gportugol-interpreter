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
    let input = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (negative, unsigned) = match input.as_bytes().first() {
        Some(b'-') => (true, &input[1..]),
        Some(b'+') => (false, &input[1..]),
        _ => (false, input),
    };
    let sign = |value: f64| if negative { -value } else { value };
    let lower = unsigned.as_bytes();
    if lower
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"inf"))
    {
        return sign(f64::INFINITY);
    }
    if lower
        .get(..3)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"nan"))
    {
        return sign(f64::NAN);
    }
    if lower
        .get(..2)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"0x"))
    {
        if let Some(value) = hex_real_prefix(&lower[2..]) {
            return sign(value);
        }
    }
    let token = numeric_prefix(input, true);
    token.parse().unwrap_or(0.0)
}

// Accept the hexadecimal floating-point prefix used by C's atof in the C locale.
fn hex_real_prefix(bytes: &[u8]) -> Option<f64> {
    let mut cursor = 0;
    let mut point = None;
    let mut digits = 0_i64;
    let mut first_nonzero = None;
    let mut retained = 0_i64;
    let mut significand = 0.0;
    while let Some(&byte) = bytes.get(cursor) {
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            b'.' if point.is_none() => {
                point = Some(digits);
                cursor += 1;
                continue;
            }
            _ => break,
        };
        if digit != 0 && first_nonzero.is_none() {
            first_nonzero = Some(digits);
        }
        if first_nonzero.is_some() && retained < 16 {
            significand = significand * 16.0 + f64::from(digit);
            retained += 1;
        }
        digits = digits.saturating_add(1);
        cursor += 1;
    }
    if digits == 0 {
        return None;
    }
    let Some(first_nonzero) = first_nonzero else {
        return Some(0.0);
    };
    let mut exponent = 0_i64;
    if matches!(bytes.get(cursor), Some(b'p' | b'P')) {
        cursor += 1;
        let negative = bytes.get(cursor) == Some(&b'-');
        if matches!(bytes.get(cursor), Some(b'+' | b'-')) {
            cursor += 1;
        }
        while let Some(byte @ b'0'..=b'9') = bytes.get(cursor) {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i64::from(*byte - b'0'));
            cursor += 1;
        }
        if negative {
            exponent = exponent.saturating_neg();
        }
    }
    let fractional_exponent = point
        .unwrap_or(digits)
        .saturating_sub(first_nonzero)
        .saturating_sub(retained)
        .saturating_mul(4);
    let exponent = exponent
        .saturating_add(fractional_exponent)
        .clamp(-20_000, 20_000) as i32;
    Some(significand * 2_f64.powi(exponent))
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
