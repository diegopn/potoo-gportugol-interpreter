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
        diagnostics
            .into_iter()
            .map(|mut diagnostic| {
                localize_diagnostic(&mut diagnostic, sources, &ranges);
                label_source_diagnostic(diagnostic, &ranges)
            })
            .collect::<Vec<_>>()
    })?;
    for token in &mut tokens {
        localize_span(&mut token.span, sources, &ranges);
    }

    Ok((tokens, ranges))
}

fn localize_span(span: &mut SourceSpan, sources: &[&str], ranges: &[SourceRange]) {
    localize_location(&mut span.start, sources, ranges);
    localize_location(&mut span.end, sources, ranges);
}

fn localize_diagnostic(diagnostic: &mut Diagnostic, sources: &[&str], ranges: &[SourceRange]) {
    localize_span(&mut diagnostic.span, sources, ranges);
}

fn localize_location(location: &mut SourceLocation, sources: &[&str], ranges: &[SourceRange]) {
    let Some((source, range)) = sources
        .iter()
        .zip(ranges)
        .find(|(_, range)| (range.start..=range.end).contains(&location.byte_offset))
    else {
        return;
    };
    let offset = location
        .byte_offset
        .saturating_sub(range.start)
        .min(source.len());
    let mut line = 1;
    let mut column = 1;
    let mut characters = source[..offset].chars().peekable();
    if source.starts_with('\u{feff}') {
        characters.next();
    }
    while let Some(character) = characters.next() {
        match character {
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                line += 1;
                column = 1;
            }
            '\n' => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
    }
    location.line = line;
    location.column = column;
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
