//! `rustgex-core` — the engine behind the rustgex desktop workbench.
//!
//! It contains a visualization-oriented regex parser, Debuggex-style railroad
//! layout and SVG renderer, flavour-aware anchored matching, an offline
//! example library, code snippet generation and the quick-reference content.
//! The crate has no GUI dependencies and can be tested in isolation.

pub mod cheatsheet;
pub mod diagram;
pub mod language;
pub mod matcher;
pub mod parser;
pub mod samples;
pub mod snippets;
pub mod stepper;

pub use cheatsheet::{CheatItem, CheatSection, cheatsheet};
pub use diagram::{
    CAPTURE_COLORS, Diagram, STEP_MARKER_COLOR, build_diagram, build_diagram_highlighted,
    build_diagram_language,
};
pub use language::Language;
pub use matcher::{
    CaptureSpan, CompileError, MatchResult, capture_names, evaluate, evaluate_all, find_all_matches,
};
pub use parser::{
    AnchorKind, FlagDef, Flags, Flavor, GroupKind, LiteralGlyph, Node, ParseError, describe,
    describe_language, localize_class_label, parse, repeat_label, repeat_label_language,
};
pub use samples::{Category, Sample, sample_by_id, samples};
pub use snippets::{generate_snippet, generate_snippet_language};
pub use stepper::{PatternStep, pattern_step, pattern_step_offset};

/// Analyze a pattern: parse it for visualization and compile/evaluate it.
/// Keeps the two error channels separate because a perfectly valid engine
/// expression can use syntax the diagram parser only shows as a raw construct.
#[derive(Clone, Debug)]
pub struct Analysis {
    pub ast: Option<Node>,
    pub parse_error: Option<ParseError>,
    pub diagram: Option<Diagram>,
    pub engine_error: Option<CompileError>,
    pub matched: bool,
    pub match_result: Option<MatchResult>,
    /// Non-overlapping matches across the whole test string, independent of
    /// `start_at`. The preview strip uses these; the result row uses
    /// `match_result`.
    pub all_matches: Vec<MatchResult>,
}

pub fn analyze(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
    start_at: usize,
) -> Analysis {
    analyze_language(pattern, flavor, flags, text, start_at, Language::English)
}

/// Analyze a pattern with localized diagram captions and AST descriptions.
pub fn analyze_language(
    pattern: &str,
    flavor: Flavor,
    flags: Flags,
    text: &str,
    start_at: usize,
    language: Language,
) -> Analysis {
    let (ast, parse_error, diagram) = match parse(pattern, flags) {
        Ok(ast) => {
            let d = build_diagram_language(&ast, language);
            (Some(ast), None, Some(d))
        }
        Err(err) => (None, Some(err), None),
    };
    let (engine_error, matched, match_result, all_matches) =
        match evaluate(pattern, flavor, flags, text, start_at) {
            Ok(result) => (
                None,
                result.is_some(),
                result,
                evaluate_all(pattern, flavor, flags, text).unwrap_or_default(),
            ),
            Err(err) => (Some(err), false, None, Vec::new()),
        };
    Analysis {
        ast,
        parse_error,
        diagram,
        engine_error,
        matched,
        match_result,
        all_matches,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combined_analysis_reports_match_and_diagram() {
        let a = analyze(
            r"(?<word>[a-z]+)-(\d+)",
            Flavor::JavaScript,
            Flags::default(),
            "id abc-42!",
            3,
        );
        assert!(a.parse_error.is_none());
        assert!(a.engine_error.is_none());
        assert!(a.matched);
        assert_eq!(a.match_result.unwrap().text, "abc-42");
        assert!(a.diagram.is_some());
    }

    #[test]
    fn combined_analysis_surfaces_engine_errors() {
        let a = analyze("(", Flavor::JavaScript, Flags::default(), "abc", 0);
        assert!(a.parse_error.is_some());
        assert!(a.engine_error.is_some());
        assert!(!a.matched);
        assert!(a.diagram.is_none());
    }

    #[test]
    fn preview_matches_are_global_while_the_result_uses_start_at() {
        let at_zero = analyze("hel{2}o", Flavor::JavaScript, Flags::default(), "hello", 0);
        assert!(at_zero.matched);
        assert_eq!(at_zero.all_matches.len(), 1);
        assert_eq!(at_zero.all_matches[0].text, "hello");

        let at_one = analyze("hel{2}o", Flavor::JavaScript, Flags::default(), "hello", 1);
        assert!(!at_one.matched);
        assert!(at_one.match_result.is_none());
        assert_eq!(at_one.all_matches.len(), 1);
        assert_eq!(
            (at_one.all_matches[0].start, at_one.all_matches[0].end),
            (0, 5)
        );
        assert_eq!(at_one.all_matches[0].text, "hello");
    }
}
