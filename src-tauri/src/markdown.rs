use pulldown_cmark::html::push_html;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::borrow::Cow;
use std::sync::OnceLock;
use syntect::easy::HighlightLines;
use syntect::highlighting::{Theme, ThemeSet};
use syntect::html::{styled_line_to_highlighted_html, IncludeBackground};
use syntect::parsing::SyntaxSet;
use syntect::util::LinesWithEndings;

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static THEME: OnceLock<Theme> = OnceLock::new();

fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn theme() -> &'static Theme {
    THEME.get_or_init(|| {
        let mut defaults = ThemeSet::load_defaults();
        defaults
            .themes
            .remove("base16-ocean.dark")
            .unwrap_or_default()
    })
}

pub fn warm_up() {
    let _ = syntax_set();
    let _ = theme();
}

pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn is_safe_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('/') {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
    {
        return true;
    }
    !lower.contains(':')
}

fn fence_marker(trimmed_start: &str) -> Option<(char, usize)> {
    let mut chars = trimmed_start.chars();
    let ch = chars.next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = trimmed_start.chars().take_while(|&c| c == ch).count();
    if count >= 3 {
        Some((ch, count))
    } else {
        None
    }
}

pub fn normalize_latex_delimiters(input: &str) -> Cow<'_, str> {
    if !input.contains('\\') {
        return Cow::Borrowed(input);
    }

    let mut out = String::with_capacity(input.len());
    let mut fence: Option<(char, usize)> = None;
    let mut inline_ticks: Option<usize> = None;

    for raw_line in input.split_inclusive('\n') {
        let trimmed = raw_line.trim_start_matches(' ');
        let leading_spaces = raw_line.len() - trimmed.len();

        if let Some((f_char, f_len)) = fence {
            out.push_str(raw_line);
            if leading_spaces <= 3 {
                if let Some((c, len)) = fence_marker(trimmed) {
                    let rest = trimmed[len..].trim();
                    if c == f_char && len >= f_len && rest.is_empty() {
                        fence = None;
                    }
                }
            }
            continue;
        }

        if inline_ticks.is_none() && leading_spaces <= 3 {
            if let Some((c, len)) = fence_marker(trimmed) {
                let info = &trimmed[len..];
                if c != '`' || !info.contains('`') {
                    fence = Some((c, len));
                    out.push_str(raw_line);
                    continue;
                }
            }
        }

        let bytes = raw_line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'`' {
                let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                out.push_str(&raw_line[i..i + run]);
                inline_ticks = match inline_ticks {
                    Some(open) if open == run => None,
                    Some(open) => Some(open),
                    None => Some(run),
                };
                i += run;
                continue;
            }

            if inline_ticks.is_none() && bytes[i] == b'\\' && i + 1 < bytes.len() {
                match bytes[i + 1] {
                    b'\\' => {
                        out.push_str("\\\\");
                        i += 2;
                        continue;
                    }
                    b'[' | b']' => {
                        out.push_str("$$");
                        i += 2;
                        continue;
                    }
                    b'(' | b')' => {
                        out.push('$');
                        i += 2;
                        continue;
                    }
                    _ => {}
                }
            }

            let ch = raw_line[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }

    Cow::Owned(out)
}

fn highlight_code_block(lang: &str, code: &str, block_idx: usize) -> String {
    let ss = syntax_set();
    let token = lang.trim();
    let mapped = match token.to_ascii_lowercase().as_str() {
        "ts" | "tsx" | "jsx" => "js",
        "py" => "py",
        "rs" => "rs",
        "sh" | "bash" | "zsh" | "shell" => "sh",
        "yml" => "yaml",
        "ps1" | "powershell" => "ps1",
        _ => token,
    };

    let syntax = ss
        .find_syntax_by_token(token)
        .or_else(|| ss.find_syntax_by_token(mapped))
        .unwrap_or_else(|| ss.find_syntax_plain_text());

    let mut highlighter = HighlightLines::new(syntax, theme());
    let mut highlighted = String::with_capacity(code.len() * 2);
    for line in LinesWithEndings::from(code) {
        match highlighter.highlight_line(line, ss) {
            Ok(ranges) => match styled_line_to_highlighted_html(&ranges[..], IncludeBackground::No)
            {
                Ok(html) => highlighted.push_str(&html),
                Err(_) => highlighted.push_str(&escape_html(line)),
            },
            Err(_) => highlighted.push_str(&escape_html(line)),
        }
    }

    let code_id = format!("code-{block_idx}");
    let clean_lang = escape_html(token);
    let lang_display = if clean_lang.is_empty() {
        "text"
    } else {
        clean_lang.as_str()
    };
    let (pre_label, btn_label) = if clean_lang.is_empty() {
        (
            format!("Code block {block_idx}"),
            format!("Copy code block {block_idx}"),
        )
    } else {
        (
            format!("{clean_lang} code block {block_idx}"),
            format!("Copy {clean_lang} code block {block_idx}"),
        )
    };

    format!(
        r#"<div class="code-block"><div class="code-header"><span class="code-lang">{lang_display}</span><div class="code-actions"><button type="button" class="copy-btn" command="--copy" commandfor="{code_id}" aria-label="{btn_label}">Copy</button></div></div><pre class="overlay-scroll" tabindex="0" role="region" aria-label="{pre_label}"><code id="{code_id}">{highlighted}</code></pre></div>"#
    )
}

pub fn render_markdown_to_html(input: &str) -> String {
    let normalized = normalize_latex_delimiters(input);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH;
    let parser = Parser::new_ext(&normalized, options);

    let mut events = Vec::new();
    let mut in_code_block = false;
    let mut has_table = false;
    let mut code_lang = String::new();
    let mut code_buf = String::new();
    let mut code_block_idx: usize = 0;

    for ev in parser {
        if in_code_block {
            match ev {
                Event::Text(t) => code_buf.push_str(&t),
                Event::Code(t) => code_buf.push_str(&t),
                Event::SoftBreak | Event::HardBreak => code_buf.push('\n'),
                Event::End(TagEnd::CodeBlock) => {
                    in_code_block = false;
                    code_block_idx += 1;
                    events.push(Event::Html(
                        highlight_code_block(&code_lang, &code_buf, code_block_idx).into(),
                    ));
                    code_lang.clear();
                    code_buf.clear();
                }
                _ => {}
            }
            continue;
        }

        match ev {
            Event::Html(s) | Event::InlineHtml(s) => events.push(Event::Text(s)),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                title,
                id,
            }) => {
                let safe_url = if is_safe_url(&dest_url) {
                    dest_url
                } else {
                    "#".into()
                };
                events.push(Event::Start(Tag::Link {
                    link_type,
                    dest_url: safe_url,
                    title,
                    id,
                }));
            }
            Event::Start(Tag::Table(align)) => {
                has_table = true;
                events.push(Event::Html(
                    r#"<div class="table-wrap overlay-scroll" tabindex="0" role="region" aria-label="Table">"#.into(),
                ));
                events.push(Event::Start(Tag::Table(align)));
            }
            Event::End(TagEnd::Table) => {
                events.push(Event::End(TagEnd::Table));
                events.push(Event::Html("</div>".into()));
            }
            Event::InlineMath(tex) => {
                let escaped = escape_html(&tex);
                events.push(Event::Html(
                    format!(r#"<span class="math-inline" data-tex="{escaped}">{escaped}</span>"#)
                        .into(),
                ));
            }
            Event::DisplayMath(tex) => {
                let escaped = escape_html(&tex);
                events.push(Event::Html(
                    format!(r#"<div class="math-display" data-tex="{escaped}">{escaped}</div>"#)
                        .into(),
                ));
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                code_buf.clear();
                code_lang = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
            }
            other => events.push(other),
        }
    }

    if in_code_block {
        code_block_idx += 1;
        events.push(Event::Html(
            highlight_code_block(&code_lang, &code_buf, code_block_idx).into(),
        ));
    }

    let mut html_out = String::with_capacity(input.len() * 2);
    push_html(&mut html_out, events.into_iter());
    if has_table {
        html_out = html_out
            .replace("<th>", r#"<th scope="col">"#)
            .replace("<th style=\"", r#"<th scope="col" style=""#);
    }
    html_out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_raw_html_and_unsafe_links() {
        let md = r#"Hello <script>alert(1)</script> [bad](javascript:alert(1)) [ok](https://example.com)"#;
        let html = render_markdown_to_html(md);
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("javascript:"));
        assert!(html.contains(r##"href="#""##));
        assert!(html.contains(r#"href="https://example.com""#));
    }

    #[test]
    fn preserves_math_and_ignores_code_delimiters() {
        let md = "Inline $a_1 + b_2$ and \\(x_1\\)\n\n\\[\\frac{x}{y}\\]\n\n`\\(literal\\)`\n\n```tex\n\\[kept\\]\n```";
        let normalized = normalize_latex_delimiters(md);
        assert!(normalized.contains(r#"\[kept\]"#));

        let html = render_markdown_to_html(md);
        assert!(html.contains(r#"<span class="math-inline" data-tex="a_1 + b_2">"#));
        assert!(html.contains(r#"<span class="math-inline" data-tex="x_1">"#));
        assert!(html.contains(r#"<div class="math-display" data-tex="\frac{x}{y}">"#));
        assert!(!html.contains("<em>"));
        assert!(html.contains(r#"<code>\(literal\)</code>"#));
        assert!(!html.contains(r#"data-tex="kept""#));
    }

    #[test]
    fn highlights_code_block_and_renders_gfm_table() {
        let md = "```rust\nfn main() { let x = 42; }\n```\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
        let html = render_markdown_to_html(md);
        assert!(html.contains(r#"class="code-block""#));
        assert!(html.contains(r#"class="code-header""#));
        assert!(html.contains(r#"<span class="code-lang">rust</span>"#));
        assert!(html.contains(r#"class="copy-btn""#));
        assert!(html.contains(r#"command="--copy""#));
        assert!(html.contains(r#"commandfor="code-1""#));
        assert!(html.contains(r#"<code id="code-1">"#));
        assert!(html.contains(r#"tabindex="0""#));
        assert!(html.contains(r#"role="region""#));
        assert!(html.contains(r#"style="color:"#));
        assert!(html.contains(r#"class="table-wrap overlay-scroll""#));
        assert!(html.contains("<table>"));
        assert!(html.contains("<thead>"));
        assert!(html.contains(r#"<th scope="col">"#));
        assert!(html.contains("<tbody>"));
    }

    #[test]
    fn normalize_latex_borrows_plain_markdown() {
        assert!(matches!(
            normalize_latex_delimiters("plain **markdown** $x$"),
            Cow::Borrowed(_)
        ));
    }
}
