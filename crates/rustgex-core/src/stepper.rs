//! Approximate NFA progress tracking for the interactive step marker.
//!
//! Debuggex highlights the regex positions for the NFA states that are active
//! after consuming `POSITION - START` characters of the test string. The
//! matching engines used here (`regress`, `fancy-regex`) do not expose their
//! internal state sets, so this module compiles the visualization AST into a
//! small Thompson-style NFA and reports the source position of the first
//! consuming state that is still active at a given step.
//!
//! It is a UI aid, not a matcher: anchors and lookarounds are approximated as
//! zero-width here, backreferences advance by one position, and a pattern that
//! exceeds the state budget falls back gracefully in the caller.

use std::collections::HashMap;

use fancy_regex::Regex;

use crate::parser::{Flags, GroupKind, LiteralGlyph, Node};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum LeafKey {
    Glyph(usize),
    Node(usize),
}

#[derive(Clone, Debug)]
enum ConsumeKind {
    Literal(String),
    Class(String),
    Any,
}

#[derive(Clone, Debug)]
enum Inst {
    Consume {
        kind: ConsumeKind,
        marker: usize,
        leaf: usize,
        next: usize,
    },
    Jump {
        next: usize,
    },
    Split {
        a: usize,
        b: usize,
    },
    Match,
}

#[derive(Clone, Copy, Debug)]
enum Patch {
    Next(usize),
    A(usize),
}

struct Frag {
    start: usize,
    outs: Vec<Patch>,
}

const MAX_STATES: usize = 4096;

struct Compiler {
    prog: Vec<Inst>,
    markers: HashMap<LeafKey, usize>,
    leaf_ids: HashMap<LeafKey, usize>,
    pattern_len: usize,
}

fn patch(prog: &mut [Inst], outs: &[Patch], target: usize) {
    for &out in outs {
        match out {
            Patch::Next(i) => match &mut prog[i] {
                Inst::Consume { next, .. } | Inst::Jump { next } => *next = target,
                Inst::Split { .. } | Inst::Match => {}
            },
            Patch::A(i) => {
                if let Inst::Split { a, .. } = &mut prog[i] {
                    *a = target;
                }
            }
        }
    }
}

impl Compiler {
    fn push(&mut self, inst: Inst) -> Result<usize, ()> {
        if self.prog.len() >= MAX_STATES {
            return Err(());
        }
        let index = self.prog.len();
        self.prog.push(inst);
        Ok(index)
    }

    fn jump(&mut self) -> Result<Frag, ()> {
        let index = self.push(Inst::Jump { next: usize::MAX })?;
        Ok(Frag {
            start: index,
            outs: vec![Patch::Next(index)],
        })
    }

    fn concat(&mut self, first: Frag, second: Frag) -> Frag {
        patch(&mut self.prog, &first.outs, second.start);
        Frag {
            start: first.start,
            outs: second.outs,
        }
    }

    fn join(&mut self, acc: Option<Frag>, part: Frag) -> Frag {
        match acc {
            Some(first) => self.concat(first, part),
            None => part,
        }
    }

    fn leaf_marker(&self, key: LeafKey) -> usize {
        self.markers.get(&key).copied().unwrap_or(self.pattern_len)
    }

    fn leaf_id(&self, key: LeafKey) -> usize {
        self.leaf_ids.get(&key).copied().unwrap_or(usize::MAX)
    }

    fn star(&mut self, body: &Node) -> Result<Frag, ()> {
        let body = self.compile(body)?;
        let split = self.push(Inst::Split {
            a: usize::MAX,
            b: body.start,
        })?;
        patch(&mut self.prog, &body.outs, split);
        Ok(Frag {
            start: split,
            outs: vec![Patch::A(split)],
        })
    }

    fn optional(&mut self, body: &Node) -> Result<Frag, ()> {
        let body = self.compile(body)?;
        let split = self.push(Inst::Split {
            a: usize::MAX,
            b: body.start,
        })?;
        let mut outs = vec![Patch::A(split)];
        outs.extend(body.outs);
        Ok(Frag { start: split, outs })
    }

    fn compile(&mut self, node: &Node) -> Result<Frag, ()> {
        match node {
            Node::Empty | Node::Flags(_) | Node::Comment(_) => self.jump(),
            Node::Anchor(_) | Node::Raw(_) => self.jump(),
            Node::Sequence(items) => {
                let mut acc: Option<Frag> = None;
                for item in items {
                    let part = self.compile(item)?;
                    acc = Some(self.join(acc, part));
                }
                match acc {
                    Some(frag) => Ok(frag),
                    None => self.jump(),
                }
            }
            Node::Alternation(branches) => {
                let mut acc: Option<Frag> = None;
                for branch in branches {
                    let part = self.compile(branch)?;
                    if let Some(first) = acc.take() {
                        let split = self.push(Inst::Split {
                            a: first.start,
                            b: part.start,
                        })?;
                        let mut outs = first.outs;
                        outs.extend(part.outs);
                        acc = Some(Frag { start: split, outs });
                    } else {
                        acc = Some(part);
                    }
                }
                match acc {
                    Some(frag) => Ok(frag),
                    None => self.jump(),
                }
            }
            Node::Literals(glyphs) => {
                let mut acc: Option<Frag> = None;
                for glyph in glyphs {
                    let key = LeafKey::Glyph(glyph as *const LiteralGlyph as usize);
                    let marker = self.leaf_marker(key);
                    let index = self.push(Inst::Consume {
                        kind: ConsumeKind::Literal(glyph.text.clone()),
                        marker,
                        leaf: self.leaf_id(key),
                        next: usize::MAX,
                    })?;
                    let part = Frag {
                        start: index,
                        outs: vec![Patch::Next(index)],
                    };
                    acc = Some(self.join(acc, part));
                }
                match acc {
                    Some(frag) => Ok(frag),
                    None => self.jump(),
                }
            }
            Node::CharClass { raw, .. } => {
                let key = LeafKey::Node(node as *const Node as usize);
                let marker = self.leaf_marker(key);
                let leaf = self.leaf_id(key);
                let index = self.push(Inst::Consume {
                    kind: ConsumeKind::Class(raw.clone()),
                    marker,
                    leaf,
                    next: usize::MAX,
                })?;
                Ok(Frag {
                    start: index,
                    outs: vec![Patch::Next(index)],
                })
            }
            Node::Dot => {
                let key = LeafKey::Node(node as *const Node as usize);
                let marker = self.leaf_marker(key);
                let leaf = self.leaf_id(key);
                let index = self.push(Inst::Consume {
                    kind: ConsumeKind::Any,
                    marker,
                    leaf,
                    next: usize::MAX,
                })?;
                Ok(Frag {
                    start: index,
                    outs: vec![Patch::Next(index)],
                })
            }
            Node::Backref(_) => {
                let key = LeafKey::Node(node as *const Node as usize);
                let marker = self.leaf_marker(key);
                let leaf = self.leaf_id(key);
                let index = self.push(Inst::Consume {
                    kind: ConsumeKind::Any,
                    marker,
                    leaf,
                    next: usize::MAX,
                })?;
                Ok(Frag {
                    start: index,
                    outs: vec![Patch::Next(index)],
                })
            }
            Node::Group { kind, body } => match kind {
                GroupKind::Lookahead { .. } | GroupKind::Lookbehind { .. } => self.jump(),
                _ => self.compile(body),
            },
            Node::Repeat { body, min, max, .. } => {
                if *max == Some(0) {
                    return self.jump();
                }
                let mut acc: Option<Frag> = None;
                let required = (*min).min(64);
                for _ in 0..required {
                    let part = self.compile(body)?;
                    acc = Some(self.join(acc, part));
                }
                if *min > 64 {
                    let extra = self.star(body)?;
                    acc = Some(self.join(acc, extra));
                } else {
                    match max {
                        None => {
                            let extra = self.star(body)?;
                            acc = Some(self.join(acc, extra));
                        }
                        Some(maximum) if *maximum > *min => {
                            let extra = *maximum - *min;
                            if extra > 64 {
                                let part = self.star(body)?;
                                acc = Some(self.join(acc, part));
                            } else {
                                for _ in 0..extra {
                                    let part = self.optional(body)?;
                                    acc = Some(self.join(acc, part));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                match acc {
                    Some(frag) => Ok(frag),
                    None => self.jump(),
                }
            }
        }
    }
}

fn collect_leaves(
    node: &Node,
    offsets: &[usize],
    next: &mut usize,
    pattern_len: usize,
    markers: &mut HashMap<LeafKey, usize>,
    leaf_ids: &mut HashMap<LeafKey, usize>,
) {
    let mut record = |key: LeafKey| {
        let leaf = *next;
        let offset = offsets.get(leaf).copied().unwrap_or(pattern_len);
        *next += 1;
        markers.insert(key, offset);
        leaf_ids.insert(key, leaf);
    };
    match node {
        Node::Literals(glyphs) => {
            for glyph in glyphs {
                record(LeafKey::Glyph(glyph as *const LiteralGlyph as usize));
            }
        }
        Node::CharClass { .. } | Node::Dot | Node::Anchor(_) | Node::Backref(_) | Node::Raw(_) => {
            record(LeafKey::Node(node as *const Node as usize));
        }
        Node::Sequence(items) | Node::Alternation(items) => {
            for item in items {
                collect_leaves(item, offsets, next, pattern_len, markers, leaf_ids);
            }
        }
        Node::Group { body, .. } | Node::Repeat { body, .. } => {
            collect_leaves(body, offsets, next, pattern_len, markers, leaf_ids);
        }
        Node::Empty | Node::Flags(_) | Node::Comment(_) => {}
    }
}

fn skip_quantifier(chars: &[char], mut p: usize) -> usize {
    if p >= chars.len() {
        return p;
    }
    let consumed = match chars[p] {
        '*' | '+' | '?' => {
            p += 1;
            true
        }
        '{' => {
            let mut q = p + 1;
            let mut digits = false;
            let mut valid = true;
            while q < chars.len() && chars[q] != '}' {
                match chars[q] {
                    '0'..='9' => {
                        digits = true;
                        q += 1;
                    }
                    ',' => q += 1,
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid && digits && q < chars.len() && chars[q] == '}' {
                p = q + 1;
                true
            } else {
                false
            }
        }
        _ => false,
    };
    if consumed && p < chars.len() && matches!(chars[p], '?' | '+') {
        p += 1;
    }
    p
}

/// Byte offsets of the consuming/anchor atoms in `pattern`, in source order.
/// The scanner deliberately counts the same leaves as `collect_leaves`: group
/// syntax, alternation bars and quantifiers do not produce offsets.
fn atom_offsets(pattern: &str, flags: Flags) -> Vec<usize> {
    let items: Vec<(usize, char)> = pattern.char_indices().collect();
    let chars: Vec<char> = items.iter().map(|item| item.1).collect();
    let mut offsets = Vec::new();
    let mut p = 0;
    while p < chars.len() {
        let byte = items[p].0;
        let ch = chars[p];
        if flags.ignore_whitespace && ch.is_whitespace() {
            p += 1;
            continue;
        }
        if flags.ignore_whitespace && ch == '#' {
            while p < chars.len() && chars[p] != '\n' {
                p += 1;
            }
            continue;
        }
        match ch {
            '(' => {
                if p + 1 >= chars.len() || chars[p + 1] != '?' {
                    p += 1;
                    continue;
                }
                if p + 2 >= chars.len() {
                    break;
                }
                match chars[p + 2] {
                    ':' | '=' | '!' | '>' => p += 3,
                    '<' if p + 3 < chars.len() && matches!(chars[p + 3], '=' | '!') => p += 4,
                    '<' | 'P' => {
                        let mut q = p + 2;
                        while q < chars.len() && chars[q] != '>' {
                            q += 1;
                        }
                        p = (q + 1).min(chars.len());
                    }
                    '#' => {
                        let mut q = p + 3;
                        while q < chars.len() && chars[q] != ')' {
                            q += 1;
                        }
                        p = (q + 1).min(chars.len());
                    }
                    _ => {
                        // Inline flags: (?imsx-imsx:...) or (?imsx-imsx)
                        let mut q = p + 2;
                        while q < chars.len() && !matches!(chars[q], ':' | ')') {
                            q += 1;
                        }
                        p = if q < chars.len() { q + 1 } else { chars.len() };
                    }
                }
            }
            ')' => {
                p += 1;
                p = skip_quantifier(&chars, p);
            }
            '|' => p += 1,
            '[' => {
                offsets.push(byte);
                p += 1;
                if p < chars.len() && chars[p] == '^' {
                    p += 1;
                }
                if p < chars.len() && chars[p] == ']' {
                    p += 1;
                }
                while p < chars.len() {
                    if chars[p] == '\\' {
                        p = (p + 2).min(chars.len());
                    } else if chars[p] == '[' && p + 1 < chars.len() && chars[p + 1] == ':' {
                        p += 2;
                        while p + 1 < chars.len() && !(chars[p] == ':' && chars[p + 1] == ']') {
                            p += 1;
                        }
                        p = (p + 2).min(chars.len());
                    } else if chars[p] == ']' {
                        p += 1;
                        break;
                    } else {
                        p += 1;
                    }
                }
                p = skip_quantifier(&chars, p);
            }
            '\\' => {
                offsets.push(byte);
                p += 1;
                if p < chars.len() {
                    let escaped = chars[p];
                    p += 1;
                    match escaped {
                        'p' | 'P' | 'x' if p < chars.len() && chars[p] == '{' => {
                            while p < chars.len() && chars[p] != '}' {
                                p += 1;
                            }
                            p = (p + 1).min(chars.len());
                        }
                        'x' => p = (p + 2).min(chars.len()),
                        'u' => {
                            if p < chars.len() && chars[p] == '{' {
                                while p < chars.len() && chars[p] != '}' {
                                    p += 1;
                                }
                                p = (p + 1).min(chars.len());
                            } else {
                                p = (p + 4).min(chars.len());
                            }
                        }
                        'c' => p = (p + 1).min(chars.len()),
                        'k' | 'g' if p < chars.len() && matches!(chars[p], '<' | '\'') => {
                            let close = if chars[p] == '<' { '>' } else { '\'' };
                            p += 1;
                            while p < chars.len() && chars[p] != close {
                                p += 1;
                            }
                            p = (p + 1).min(chars.len());
                        }
                        _ => {}
                    }
                }
                p = skip_quantifier(&chars, p);
            }
            '*' | '+' | '?' => {
                p += 1;
                if p < chars.len() && matches!(chars[p], '?' | '+') {
                    p += 1;
                }
            }
            _ => {
                offsets.push(byte);
                p += 1;
                p = skip_quantifier(&chars, p);
            }
        }
    }
    offsets
}

fn class_matches(raw: &str, ch: char, ignore_case: bool) -> bool {
    let pattern = if ignore_case {
        format!("(?i:{raw})")
    } else {
        raw.to_string()
    };
    let Ok(regex) = Regex::new(&pattern) else {
        // An exotic class may still be accepted by one of the engines. The
        // state marker is only visual, so keep progressing instead of
        // dropping the active state.
        return true;
    };
    regex.is_match(&ch.to_string()).unwrap_or(true)
}

fn closure(prog: &[Inst], seeds: Vec<usize>) -> Vec<bool> {
    let mut seen = vec![false; prog.len()];
    let mut stack = seeds;
    while let Some(index) = stack.pop() {
        if index >= prog.len() || seen[index] {
            continue;
        }
        seen[index] = true;
        if let Inst::Jump { next } = &prog[index] {
            stack.push(*next);
        }
        if let Inst::Split { a, b } = &prog[index] {
            stack.push(*a);
            stack.push(*b);
        }
    }
    seen
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternStep {
    /// Byte offset of the first active consuming state, or `pattern.len()`
    /// when only the accepting state is active. `None` means the partial path
    /// failed or the step is out of range.
    pub offset: Option<usize>,
    /// Byte offsets of every active consuming-state marker, plus
    /// `pattern.len()` when the accepting state is active. Sorted and
    /// deduplicated, so overlapping NFA paths show all their markers at once.
    pub markers: Vec<usize>,
    /// Ordinals of all active source leaves, in AST traversal order. These
    /// line up with `diagram`'s source-order atom hits.
    pub atoms: Vec<usize>,
    pub accept: bool,
}

/// Compute the active NFA states after consuming `step - start_at` characters
/// of `text` from `start_at`, in both source-offset form and atom-index form.
pub fn pattern_step(
    pattern: &str,
    ast: &Node,
    text: &str,
    start_at: usize,
    step: usize,
    flags: Flags,
) -> PatternStep {
    let text_chars: Vec<char> = text.chars().collect();
    if step < start_at || step > text_chars.len() || start_at > text_chars.len() {
        return PatternStep::default();
    }
    let offsets = atom_offsets(pattern, flags);
    let mut markers = HashMap::new();
    let mut leaf_ids = HashMap::new();
    let mut next_leaf = 0;
    collect_leaves(
        ast,
        &offsets,
        &mut next_leaf,
        pattern.len(),
        &mut markers,
        &mut leaf_ids,
    );

    let mut compiler = Compiler {
        prog: Vec::new(),
        markers,
        leaf_ids,
        pattern_len: pattern.len(),
    };
    let Ok(fragment) = compiler.compile(ast) else {
        return PatternStep::default();
    };
    let Ok(accept) = compiler.push(Inst::Match) else {
        return PatternStep::default();
    };
    patch(&mut compiler.prog, &fragment.outs, accept);
    let start = fragment.start;

    let mut active = closure(&compiler.prog, vec![start]);
    for &ch in &text_chars[start_at..step] {
        let mut next = Vec::new();
        for (index, on) in active.iter().enumerate() {
            if !*on {
                continue;
            }
            if let Inst::Consume {
                kind, next: target, ..
            } = &compiler.prog[index]
            {
                let matched = match kind {
                    ConsumeKind::Literal(literal) => {
                        literal.chars().next().is_some_and(|expected| {
                            if flags.ignore_case {
                                expected.to_lowercase().eq(ch.to_lowercase())
                            } else {
                                expected == ch
                            }
                        })
                    }
                    ConsumeKind::Class(raw) => class_matches(raw, ch, flags.ignore_case),
                    ConsumeKind::Any => flags.dotall || !matches!(ch, '\n' | '\r'),
                };
                if matched {
                    next.push(*target);
                }
            }
        }
        if next.is_empty() {
            return PatternStep::default();
        }
        active = closure(&compiler.prog, next);
    }

    let mut result = PatternStep::default();
    for (index, on) in active.iter().enumerate() {
        if !*on {
            continue;
        }
        if let Inst::Consume { marker, leaf, .. } = &compiler.prog[index] {
            if result.offset.is_none() {
                result.offset = Some(*marker);
            }
            result.markers.push(*marker);
            if *leaf != usize::MAX {
                result.atoms.push(*leaf);
            }
        }
    }
    result.atoms.sort_unstable();
    result.atoms.dedup();
    if let Inst::Match = compiler.prog[accept]
        && active[accept]
    {
        result.accept = true;
        if result.offset.is_none() {
            result.offset = Some(pattern.len());
        }
        result.markers.push(pattern.len());
    }
    result.markers.sort_unstable();
    result.markers.dedup();
    result
}

/// Byte offset into `pattern` that best represents the active NFA state after
/// consuming `step - start_at` characters of `text` from `start_at`.
///
/// Returns `None` when `step` is before `start_at`, beyond the text, or when
/// the constructed NFA has no active consuming/accepting state (a failed
/// partial path). Callers can keep their previous visual marker in that case.
pub fn pattern_step_offset(
    pattern: &str,
    ast: &Node,
    text: &str,
    start_at: usize,
    step: usize,
    flags: Flags,
) -> Option<usize> {
    pattern_step(pattern, ast, text, start_at, step, flags).offset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;

    fn walk(pattern: &str, text: &str, start: usize, max: usize) -> Vec<Option<usize>> {
        let flags = Flags::default();
        let ast = parse(pattern, flags).unwrap();
        (start..=max)
            .map(|step| pattern_step_offset(pattern, &ast, text, start, step, flags))
            .collect()
    }

    #[test]
    fn follows_literal_and_brace_repeat_positions() {
        assert_eq!(
            walk("hel{2}o", "hello", 0, 5),
            vec![Some(0), Some(1), Some(2), Some(2), Some(6), Some(7)]
        );
    }

    #[test]
    fn positions_are_relative_to_start() {
        assert_eq!(
            walk("hel{2}o", "xhello", 1, 6),
            vec![Some(0), Some(1), Some(2), Some(2), Some(6), Some(7)]
        );
        // Starting at 1 in `hello` means the engine sees `ello`, which no
        // longer follows the pattern's `h`, so the visual state dies.
        assert_eq!(
            walk("hel{2}o", "hello", 1, 5),
            vec![Some(0), None, None, None, None]
        );
        assert!(
            pattern_step_offset(
                "hel{2}o",
                &parse("hel{2}o", Flags::default()).unwrap(),
                "hello",
                2,
                1,
                Flags::default()
            )
            .is_none()
        );
    }

    #[test]
    fn follows_groups_alternation_and_classes() {
        assert_eq!(
            walk("(cat|dog)", "dog", 0, 3),
            vec![Some(1), Some(6), Some(7), Some(9)]
        );
        assert_eq!(
            walk("[a-z]+@", "ab@", 0, 3),
            vec![Some(0), Some(0), Some(0), Some(7)]
        );
    }

    #[test]
    fn reports_active_atoms_and_accept_state_for_diagram_highlight() {
        let flags = Flags::default();
        let ast = parse("hel{2}o", flags).unwrap();
        let at = |step| pattern_step("hel{2}o", &ast, "hello", 0, step, flags);
        assert_eq!(at(0).atoms, vec![0]);
        assert_eq!(at(1).atoms, vec![1]);
        assert_eq!(at(2).atoms, vec![2]);
        assert_eq!(at(3).atoms, vec![2]);
        assert_eq!(at(4).atoms, vec![3]);
        assert!(!at(4).accept);
        let done = at(5);
        assert!(done.atoms.is_empty());
        assert!(done.accept);
        assert_eq!(done.offset, Some(7));

        let class_ast = parse("[a-z]+@", flags).unwrap();
        let after_a = pattern_step("[a-z]+@", &class_ast, "ab@", 0, 1, flags);
        assert_eq!(after_a.atoms, vec![0, 1]);
        assert!(!after_a.accept);
        let after_at = pattern_step("[a-z]+@", &class_ast, "ab@", 0, 3, flags);
        assert!(after_at.atoms.is_empty());
        assert!(after_at.accept);

        let star_ast = parse("a*", flags).unwrap();
        let empty_match = pattern_step("a*", &star_ast, "a", 0, 0, flags);
        assert_eq!(empty_match.atoms, vec![0]);
        assert!(empty_match.accept);
    }

    #[test]
    fn reports_every_marker_when_several_nfa_paths_are_active() {
        let flags = Flags::default();
        let pattern = r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}";
        let text = "Contact: hello.rust@example.com for support.";
        let ast = parse(pattern, flags).unwrap();
        // START at `hello...`, POSITION just after `.com`: the domain class
        // can still consume the dot as one branch, while another branch has
        // finished the TLD (accept) and can keep consuming letters.
        let state = pattern_step(pattern, &ast, text, 9, 31, flags);
        let domain = pattern.find("[a-zA-Z0-9.-]").unwrap();
        let dot = pattern.find(r"\.").unwrap();
        let tld = pattern.find("[a-zA-Z]{2,}").unwrap();
        assert_eq!(state.markers, vec![domain, dot, tld, pattern.len()]);
        assert_eq!(state.atoms.len(), 3);
        assert!(state.accept);

        // A plain `hel{2}o` walk has a single marker at each step, including
        // the accept marker at the end.
        let hel = parse("hel{2}o", flags).unwrap();
        for (step, expected) in [(0, 0), (1, 1), (2, 2), (3, 2), (4, 6), (5, 7)] {
            let state = pattern_step("hel{2}o", &hel, "hello", 0, step, flags);
            assert_eq!(state.markers, vec![expected], "step {step}");
        }
        let dead = pattern_step("hel{2}o", &hel, "hello", 1, 2, flags);
        assert!(dead.markers.is_empty());
        assert!(dead.atoms.is_empty());
        assert!(!dead.accept);
    }
}
