use crate::i18n::Lang;
use crate::types::SlideData;

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn slice_chars(s: &str, count: usize) -> String {
    s.chars().take(count).collect()
}

fn wrap_text_lines(text: &str, max_chars_per_line: usize, max_lines: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }

    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();

    for word in words {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", current, word)
        };

        if char_len(&candidate) <= max_chars_per_line {
            current = candidate;
        } else {
            if !current.is_empty() {
                lines.push(current);
                if lines.len() >= max_lines {
                    if let Some(last) = lines.last_mut() {
                        let keep = max_chars_per_line.saturating_sub(1).max(1);
                        *last = format!("{}…", slice_chars(last, keep));
                    }
                    return lines;
                }
            }
            current = if char_len(word) > max_chars_per_line {
                let keep = max_chars_per_line.saturating_sub(1).max(1);
                format!("{}…", slice_chars(word, keep))
            } else {
                word.to_string()
            };
        }
    }

    if !current.is_empty() && lines.len() < max_lines {
        lines.push(current);
    }
    lines
}

pub fn render_slide_preview_svg(
    slide: &SlideData,
    total_slides: usize,
    deck_name: &str,
    lang: Lang,
) -> String {
    let title_lines = wrap_text_lines(&slide.title, 34, 2);
    let bullets: Vec<&String> = slide.body_lines.iter().take(4).collect();

    let title_svg = title_lines
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            format!(
                r##"<text x="64" y="{}" fill="#F3F4F6" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="40" font-weight="600">{}</text>"##,
                138 + idx * 52,
                escape_xml(line)
            )
        })
        .collect::<Vec<_>>()
        .join("");

    let body_start_y = 138 + title_lines.len() * 52 + 34;
    let mut current_y = body_start_y;
    let mut body_chunks: Vec<String> = Vec::new();

    for raw_bullet in bullets {
        let wrapped = wrap_text_lines(raw_bullet, 52, 2);
        if wrapped.is_empty() || current_y > 456 {
            continue;
        }
        body_chunks.push(format!(
            r##"<circle cx="74" cy="{}" r="4.5" fill="#D4A048" />"##,
            current_y - 9
        ));
        for (w_idx, w_line) in wrapped.iter().enumerate() {
            body_chunks.push(format!(
                r##"<text x="96" y="{}" fill="#B8C0CC" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="25" font-weight="400">{}</text>"##,
                current_y + w_idx * 34,
                escape_xml(w_line)
            ));
        }
        current_y += wrapped.len() * 34 + 18;
    }

    if body_chunks.is_empty() {
        let note_hint = if !slide.notes.trim().is_empty() {
            lang.slide_has_notes()
        } else {
            lang.slide_no_text()
        };
        body_chunks.push(format!(
            r##"<text x="64" y="{}" fill="#6E7785" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="24">{}</text>"##,
            body_start_y + 12,
            escape_xml(note_hint)
        ));
    }

    let safe_deck = if char_len(deck_name) > 48 {
        escape_xml(&format!("{}…", slice_chars(deck_name, 47)))
    } else {
        escape_xml(deck_name)
    };

    let progress_ratio = if total_slides > 0 {
        (slide.index as f64 / total_slides as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let progress_width = (960.0 * progress_ratio).round() as usize;

    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 540" width="960" height="540" role="img" aria-label="Slide {index}">
  <rect width="960" height="540" fill="#15181D" />
  <text x="64" y="64" fill="#7D8694" font-family="-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" font-size="20" font-weight="500">{safe_deck}</text>
  <text x="896" y="64" text-anchor="end" fill="#D4A048" font-family="ui-monospace, SFMono-Regular, Menlo, monospace" font-size="22" font-weight="600">{idx_pad:02} / {tot_pad:02}</text>
  <line x1="64" y1="86" x2="896" y2="86" stroke="#242932" stroke-width="1.5" />
  {title_svg}
  {body_joined}
  <rect x="0" y="532" width="960" height="8" fill="#1E232B" />
  <rect x="0" y="532" width="{progress_width}" height="8" fill="#D4A048" />
</svg>"##,
        index = slide.index,
        safe_deck = safe_deck,
        idx_pad = slide.index,
        tot_pad = total_slides,
        title_svg = title_svg,
        body_joined = body_chunks.join("\n  "),
        progress_width = progress_width,
    )
}
