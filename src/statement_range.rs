use std::ops::Range;

use crate::{SourceRegionKind, editor_regions};

// Each interpreter defines its own source line convention.
const UNIVERSAL_LINES: bool = true;
const IGNORE_BOM: bool = true;

fn line_bounds(source: &str, wanted: usize) -> Option<Range<usize>> {
    if wanted == 0 {
        return None;
    }
    let initial = usize::from(IGNORE_BOM && source.starts_with('\u{feff}')) * '\u{feff}'.len_utf8();
    let (mut line, mut start) = (1, initial);
    let mut chars = source[initial..].char_indices().peekable();
    while let Some((relative, character)) = chars.next() {
        if character == '\n' || (UNIVERSAL_LINES && character == '\r') {
            let byte = initial + relative;
            if line == wanted {
                return Some(start..byte);
            }
            let mut width = character.len_utf8();
            if UNIVERSAL_LINES
                && character == '\r'
                && chars.peek().is_some_and(|(_, next)| *next == '\n')
            {
                chars.next();
                width += 1;
            }
            line += 1;
            start = byte + width;
        }
    }
    (line == wanted).then_some(start..source.len())
}

/// Select a complete statement for editor recovery. Delimiters inside native
/// lexer regions are ignored. Byte ranges preserve the original source.
pub fn statement_range(source: &str, line: usize, column: usize) -> Option<Range<usize>> {
    if line == 0 || column == 0 {
        return None;
    }
    let offsets = source
        .char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(source.len()))
        .collect::<Vec<_>>();
    let regions = editor_regions(source, &|| false)?;
    let mut regions = regions.iter().peekable();
    let mut ranges = Vec::<Range<usize>>::new();
    let mut start = None;
    let mut end = 0;
    let (mut parens, mut brackets) = (0usize, 0usize);
    let mut index = usize::from(IGNORE_BOM && source.starts_with('\u{feff}'));
    while index + 1 < offsets.len() {
        let byte = offsets[index];
        if let Some(region) = regions.peek()
            && region.range.start == index
        {
            if region.kind == SourceRegionKind::Literal {
                start.get_or_insert(byte);
                end = offsets[region.range.end];
                index = region.range.end;
                regions.next();
                continue;
            }
            // A multiline comment can still contain a statement boundary.
            let region_end = region.range.end;
            regions.next();
            while index < region_end {
                let character = source[offsets[index]..].chars().next()?;
                if (character == '\n' || (UNIVERSAL_LINES && character == '\r'))
                    && parens == 0
                    && brackets == 0
                    && let Some(begin) = start.take()
                {
                    ranges.push(begin..end);
                }
                index += 1;
            }
            continue;
        }
        let character = source[byte..].chars().next()?;
        let next = offsets[index + 1];
        if character == '\n' || (UNIVERSAL_LINES && character == '\r') {
            if parens == 0
                && brackets == 0
                && let Some(begin) = start.take()
            {
                ranges.push(begin..end);
            }
        } else if !character.is_whitespace() && !(IGNORE_BOM && character == '\u{feff}') {
            start.get_or_insert(byte);
            match character {
                '(' => parens += 1,
                ')' => parens = parens.saturating_sub(1),
                '[' => brackets += 1,
                ']' => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            end = next;
            if character == ';'
                && parens == 0
                && brackets == 0
                && let Some(begin) = start.take()
            {
                ranges.push(begin..end);
            }
        }
        index += 1;
    }
    if parens != 0 || brackets != 0 {
        return None;
    }
    if let Some(begin) = start {
        ranges.push(begin..end);
    }
    let bounds = line_bounds(source, line)?;
    let text = source.get(bounds.clone())?;
    let target = if column == text.chars().count() + 1 {
        bounds.end
    } else {
        bounds.start + text.char_indices().nth(column - 1)?.0
    };
    ranges
        .iter()
        .find(|range| range.contains(&target))
        .cloned()
        .or_else(|| ranges.iter().find(|range| range.end == target).cloned())
        .or_else(|| {
            ranges
                .iter()
                .find(|range| bounds.contains(&range.start) && target < range.start)
                .cloned()
        })
        .or_else(|| {
            ranges
                .iter()
                .rev()
                .find(|range| {
                    range.end >= bounds.start && range.end <= bounds.end && target > range.end
                })
                .cloned()
        })
}
