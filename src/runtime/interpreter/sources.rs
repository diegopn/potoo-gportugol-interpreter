use super::*;

pub(super) fn lex_sources(
    sources: &[&str],
) -> Result<(Vec<Token>, Vec<SourceRange>), Vec<Diagnostic>> {
    let mut combined = String::new();
    let mut ranges = Vec::with_capacity(sources.len());
    let mut base = 0_usize;
    for (index, source) in sources.iter().enumerate() {
        let range = SourceRange {
            start: base,
            end: base.saturating_add(source.len()),
            label: format!("source {}", index + 1),
        };
        ranges.push(range);
        if index > 0 && source.starts_with('\u{feff}') {
            combined.push_str("   ");
            combined.push_str(&source['\u{feff}'.len_utf8()..]);
        } else {
            combined.push_str(source);
        }
        if index + 1 < sources.len() {
            combined.push('\n');
        }
        base = combined.len();
    }

    let mut tokens = lex(&combined).map_err(|diagnostics| {
        let mut cursor = PositionCursor::new(sources, &ranges);
        diagnostics
            .into_iter()
            .map(|mut diagnostic| {
                cursor.localize(&mut diagnostic.span.start);
                cursor.localize(&mut diagnostic.span.end);
                label_source_diagnostic(diagnostic, &ranges)
            })
            .collect::<Vec<_>>()
    })?;
    let mut cursor = PositionCursor::new(sources, &ranges);
    for token in &mut tokens {
        cursor.localize(&mut token.span.start);
        cursor.localize(&mut token.span.end);
    }

    Ok((tokens, ranges))
}

struct PositionCursor<'a> {
    sources: &'a [&'a str],
    ranges: &'a [SourceRange],
    index: usize,
    offset: usize,
    line: usize,
    column: usize,
    after_cr: bool,
}

impl<'a> PositionCursor<'a> {
    fn new(sources: &'a [&'a str], ranges: &'a [SourceRange]) -> Self {
        Self {
            sources,
            ranges,
            index: 0,
            offset: 0,
            line: 1,
            column: 1,
            after_cr: false,
        }
    }

    fn localize(&mut self, location: &mut SourceLocation) {
        let index = self
            .ranges
            .partition_point(|range| range.end < location.byte_offset);
        let Some((source, range)) = self.sources.get(index).zip(self.ranges.get(index)) else {
            return;
        };
        if index != self.index || location.byte_offset.saturating_sub(range.start) < self.offset {
            self.index = index;
            self.offset = 0;
            self.line = 1;
            self.column = 1;
            self.after_cr = false;
        }
        if self.offset == 0 && source.starts_with('\u{feff}') {
            self.offset = '\u{feff}'.len_utf8();
        }
        let offset = location
            .byte_offset
            .saturating_sub(range.start)
            .min(source.len())
            .max(self.offset);
        if let Some(text) = source.get(self.offset..offset) {
            for character in text.chars() {
                match character {
                    '\r' => {
                        self.line += 1;
                        self.column = 1;
                        self.after_cr = true;
                    }
                    '\n' => {
                        if !self.after_cr {
                            self.line += 1;
                        }
                        self.column = 1;
                        self.after_cr = false;
                    }
                    _ => {
                        self.column += 1;
                        self.after_cr = false;
                    }
                }
            }
            self.offset = offset;
        }
        location.line = self.line;
        location.column = self.column;
    }
}

pub(super) fn label_source_diagnostic(
    mut diagnostic: Diagnostic,
    ranges: &[SourceRange],
) -> Diagnostic {
    if let Some(range) = ranges
        .iter()
        .find(|range| (range.start..=range.end).contains(&diagnostic.span.start.byte_offset))
    {
        diagnostic.message = format!("{}: {}", range.label, diagnostic.message);
        diagnostic.span.start.byte_offset = diagnostic
            .span
            .start
            .byte_offset
            .saturating_sub(range.start);
        diagnostic.span.end.byte_offset =
            diagnostic.span.end.byte_offset.saturating_sub(range.start);
    }
    diagnostic
}
