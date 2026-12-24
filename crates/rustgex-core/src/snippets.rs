use crate::language::Language;
use crate::parser::{Flags, Flavor};

fn quote_c_like(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn quote_php_single(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            c => out.push(c),
        }
    }
    out.push('\'');
    out
}

fn escape_delimiter(pattern: &str, delim: char) -> String {
    let mut out = String::new();
    let mut escaped = false;
    for c in pattern.chars() {
        if escaped {
            out.push(c);
            escaped = false;
        } else if c == '\\' {
            out.push(c);
            escaped = true;
        } else if c == delim {
            out.push('\\');
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}

/// Ready-to-paste code in the selected flavour. All snippets anchor the match
/// at the slider position, matching what the visual tester reports.
pub fn generate_snippet(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
    start_at: usize,
    title: &str,
) -> String {
    generate_snippet_language(
        pattern,
        flavor,
        flags,
        text,
        start_at,
        title,
        Language::English,
    )
}

/// Localized variant of [`generate_snippet`]: code stays executable and only
/// human-readable comments/messages follow the interface language.
pub fn generate_snippet_language(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
    start_at: usize,
    title: &str,
    language: Language,
) -> String {
    let safe_title: String = title
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .collect();
    let slide_comment = language.text("slider position", "滑块位置");
    let no_match = language.text("No match at this position", "此位置没有匹配");
    match flavor {
        Flavor::JavaScript => {
            let mut f = flags
                .enabled_chars(Flavor::JavaScript)
                .into_iter()
                .collect::<String>();
            f.push('y'); // sticky: start the match at lastIndex
            format!(
                "// {safe_title}\n\
                 const pattern = new RegExp({}, \"{f}\");\n\
                 const text = {};\n\
                 pattern.lastIndex = {start_at}; // {slide_comment}\n\
                 const match = pattern.exec(text);\n\
                 console.log(match ? match[0] : \"{no_match}\");\n",
                quote_c_like(pattern),
                quote_c_like(text)
            )
        }
        Flavor::Python => {
            let mut names = Vec::new();
            if flags.ignore_case {
                names.push("re.IGNORECASE");
            }
            if flags.multiline {
                names.push("re.MULTILINE");
            }
            if flags.dotall {
                names.push("re.DOTALL");
            }
            if flags.ignore_whitespace {
                names.push("re.VERBOSE");
            }
            let flag_arg = if names.is_empty() {
                "0".to_string()
            } else {
                names.join(" | ")
            };
            format!(
                "# {safe_title}\n\
                 import re\n\n\
                 pattern = re.compile({}, {flag_arg})\n\
                 text = {}\n\
                 start = {start_at}  # {slide_comment}\n\
                 match = pattern.match(text, start)\n\
                 if match:\n\
                 \x20   print(match.group(0))\n\
                 else:\n\
                 \x20   print(\"{no_match}\")\n",
                quote_c_like(pattern),
                quote_c_like(text)
            )
        }
        Flavor::Pcre => {
            // JSON-compatible escapes work inside PHP double-quoted strings.
            let pat = escape_delimiter(pattern, '~');
            let mut f = String::new();
            if flags.ignore_case {
                f.push('i');
            }
            if flags.multiline {
                f.push('m');
            }
            if flags.dotall {
                f.push('s');
            }
            if flags.ignore_whitespace {
                f.push('x');
            }
            format!(
                "<?php\n\
                 // {safe_title}\n\
                 $pattern = {};\n\
                 $text = {};\n\
                 $start = {start_at}; // {slide_comment}\n\
                 if (preg_match($pattern, $text, $match, 0, $start)) {{\n\
                 \x20   echo $match[0], PHP_EOL;\n\
                 }} else {{\n\
                 \x20   echo \"{no_match}\", PHP_EOL;\n\
                 }}\n\
                 ?>\n",
                quote_php_single(&format!("~\\G(?:{pat})~{f}")),
                quote_c_like(text)
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn javascript_snippet_is_sticky_and_escaped() {
        let s = generate_snippet(
            "a\"b",
            Flavor::JavaScript,
            Flags::default(),
            "x\ny",
            2,
            "Test",
        );
        assert!(s.contains("new RegExp(\"a\\\"b\", \"y\")"));
        assert!(s.contains("pattern.lastIndex = 2"));
        assert!(s.contains("x\\ny"));
    }

    #[test]
    fn python_snippet_uses_match_pos_and_flags() {
        let flags = Flags {
            ignore_case: true,
            ignore_whitespace: true,
            ..Default::default()
        };
        let s = generate_snippet("a b", Flavor::Python, flags, "AB", 0, "T");
        assert!(s.contains("re.IGNORECASE | re.VERBOSE"));
        assert!(s.contains("pattern.match(text, start)"));
    }

    #[test]
    fn pcre_snippet_anchors_with_g_and_escapes_delimiters() {
        let flags = Flags {
            multiline: true,
            dotall: true,
            ..Default::default()
        };
        let s = generate_snippet("a~b", Flavor::Pcre, flags, "a~b", 0, "T");
        // Inside a PHP single-quoted string each regex backslash is doubled.
        assert!(s.contains("'~\\\\G(?:a\\\\~b)~ms'"));
        assert!(s.contains("preg_match($pattern, $text, $match, 0, $start)"));
    }

    #[test]
    fn chinese_snippets_localize_only_comments_and_messages() {
        let js = generate_snippet_language(
            "a\"b",
            Flavor::JavaScript,
            Flags::default(),
            "x\ny",
            2,
            "示例",
            Language::Chinese,
        );
        assert!(js.contains("new RegExp(\"a\\\"b\", \"y\")"));
        assert!(js.contains("// 滑块位置"));
        assert!(js.contains("此位置没有匹配"));
        let python = generate_snippet_language(
            "a b",
            Flavor::Python,
            Flags {
                ignore_case: true,
                ..Default::default()
            },
            "AB",
            0,
            "示例",
            Language::Chinese,
        );
        assert!(python.contains("# 滑块位置"));
        assert!(python.contains("print(\"此位置没有匹配\")"));
        let php = generate_snippet_language(
            "a~b",
            Flavor::Pcre,
            Flags {
                multiline: true,
                dotall: true,
                ..Default::default()
            },
            "a~b",
            0,
            "示例",
            Language::Chinese,
        );
        assert!(php.contains("'~\\\\G(?:a\\\\~b)~ms'"));
        assert!(php.contains("// 滑块位置"));
        assert!(php.contains("此位置没有匹配"));
    }
}
