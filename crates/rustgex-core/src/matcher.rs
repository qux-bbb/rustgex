use crate::parser::{Flags, Flavor, GroupKind, Node};
use serde::{Deserialize, Serialize};

/// One capture range, measured in Unicode scalar values (characters) of the
/// tested text so it can be used directly by the UI highlighter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureSpan {
    pub group: usize,
    pub name: Option<String>,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchResult {
    pub start: usize,
    pub end: usize,
    pub text: String,
    /// Overall match followed by every capture group. Groups which did not
    /// participate are present with `start == end` and `name == None`? No:
    /// see `unmatched_groups`.
    pub captures: Vec<CaptureSpan>,
    pub unmatched_groups: Vec<(usize, Option<String>)>,
}

impl MatchResult {
    pub fn is_empty(&self) -> bool {
        self.start == self.end
    }

    pub fn char_len(&self) -> usize {
        self.end.saturating_sub(self.start)
    }
}

#[derive(Clone, Debug)]
pub enum CompiledRegex {
    JavaScript(regress::Regex),
    Fancy(fancy_regex::Regex),
}

#[derive(Clone, Debug)]
pub struct CompileError {
    pub message: String,
}

impl std::fmt::Display for CompileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CompileError {}

impl CompiledRegex {
    pub fn compile(pattern: &str, flavor: Flavor, flags: Flags) -> Result<Self, CompileError> {
        match flavor {
            Flavor::JavaScript => {
                let f = regress::Flags {
                    icase: flags.ignore_case,
                    multiline: flags.multiline,
                    dot_all: flags.dotall,
                    ..Default::default()
                };
                regress::Regex::with_flags(pattern, f)
                    .map(CompiledRegex::JavaScript)
                    .map_err(|e| CompileError {
                        message: format!("JavaScript regex: {e}"),
                    })
            }
            Flavor::Python | Flavor::Pcre => {
                let pattern = if flavor == Flavor::JavaScript && flags.ignore_whitespace {
                    // JavaScript has no x flag; the UI never offers it.
                    pattern.to_string()
                } else {
                    pattern.to_string()
                };
                let mut builder = fancy_regex::RegexBuilder::new(&pattern);
                builder
                    .case_insensitive(flags.ignore_case)
                    .multi_line(flags.multiline)
                    .dot_matches_new_line(flags.dotall)
                    .ignore_whitespace(flags.ignore_whitespace)
                    .backtrack_limit(1_000_000)
                    .delegate_size_limit(10 * (1 << 20));
                builder
                    .build()
                    .map(CompiledRegex::Fancy)
                    .map_err(|e| CompileError {
                        message: format!("{} regex: {e}", flavor.name()),
                    })
            }
        }
    }
}

/// Evaluate an *anchored-at-slider* match: the match must begin at exactly the
/// chosen start character, mirroring Debuggex's "starting at the black triangle
/// slider" behavior. Engines are still allowed to inspect the text before the
/// start position for lookbehind, word boundaries and `^` semantics.
pub fn find_at_start(
    compiled: &CompiledRegex,
    text: &str,
    start_char: usize,
) -> Result<Option<MatchResult>, CompileError> {
    let total_chars = text.chars().count();
    let start_char = start_char.min(total_chars);
    let start_byte = char_to_byte(text, start_char);
    match compiled {
        CompiledRegex::JavaScript(re) => {
            let Some(m) = re.find_from(text, start_byte).next() else {
                return Ok(None);
            };
            if m.range.start != start_byte {
                return Ok(None);
            }
            let mut captures = Vec::new();
            let mut unmatched_groups = Vec::new();
            let group_count = m.captures.len();
            for group in 1..=group_count {
                match m.group(group) {
                    Some(range) => captures.push(CaptureSpan {
                        group,
                        name: None,
                        start: byte_to_char(text, range.start),
                        end: byte_to_char(text, range.end),
                        text: text.get(range.clone()).unwrap_or_default().to_string(),
                    }),
                    None => unmatched_groups.push((group, None)),
                }
            }
            Ok(Some(MatchResult {
                start: byte_to_char(text, m.range.start),
                end: byte_to_char(text, m.range.end),
                text: text.get(m.range.clone()).unwrap_or_default().to_string(),
                captures,
                unmatched_groups,
            }))
        }
        CompiledRegex::Fancy(re) => {
            let caps = re
                .captures_from_pos(text, start_byte)
                .map_err(|e| CompileError {
                    message: format!("match error: {e}"),
                })?;
            let Some(caps) = caps else { return Ok(None) };
            let Some(whole) = caps.get(0) else {
                return Ok(None);
            };
            if whole.start() != start_byte {
                return Ok(None);
            }
            let mut captures = Vec::new();
            let mut unmatched_groups = Vec::new();
            for group in 1..caps.len() {
                match caps.get(group) {
                    Some(m) => captures.push(CaptureSpan {
                        group,
                        name: None,
                        start: byte_to_char(text, m.start()),
                        end: byte_to_char(text, m.end()),
                        text: m.as_str().to_string(),
                    }),
                    None => unmatched_groups.push((group, None)),
                }
            }
            Ok(Some(MatchResult {
                start: byte_to_char(text, whole.start()),
                end: byte_to_char(text, whole.end()),
                text: whole.as_str().to_string(),
                captures,
                unmatched_groups,
            }))
        }
    }
}

/// Find every non-overlapping match in the whole test string, scanning from
/// left to right. This powers the preview strip: like Debuggex, the preview
/// shows all matches in the string while the `Start At` slider decides which
/// position the result row reports on.
pub fn find_all_matches(
    compiled: &CompiledRegex,
    text: &str,
) -> Result<Vec<MatchResult>, CompileError> {
    let mut results = Vec::new();
    match compiled {
        CompiledRegex::JavaScript(re) => {
            for m in re.find_iter(text) {
                let mut captures = Vec::new();
                let mut unmatched_groups = Vec::new();
                let group_count = m.captures.len();
                for group in 1..=group_count {
                    match m.group(group) {
                        Some(range) => captures.push(CaptureSpan {
                            group,
                            name: None,
                            start: byte_to_char(text, range.start),
                            end: byte_to_char(text, range.end),
                            text: text.get(range.clone()).unwrap_or_default().to_string(),
                        }),
                        None => unmatched_groups.push((group, None)),
                    }
                }
                results.push(MatchResult {
                    start: byte_to_char(text, m.range.start),
                    end: byte_to_char(text, m.range.end),
                    text: text.get(m.range.clone()).unwrap_or_default().to_string(),
                    captures,
                    unmatched_groups,
                });
            }
        }
        CompiledRegex::Fancy(re) => {
            for caps in re.captures_iter(text) {
                let caps = caps.map_err(|e| CompileError {
                    message: format!("match error: {e}"),
                })?;
                let Some(whole) = caps.get(0) else {
                    continue;
                };
                let mut captures = Vec::new();
                let mut unmatched_groups = Vec::new();
                for group in 1..caps.len() {
                    match caps.get(group) {
                        Some(m) => captures.push(CaptureSpan {
                            group,
                            name: None,
                            start: byte_to_char(text, m.start()),
                            end: byte_to_char(text, m.end()),
                            text: m.as_str().to_string(),
                        }),
                        None => unmatched_groups.push((group, None)),
                    }
                }
                results.push(MatchResult {
                    start: byte_to_char(text, whole.start()),
                    end: byte_to_char(text, whole.end()),
                    text: whole.as_str().to_string(),
                    captures,
                    unmatched_groups,
                });
            }
        }
    }
    Ok(results)
}

fn apply_names(result: &mut MatchResult, names: &[(usize, String)]) {
    for span in &mut result.captures {
        if let Some((_, name)) = names.iter().find(|(idx, _)| *idx == span.group) {
            span.name = Some(name.clone());
        }
    }
    for (group, name) in &mut result.unmatched_groups {
        if let Some((_, n)) = names.iter().find(|(idx, _)| idx == group) {
            *name = Some(n.clone());
        }
    }
}

/// Extract capture-group names from the visualization AST. This is used for
/// matching engines which cannot iterate names directly.
pub fn capture_names(node: &Node) -> Vec<(usize, String)> {
    fn walk(node: &Node, out: &mut Vec<(usize, String)>) {
        match node {
            Node::Group { kind, body } => {
                if let GroupKind::Capturing {
                    index,
                    name: Some(name),
                } = kind
                {
                    out.push((*index, name.clone()));
                }
                walk(body, out);
            }
            Node::Sequence(items) | Node::Alternation(items) => {
                for item in items {
                    walk(item, out);
                }
            }
            Node::Repeat { body, .. } => walk(body, out),
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(node, &mut out);
    out
}

fn char_to_byte(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map(|(byte, _)| byte)
        .unwrap_or(text.len())
}

fn byte_to_char(text: &str, byte_index: usize) -> usize {
    let b = byte_index.min(text.len());
    text[..b].chars().count()
}

/// Compile and evaluate in one call. Returns the engine error if compilation
/// fails; an expression that compiles but does not match returns `Ok(None)`.
pub fn evaluate(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
    start_char: usize,
) -> Result<Option<MatchResult>, CompileError> {
    let compiled = CompiledRegex::compile(pattern, flavor, flags)?;
    let mut result = find_at_start(&compiled, text, start_char)?;
    if let Some(result) = result.as_mut()
        && let Ok(ast) = crate::parser::parse(pattern, flags)
    {
        apply_names(result, &capture_names(&ast));
    }
    Ok(result)
}

/// Compile a pattern and collect every global match in `text`. Capture names
/// come from the visualization AST, exactly as in [`evaluate`].
pub fn evaluate_all(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
) -> Result<Vec<MatchResult>, CompileError> {
    let compiled = CompiledRegex::compile(pattern, flavor, flags)?;
    let mut results = find_all_matches(&compiled, text)?;
    if let Ok(ast) = crate::parser::parse(pattern, flags) {
        let names = capture_names(&ast);
        for result in &mut results {
            apply_names(result, &names);
        }
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchored_start_matches_only_at_slider() {
        let flags = Flags::default();
        assert!(
            evaluate(r"\d+", Flavor::JavaScript, flags, "abc 123", 0)
                .unwrap()
                .is_none()
        );
        let m = evaluate(r"\d+", Flavor::JavaScript, flags, "abc 123", 4)
            .unwrap()
            .unwrap();
        assert_eq!((m.start, m.end, m.text.as_str()), (4, 7, "123"));
    }

    #[test]
    fn reports_captures_in_character_indices() {
        let flags = Flags::default();
        let m = evaluate(
            r"(?<word>[a-z]+)-(\d+)",
            Flavor::JavaScript,
            flags,
            "é abc-42!",
            2,
        )
        .unwrap()
        .unwrap();
        assert_eq!(m.text, "abc-42");
        assert_eq!(m.captures.len(), 2);
        assert_eq!(m.captures[0].text, "abc");
        assert_eq!((m.captures[0].start, m.captures[0].end), (2, 5));
        assert_eq!(m.captures[1].text, "42");
        assert_eq!(m.captures[1].group, 2);
        assert_eq!(m.end, 8);
    }

    #[test]
    fn javascript_flags_work() {
        let flags = Flags {
            ignore_case: true,
            ..Default::default()
        };
        assert!(
            evaluate("abc", Flavor::JavaScript, flags, "ABC", 0)
                .unwrap()
                .is_some()
        );
        assert!(
            evaluate("^b", Flavor::JavaScript, Flags::default(), "a\nb", 2)
                .unwrap()
                .is_none()
        );
        let ml = Flags {
            multiline: true,
            ..Default::default()
        };
        assert!(
            evaluate("^b", Flavor::JavaScript, ml, "a\nb", 2)
                .unwrap()
                .is_some()
        );
        let dotall = Flags {
            dotall: true,
            ..Default::default()
        };
        assert!(
            evaluate("a.b", Flavor::JavaScript, dotall, "a\nb", 0)
                .unwrap()
                .is_some()
        );
        assert!(
            evaluate("a.b", Flavor::JavaScript, Flags::default(), "a\nb", 0)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn python_and_pcre_features() {
        for flavor in [Flavor::Python, Flavor::Pcre] {
            let m = evaluate(r"(?<=@)(\w+)", flavor, Flags::default(), "mail @alice", 6)
                .unwrap()
                .unwrap();
            assert_eq!(m.text, "alice");
            let m = evaluate(r"(\w+)\s+\1", flavor, Flags::default(), "ha ha", 0)
                .unwrap()
                .unwrap();
            assert_eq!(m.text, "ha ha");
        }
    }

    #[test]
    fn invalid_patterns_return_errors() {
        assert!(evaluate("(", Flavor::JavaScript, Flags::default(), "x", 0).is_err());
        assert!(evaluate("[z-a]", Flavor::Python, Flags::default(), "x", 0).is_err());
    }

    #[test]
    fn ignore_whitespace_flag_is_honored() {
        let flags = Flags {
            ignore_whitespace: true,
            ..Default::default()
        };
        let m = evaluate("a b # hi\n c", Flavor::Python, flags, "abc", 0)
            .unwrap()
            .unwrap();
        assert_eq!(m.text, "abc");
    }

    #[test]
    fn global_matches_scan_the_whole_string_for_every_flavour() {
        for flavor in [Flavor::JavaScript, Flavor::Python, Flavor::Pcre] {
            let matches =
                evaluate_all(r"(?<word>[a-z]+)", flavor, Flags::default(), "one 22 three").unwrap();
            let texts: Vec<&str> = matches.iter().map(|m| m.text.as_str()).collect();
            assert_eq!(texts, ["one", "three"], "{flavor:?}");
            assert_eq!(matches[0].start, 0);
            assert_eq!(matches[1].start, 7);
            assert_eq!(matches[1].captures[0].name.as_deref(), Some("word"));
            assert_eq!(matches[1].captures[0].text, "three");
        }
    }

    #[test]
    fn global_matches_use_character_indices_and_allow_empty_matches() {
        for flavor in [Flavor::JavaScript, Flavor::Python, Flavor::Pcre] {
            let numbers = evaluate_all(r"\d+", flavor, Flags::default(), "é12x3").unwrap();
            let spans: Vec<(usize, usize, &str)> = numbers
                .iter()
                .map(|m| (m.start, m.end, m.text.as_str()))
                .collect();
            assert_eq!(spans, [(1, 3, "12"), (4, 5, "3")], "{flavor:?}");

            let empty = evaluate_all(r"\d*", flavor, Flags::default(), "a1b").unwrap();
            assert!(!empty.is_empty(), "{flavor:?}");
            assert!(
                empty.windows(2).all(|w| w[0].end <= w[1].start),
                "{flavor:?}"
            );
            assert_eq!(empty[0].start, 0, "{flavor:?}");
            assert!(empty.iter().any(|m| m.text == "1"), "{flavor:?}");
        }
    }
}
