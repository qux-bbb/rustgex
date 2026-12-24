use crate::language::Language;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flavor {
    JavaScript,
    Python,
    Pcre,
}

impl Flavor {
    pub const ALL: [Flavor; 3] = [Flavor::JavaScript, Flavor::Python, Flavor::Pcre];

    pub fn name(self) -> &'static str {
        match self {
            Flavor::JavaScript => "JavaScript",
            Flavor::Python => "Python",
            Flavor::Pcre => "PCRE",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Flavor::JavaScript => "javascript",
            Flavor::Python => "python",
            Flavor::Pcre => "pcre",
        }
    }

    pub fn flags(self) -> &'static [FlagDef] {
        match self {
            Flavor::JavaScript => &[
                FlagDef {
                    ch: 'i',
                    token: "ignore_case",
                    hint: "Ignore case",
                },
                FlagDef {
                    ch: 'm',
                    token: "multiline",
                    hint: "^ and $ match lines",
                },
                FlagDef {
                    ch: 's',
                    token: "dotall",
                    hint: ". matches newline",
                },
            ],
            Flavor::Python => &[
                FlagDef {
                    ch: 'i',
                    token: "ignore_case",
                    hint: "Ignore case",
                },
                FlagDef {
                    ch: 'm',
                    token: "multiline",
                    hint: "^ and $ match lines",
                },
                FlagDef {
                    ch: 's',
                    token: "dotall",
                    hint: ". matches newline",
                },
                FlagDef {
                    ch: 'x',
                    token: "ignore_whitespace",
                    hint: "Ignore whitespace and comments",
                },
            ],
            Flavor::Pcre => &[
                FlagDef {
                    ch: 'i',
                    token: "ignore_case",
                    hint: "Ignore case",
                },
                FlagDef {
                    ch: 'm',
                    token: "multiline",
                    hint: "^ and $ match lines",
                },
                FlagDef {
                    ch: 's',
                    token: "dotall",
                    hint: ". matches newline",
                },
                FlagDef {
                    ch: 'x',
                    token: "ignore_whitespace",
                    hint: "Ignore whitespace and comments",
                },
            ],
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FlagDef {
    pub ch: char,
    pub token: &'static str,
    pub hint: &'static str,
}

impl FlagDef {
    pub fn localized_hint(&self, language: Language) -> &'static str {
        language.text(
            self.hint,
            match self.token {
                "ignore_case" => "忽略大小写",
                "multiline" => "^ 和 $ 匹配每一行",
                "dotall" => ". 可以匹配换行符",
                "ignore_whitespace" => "忽略空白与 # 注释",
                _ => self.hint,
            },
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flags {
    pub ignore_case: bool,
    pub multiline: bool,
    pub dotall: bool,
    pub ignore_whitespace: bool,
}

impl Flags {
    pub fn enabled_chars(self, flavor: Flavor) -> Vec<char> {
        let mut out = Vec::new();
        for def in flavor.flags() {
            let on = match def.token {
                "ignore_case" => self.ignore_case,
                "multiline" => self.multiline,
                "dotall" => self.dotall,
                "ignore_whitespace" => self.ignore_whitespace,
                _ => false,
            };
            if on {
                out.push(def.ch);
            }
        }
        out
    }

    pub fn set(&mut self, token: &str, value: bool) {
        match token {
            "ignore_case" => self.ignore_case = value,
            "multiline" => self.multiline = value,
            "dotall" => self.dotall = value,
            "ignore_whitespace" => self.ignore_whitespace = value,
            _ => {}
        }
    }

    pub fn is_set(&self, token: &str) -> bool {
        match token {
            "ignore_case" => self.ignore_case,
            "multiline" => self.multiline,
            "dotall" => self.dotall,
            "ignore_whitespace" => self.ignore_whitespace,
            _ => false,
        }
    }

    /// Apply inline flag letters (`i`, `m`, `s`, `x`) to this flag set.
    pub fn apply_letters(&mut self, letters: &str, value: bool) {
        for ch in letters.chars() {
            match ch {
                'i' => self.ignore_case = value,
                'm' => self.multiline = value,
                's' => self.dotall = value,
                'x' => self.ignore_whitespace = value,
                _ => {}
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub message: String,
    pub char_pos: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (at character {})", self.message, self.char_pos + 1)
    }
}

impl std::error::Error for ParseError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AnchorKind {
    Start,
    End,
    WordBoundary,
    NonWordBoundary,
    StartOfInput,
    EndOfInput,
    EndOfInputBeforeNewline,
    StartOfMatch,
}

impl AnchorKind {
    pub fn label(&self) -> &'static str {
        match self {
            AnchorKind::Start => "start",
            AnchorKind::End => "end",
            AnchorKind::WordBoundary => "word boundary",
            AnchorKind::NonWordBoundary => "not a boundary",
            AnchorKind::StartOfInput => "start of input",
            AnchorKind::EndOfInput => "end of input",
            AnchorKind::EndOfInputBeforeNewline => "end of input",
            AnchorKind::StartOfMatch => "start of match",
        }
    }

    pub fn localized_label(&self, language: Language) -> &'static str {
        language.text(
            self.label(),
            match self {
                AnchorKind::Start => "起点",
                AnchorKind::End => "终点",
                AnchorKind::WordBoundary => "词边界",
                AnchorKind::NonWordBoundary => "非词边界",
                AnchorKind::StartOfInput => "输入起点",
                AnchorKind::EndOfInput => "输入终点",
                AnchorKind::EndOfInputBeforeNewline => "输入终点",
                AnchorKind::StartOfMatch => "匹配起点",
            },
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupKind {
    Capturing { index: usize, name: Option<String> },
    NonCapturing,
    Lookahead { positive: bool },
    Lookbehind { positive: bool },
    Atomic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiteralGlyph {
    /// The actual text matched by this atom.
    pub text: String,
    /// What appears in the diagram (spaces are shown as `_`).
    pub display: String,
    pub escaped: bool,
    pub muted: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlagDelta {
    pub raw: String,
    pub enabled: Vec<char>,
    pub disabled: Vec<char>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Empty,
    Sequence(Vec<Node>),
    Alternation(Vec<Node>),
    Literals(Vec<LiteralGlyph>),
    CharClass {
        raw: String,
        label: String,
        negated: bool,
    },
    Dot,
    Anchor(AnchorKind),
    Group {
        kind: GroupKind,
        body: Box<Node>,
    },
    Repeat {
        body: Box<Node>,
        min: u32,
        max: Option<u32>,
        lazy: bool,
        possessive: bool,
        raw: String,
    },
    Backref(String),
    Flags(FlagDelta),
    Comment(String),
    Raw(String),
}

/// Parse a pattern into a visualization-friendly AST. The engine crates remain
/// the source of truth for acceptance; unknown valid constructs become `Raw`.
pub fn parse(pattern: &str, flags: Flags) -> Result<Node, ParseError> {
    let mut parser = Parser {
        chars: pattern.chars().collect(),
        pos: 0,
        active_x: flags.ignore_whitespace,
        next_group: 1,
    };
    let node = parser.parse_alternation(false)?;
    parser.skip_ignored();
    if let Some(ch) = parser.peek() {
        return Err(parser.error(format!("unexpected character '{ch}'")));
    }
    Ok(node)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    active_x: bool,
    next_group: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError {
            message: message.into(),
            char_pos: self.pos,
        }
    }

    fn skip_ignored(&mut self) {
        if !self.active_x {
            return;
        }
        loop {
            match self.peek() {
                Some(ch) if ch.is_whitespace() => {
                    self.pos += 1;
                }
                Some('#') => {
                    while let Some(ch) = self.peek() {
                        if ch == '\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                _ => break,
            }
        }
    }

    fn parse_alternation(&mut self, in_group: bool) -> Result<Node, ParseError> {
        let mut branches = vec![self.parse_sequence(in_group)?];
        loop {
            self.skip_ignored();
            if self.peek() == Some('|') {
                self.pos += 1;
                branches.push(self.parse_sequence(in_group)?);
            } else {
                break;
            }
        }
        if branches.len() == 1 {
            Ok(branches.pop().unwrap())
        } else {
            Ok(Node::Alternation(branches))
        }
    }

    fn parse_sequence(&mut self, in_group: bool) -> Result<Node, ParseError> {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            self.skip_ignored();
            match self.peek() {
                None => break,
                Some('|') => break,
                Some(')') if in_group => break,
                Some(')') => return Err(self.error("unmatched closing parenthesis")),
                _ => {}
            }
            let atom = self.parse_atom()?;
            let node = self.parse_quantifier(atom)?;
            push_node(&mut nodes, node);
        }
        Ok(if nodes.is_empty() {
            Node::Empty
        } else if nodes.len() == 1 {
            nodes.pop().unwrap()
        } else {
            Node::Sequence(nodes)
        })
    }

    fn parse_atom(&mut self) -> Result<Node, ParseError> {
        let start = self.pos;
        let ch = self
            .peek()
            .ok_or_else(|| self.error("unexpected end of pattern"))?;
        match ch {
            '(' => self.parse_group(),
            '[' => self.parse_char_class(),
            '.' => {
                self.pos += 1;
                Ok(Node::Dot)
            }
            '^' => {
                self.pos += 1;
                Ok(Node::Anchor(AnchorKind::Start))
            }
            '$' => {
                self.pos += 1;
                Ok(Node::Anchor(AnchorKind::End))
            }
            '\\' => self.parse_escape(false),
            '*' | '+' | '?' => Err(self.error("nothing to repeat")),
            _ => {
                self.pos += 1;
                Ok(Node::Literals(vec![literal_glyph(ch, false, Some(ch))]))
            }
        }
        .map_err(|mut err: ParseError| {
            if err.char_pos == self.pos && self.pos == start {
                err.char_pos = start;
            }
            err
        })
    }

    fn parse_group(&mut self) -> Result<Node, ParseError> {
        let open_pos = self.pos;
        self.pos += 1; // (
        let old_x = self.active_x;
        let mut kind = GroupKind::NonCapturing;
        let mut body: Option<Node> = None;

        if self.peek() == Some('?') {
            self.pos += 1;
            match self.peek() {
                Some(':') => {
                    self.pos += 1;
                }
                Some('=') => {
                    self.pos += 1;
                    kind = GroupKind::Lookahead { positive: true };
                }
                Some('!') => {
                    self.pos += 1;
                    kind = GroupKind::Lookahead { positive: false };
                }
                Some('>') => {
                    self.pos += 1;
                    kind = GroupKind::Atomic;
                }
                Some('#') => {
                    self.pos += 1;
                    let mut comment = String::new();
                    while let Some(c) = self.bump() {
                        if c == ')' {
                            return Ok(Node::Comment(comment));
                        }
                        comment.push(c);
                    }
                    self.active_x = old_x;
                    return Err(self.error("unclosed comment group"));
                }
                Some('<') => {
                    self.pos += 1;
                    match self.peek() {
                        Some('=') => {
                            self.pos += 1;
                            kind = GroupKind::Lookbehind { positive: true };
                        }
                        Some('!') => {
                            self.pos += 1;
                            kind = GroupKind::Lookbehind { positive: false };
                        }
                        _ => {
                            let name = self.read_until('>', "named group")?;
                            let index = self.next_group;
                            self.next_group += 1;
                            kind = GroupKind::Capturing {
                                index,
                                name: Some(name),
                            };
                        }
                    }
                }
                Some('\'') => {
                    self.pos += 1;
                    let name = self.read_until('\'', "named group")?;
                    let index = self.next_group;
                    self.next_group += 1;
                    kind = GroupKind::Capturing {
                        index,
                        name: Some(name),
                    };
                }
                Some('P') => {
                    self.pos += 1;
                    match self.peek() {
                        Some('<') => {
                            self.pos += 1;
                            let name = self.read_until('>', "named group")?;
                            let index = self.next_group;
                            self.next_group += 1;
                            kind = GroupKind::Capturing {
                                index,
                                name: Some(name),
                            };
                        }
                        Some('=') => {
                            self.pos += 1;
                            let name = self.read_until(')', "named backreference")?;
                            return Ok(Node::Backref(format!("(?P={name})")));
                        }
                        _ => {
                            return Err(self.error("invalid (?P group"));
                        }
                    }
                }
                Some(c) if c.is_ascii_alphabetic() || c == '-' => {
                    let raw = self.read_flag_spec();
                    let (letters, disabled) = split_flag_spec(&raw);
                    match self.peek() {
                        Some(')') => {
                            self.pos += 1;
                            self.apply_flag_letters(&letters, true);
                            self.apply_flag_letters(&disabled, false);
                            return Ok(Node::Flags(FlagDelta {
                                raw,
                                enabled: letters,
                                disabled,
                            }));
                        }
                        Some(':') => {
                            self.pos += 1;
                            self.apply_flag_letters(&letters, true);
                            self.apply_flag_letters(&disabled, false);
                        }
                        _ => return Err(self.error("invalid inline flag group")),
                    }
                }
                Some(_) => {
                    // Conditionals, recursion and other advanced constructs:
                    // keep the complete raw group and let the real engine judge it.
                    self.pos = open_pos + 1;
                    let raw = self.consume_balanced(open_pos)?;
                    self.active_x = old_x;
                    return Ok(Node::Raw(raw));
                }
                None => return Err(self.error("unclosed group")),
            }
        } else {
            let index = self.next_group;
            self.next_group += 1;
            kind = GroupKind::Capturing { index, name: None };
        }

        let inner = self.parse_alternation(true)?;
        self.skip_ignored();
        if self.peek() != Some(')') {
            self.active_x = old_x;
            return Err(self.error("unclosed group: expected ')'"));
        }
        self.pos += 1;
        self.active_x = old_x;
        if body.is_none() {
            body = Some(inner);
        }
        Ok(Node::Group {
            kind,
            body: Box::new(body.unwrap()),
        })
    }

    fn read_flag_spec(&mut self) -> String {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() || c == '-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        self.chars[start..self.pos].iter().collect()
    }

    fn apply_flag_letters(&mut self, letters: &[char], value: bool) {
        for ch in letters {
            if *ch == 'x' {
                self.active_x = value;
            }
        }
    }

    fn read_until(&mut self, end: char, what: &str) -> Result<String, ParseError> {
        let mut name = String::new();
        while let Some(c) = self.bump() {
            if c == end {
                return Ok(name);
            }
            name.push(c);
        }
        Err(self.error(format!("unclosed {what}")))
    }

    fn consume_balanced(&mut self, open_pos: usize) -> Result<String, ParseError> {
        let mut depth = 1usize;
        let mut in_class = false;
        let mut escaped = false;
        while let Some(c) = self.peek() {
            self.pos += 1;
            if escaped {
                escaped = false;
                continue;
            }
            match c {
                '\\' => escaped = true,
                '[' if !in_class => in_class = true,
                ']' if in_class => in_class = false,
                '(' if !in_class => depth += 1,
                ')' if !in_class => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Ok(self.chars[open_pos..self.pos].iter().collect());
                    }
                }
                _ => {}
            }
        }
        Err(ParseError {
            message: "unclosed group".to_string(),
            char_pos: open_pos,
        })
    }

    fn parse_char_class(&mut self) -> Result<Node, ParseError> {
        let open_pos = self.pos;
        self.pos += 1; // [
        let mut negated = false;
        if self.peek() == Some('^') {
            negated = true;
            self.pos += 1;
        }
        let content_start = self.pos;
        let mut first = true;
        loop {
            let Some(c) = self.peek() else {
                return Err(ParseError {
                    message: "unclosed character class".to_string(),
                    char_pos: open_pos,
                });
            };
            if c == ']' && !first {
                let content: String = self.chars[content_start..self.pos].iter().collect();
                self.pos += 1;
                let raw: String = self.chars[open_pos..self.pos].iter().collect();
                let trimmed = content.trim();
                let label = if trimmed == "\\d" || trimmed == "0-9" {
                    if negated { "not a digit" } else { "a digit" }
                } else if trimmed == "\\w" || trimmed == "a-zA-Z0-9_" {
                    if negated {
                        "not a word char"
                    } else {
                        "word character"
                    }
                } else if trimmed == "\\s" {
                    if negated {
                        "not whitespace"
                    } else {
                        "whitespace"
                    }
                } else if negated {
                    "Not one of"
                } else {
                    "One of"
                };
                return Ok(Node::CharClass {
                    raw,
                    label: label.to_string(),
                    negated,
                });
            }
            first = false;
            if c == '\\' {
                self.pos += 1;
                if self.peek().is_some() {
                    self.pos += 1;
                }
            } else if c == '[' && self.peek_at(1) == Some(':') {
                // POSIX class such as [:alpha:]; skip through :].
                self.pos += 2;
                while let Some(p) = self.peek() {
                    self.pos += 1;
                    if p == ':' && self.peek() == Some(']') {
                        self.pos += 1;
                        break;
                    }
                }
            } else {
                self.pos += 1;
            }
        }
    }

    fn parse_escape(&mut self, in_class: bool) -> Result<Node, ParseError> {
        let start = self.pos;
        self.pos += 1; // backslash
        let Some(ch) = self.bump() else {
            return Err(ParseError {
                message: "pattern ends with a trailing backslash".to_string(),
                char_pos: start,
            });
        };
        let raw = |p: &Self| -> String { p.chars[start..p.pos].iter().collect() };
        let node = match ch {
            'd' | 'D' | 'w' | 'W' | 's' | 'S' => {
                let raw = raw(self);
                let label = match ch {
                    'd' => "digit",
                    'D' => "non-digit",
                    'w' => "word char",
                    'W' => "non-word char",
                    's' => "whitespace",
                    _ => "non-whitespace",
                };
                Node::CharClass {
                    raw,
                    label: label.to_string(),
                    negated: ch.is_ascii_uppercase(),
                }
            }
            'p' | 'P' => {
                if self.peek() == Some('{') {
                    self.pos += 1;
                    while let Some(c) = self.bump() {
                        if c == '}' {
                            break;
                        }
                    }
                } else {
                    self.pos += usize::from(self.peek().is_some());
                }
                Node::CharClass {
                    raw: raw(self),
                    label: "Unicode property".to_string(),
                    negated: ch == 'P',
                }
            }
            'b' if in_class => Node::Literals(vec![LiteralGlyph {
                text: "\u{8}".to_string(),
                display: "\\b".to_string(),
                escaped: true,
                muted: false,
            }]),
            'b' if !in_class => Node::Anchor(AnchorKind::WordBoundary),
            'B' if !in_class => Node::Anchor(AnchorKind::NonWordBoundary),
            'A' if !in_class => Node::Anchor(AnchorKind::StartOfInput),
            'z' if !in_class => Node::Anchor(AnchorKind::EndOfInput),
            'Z' if !in_class => Node::Anchor(AnchorKind::EndOfInputBeforeNewline),
            'G' if !in_class => Node::Anchor(AnchorKind::StartOfMatch),
            '1'..='9' if !in_class => {
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.pos += 1;
                }
                Node::Backref(raw(self))
            }
            'k' if !in_class && matches!(self.peek(), Some('<') | Some('\'')) => {
                let end = if self.peek() == Some('<') { '>' } else { '\'' };
                self.pos += 1;
                while let Some(c) = self.bump() {
                    if c == end {
                        break;
                    }
                }
                Node::Backref(raw(self))
            }
            'g' if !in_class => {
                if matches!(self.peek(), Some('{') | Some('<')) {
                    let end = if self.peek() == Some('{') { '}' } else { '>' };
                    self.pos += 1;
                    while let Some(c) = self.bump() {
                        if c == end {
                            break;
                        }
                    }
                    Node::Backref(raw(self))
                } else {
                    while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '-') {
                        self.pos += 1;
                    }
                    Node::Backref(raw(self))
                }
            }
            'Q' if !in_class => {
                let mut glyphs = Vec::new();
                while let Some(c) = self.bump() {
                    if c == '\\' && self.peek() == Some('E') {
                        self.pos += 1;
                        break;
                    }
                    glyphs.push(literal_glyph(c, true, None));
                }
                if glyphs.is_empty() {
                    Node::Empty
                } else {
                    Node::Literals(glyphs)
                }
            }
            'x' | 'u' => {
                let code = if self.peek() == Some('{') {
                    self.pos += 1;
                    let hs = self.read_until('}', "hex escape").unwrap_or_default();
                    u32::from_str_radix(&hs, 16).ok()
                } else {
                    let want = if ch == 'x' { 2 } else { 4 };
                    let mut hs = String::new();
                    for _ in 0..want {
                        if self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                            hs.push(self.bump().unwrap());
                        }
                    }
                    u32::from_str_radix(&hs, 16).ok()
                };
                if let Some(c) = code.and_then(char::from_u32) {
                    Node::Literals(vec![literal_glyph(c, true, None)])
                } else {
                    Node::Raw(raw(self))
                }
            }
            'c' if !in_class => {
                if let Some(c) = self.bump() {
                    let code = (c as u32) & 0x1f;
                    Node::Literals(vec![LiteralGlyph {
                        text: char::from_u32(code).unwrap_or('\u{fffd}').to_string(),
                        display: raw(self),
                        escaped: true,
                        muted: false,
                    }])
                } else {
                    Node::Raw(raw(self))
                }
            }
            '0'..='7' => {
                // Octal escape; only meaningful inside classes in many flavors,
                // but keeping the raw spelling makes the diagram truthful.
                let mut count = 0;
                while count < 2 && self.peek().is_some_and(|c| ('0'..='7').contains(&c)) {
                    self.pos += 1;
                    count += 1;
                }
                let r = raw(self);
                let decoded = u32::from_str_radix(r.trim_start_matches('\\'), 8)
                    .ok()
                    .and_then(char::from_u32);
                Node::Literals(vec![LiteralGlyph {
                    text: decoded.unwrap_or('\u{fffd}').to_string(),
                    display: r,
                    escaped: true,
                    muted: false,
                }])
            }
            'n' | 'r' | 't' | 'f' | 'a' | 'e' | 'v' => {
                let matched = match ch {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'f' => '\u{c}',
                    'a' => '\u{7}',
                    'e' => '\u{1b}',
                    _ => '\u{b}',
                };
                Node::Literals(vec![LiteralGlyph {
                    text: matched.to_string(),
                    display: raw(self),
                    escaped: true,
                    muted: false,
                }])
            }
            c if c.is_ascii_alphabetic() => {
                // PCRE/Python shorthand such as \h, \R, \K, \N, \X, ...
                Node::Raw(raw(self))
            }
            c => Node::Literals(vec![literal_glyph(c, true, Some(c))]),
        };
        Ok(node)
    }

    fn parse_quantifier(&mut self, atom: Node) -> Result<Node, ParseError> {
        let start = self.pos;
        let (min, max, brace) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0u32, None, false)
            }
            Some('+') => {
                self.pos += 1;
                (1u32, None, false)
            }
            Some('?') => {
                self.pos += 1;
                (0u32, Some(1u32), false)
            }
            Some('{') => match self.try_brace_quantifier() {
                Some((min, max)) => (min, max, true),
                None => return Ok(atom),
            },
            _ => return Ok(atom),
        };
        let mut lazy = false;
        let mut possessive = false;
        match self.peek() {
            Some('?') => {
                lazy = true;
                self.pos += 1;
            }
            Some('+') => {
                possessive = true;
                self.pos += 1;
            }
            _ => {}
        }
        let raw: String = self.chars[start..self.pos].iter().collect();
        if matches!(atom, Node::Empty) {
            return Err(ParseError {
                message: "nothing to repeat".to_string(),
                char_pos: start,
            });
        }
        if !brace && min == 1 && max == Some(1) && !lazy && !possessive {
            return Ok(atom);
        }
        if let Some(mx) = max
            && mx < min
        {
            return Err(ParseError {
                message: "numbers out of order in {} quantifier".to_string(),
                char_pos: start,
            });
        }
        Ok(Node::Repeat {
            body: Box::new(atom),
            min,
            max,
            lazy,
            possessive,
            raw,
        })
    }

    fn try_brace_quantifier(&mut self) -> Option<(u32, Option<u32>)> {
        let save = self.pos;
        self.pos += 1; // {
        let start_digits = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        if self.pos == start_digits {
            self.pos = save;
            return None;
        }
        let min: u32 = self.chars[start_digits..self.pos]
            .iter()
            .collect::<String>()
            .parse()
            .unwrap_or(u32::MAX);
        let max = match self.peek() {
            Some('}') => {
                self.pos += 1;
                Some(min)
            }
            Some(',') => {
                self.pos += 1;
                let max_start = self.pos;
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    self.pos += 1;
                }
                if self.peek() != Some('}') {
                    self.pos = save;
                    return None;
                }
                let max = if self.pos == max_start {
                    None
                } else {
                    Some(
                        self.chars[max_start..self.pos]
                            .iter()
                            .collect::<String>()
                            .parse()
                            .unwrap_or(u32::MAX),
                    )
                };
                self.pos += 1;
                max
            }
            _ => {
                self.pos = save;
                return None;
            }
        };
        Some((min, max))
    }
}

fn split_flag_spec(raw: &str) -> (Vec<char>, Vec<char>) {
    let mut enabled = Vec::new();
    let mut disabled = Vec::new();
    let mut off = false;
    for c in raw.chars() {
        if c == '-' {
            off = true;
        } else if c.is_ascii_alphabetic() {
            if off {
                disabled.push(c)
            } else {
                enabled.push(c)
            }
        }
    }
    (enabled, disabled)
}

fn literal_glyph(ch: char, escaped: bool, raw: Option<char>) -> LiteralGlyph {
    let display = match ch {
        ' ' | '\u{00a0}' | '\t' => "_".to_string(),
        c if c.is_control() => format!("\\u{{{:x}}}", c as u32),
        c => raw.unwrap_or(c).to_string(),
    };
    LiteralGlyph {
        text: ch.to_string(),
        display,
        escaped,
        muted: matches!(ch, ' ' | '\u{00a0}' | '\t'),
    }
}

fn push_node(nodes: &mut Vec<Node>, node: Node) {
    match node {
        Node::Empty => {}
        Node::Literals(glyphs) => {
            if let Some(Node::Literals(existing)) = nodes.last_mut() {
                existing.extend(glyphs);
            } else {
                nodes.push(Node::Literals(glyphs));
            }
        }
        Node::Sequence(children) => {
            for child in children {
                push_node(nodes, child);
            }
        }
        other => nodes.push(other),
    }
}

/// Translate a character-class caption produced by the parser while leaving
/// user-supplied syntax untouched.
pub fn localize_class_label(label: &str, language: Language) -> String {
    if !language.is_chinese() {
        return label.to_string();
    }
    let translated = match label {
        "digit" | "a digit" => "一个数字",
        "non-digit" | "not a digit" => "非数字",
        "word char" | "word character" => "单词字符",
        "non-word char" | "not a word char" => "非单词字符",
        "whitespace" => "空白字符",
        "non-whitespace" | "not whitespace" => "非空白字符",
        "Unicode property" => "Unicode 属性",
        "One of" => "任选其一",
        "Not one of" => "排除其一",
        _ => label,
    };
    translated.to_string()
}

/// A readable, indented outline of the parsed expression (Text Mode).
pub fn describe(node: &Node) -> String {
    describe_language(node, Language::English)
}

/// Localized counterpart of [`describe`] used by the Text Mode viewport.
pub fn describe_language(node: &Node, language: Language) -> String {
    fn walk(node: &Node, depth: usize, out: &mut String, language: Language) {
        let pad = "  ".repeat(depth);
        match node {
            Node::Empty => out.push_str(&format!("{pad}{}\n", language.text("(empty)", "(空)"))),
            Node::Sequence(children) => {
                for child in children {
                    walk(child, depth, out, language);
                }
            }
            Node::Alternation(branches) => {
                out.push_str(&format!(
                    "{pad}{}\n",
                    language.text("alternation (choose one)", "分支（任选其一）")
                ));
                for (i, branch) in branches.iter().enumerate() {
                    let branch_word = language.text("branch", "分支");
                    out.push_str(&format!("{pad}  {branch_word} {}\n", i + 1));
                    walk(branch, depth + 2, out, language);
                }
            }
            Node::Literals(g) => {
                let s: String = g.iter().map(|x| x.display.as_str()).collect();
                out.push_str(&format!(
                    "{pad}{:<9} {s:?}\n",
                    language.text("literal", "字面量")
                ));
            }
            Node::CharClass { raw, label, .. } => out.push_str(&format!(
                "{pad}{:<9} {raw}  ({})\n",
                language.text("class", "字符类"),
                localize_class_label(label, language)
            )),
            Node::Dot => out.push_str(&format!(
                "{pad}{:<9} (.)\n",
                language.text("any char", "任意字符")
            )),
            Node::Anchor(kind) => out.push_str(&format!(
                "{pad}{:<9} {}\n",
                language.text("anchor", "锚点"),
                kind.localized_label(language)
            )),
            Node::Group { kind, body } => {
                let line = match kind {
                    GroupKind::Capturing { index, name } => {
                        let extra = name.as_ref().map(|n| format!(" · {n}")).unwrap_or_default();
                        format!("{}{index}{extra}", language.text("group ", "捕获组 "))
                    }
                    GroupKind::NonCapturing => language
                        .text("group (non-capturing)", "分组（非捕获）")
                        .to_string(),
                    GroupKind::Lookahead { positive: true } => language
                        .text("positive lookahead", "正向先行断言")
                        .to_string(),
                    GroupKind::Lookahead { positive: false } => language
                        .text("negative lookahead", "负向先行断言")
                        .to_string(),
                    GroupKind::Lookbehind { positive: true } => language
                        .text("positive lookbehind", "正向后行断言")
                        .to_string(),
                    GroupKind::Lookbehind { positive: false } => language
                        .text("negative lookbehind", "负向后行断言")
                        .to_string(),
                    GroupKind::Atomic => language.text("atomic group", "原子组").to_string(),
                };
                out.push_str(&format!("{pad}{line}\n"));
                walk(body, depth + 1, out, language);
            }
            Node::Repeat {
                body,
                min,
                max,
                lazy,
                possessive,
                raw,
            } => {
                let mut mode = String::new();
                if *lazy {
                    mode.push_str(language.text(", lazy", "，惰性"));
                }
                if *possessive {
                    mode.push_str(language.text(", possessive", "，占有"));
                }
                let upper = max
                    .map(|m| m.to_string())
                    .unwrap_or_else(|| "∞".to_string());
                out.push_str(&format!(
                    "{pad}{:<9} {min}..{upper} {} ({raw}{mode})\n",
                    language.text("repeat", "重复"),
                    language.text("times", "次")
                ));
                walk(body, depth + 1, out, language);
            }
            Node::Backref(raw) => out.push_str(&format!(
                "{pad}{:<9} {raw}\n",
                language.text("backref", "反向引用")
            )),
            Node::Flags(delta) => {
                let mut s = String::new();
                if !delta.enabled.is_empty() {
                    s.push_str(&delta.enabled.iter().collect::<String>());
                }
                if !delta.disabled.is_empty() {
                    s.push('-');
                    s.push_str(&delta.disabled.iter().collect::<String>());
                }
                out.push_str(&format!("{pad}{:<9} {s}\n", language.text("flags", "标志")));
            }
            Node::Comment(text) => out.push_str(&format!(
                "{pad}{:<9} {text}\n",
                language.text("comment", "注释")
            )),
            Node::Raw(raw) => out.push_str(&format!(
                "{pad}{:<9} {raw}\n",
                language.text("construct", "结构")
            )),
        }
    }
    let mut out = String::new();
    walk(node, 0, &mut out, language);
    out.trim_end().to_string()
}

/// Count capture groups in the AST.
pub fn capture_count(node: &Node) -> usize {
    match node {
        Node::Group { kind, body } => {
            let own = usize::from(matches!(kind, GroupKind::Capturing { .. }));
            own + capture_count(body)
        }
        Node::Sequence(items) | Node::Alternation(items) => items.iter().map(capture_count).sum(),
        Node::Repeat { body, .. } => capture_count(body),
        _ => 0,
    }
}

pub fn repeat_label(min: u32, max: Option<u32>) -> String {
    match (min, max) {
        (0, Some(1)) => "optional".to_string(),
        (0, None) => "0 or more".to_string(),
        (1, None) => "1 or more".to_string(),
        (m, Some(n)) if m == n => {
            if m == 1 {
                "once".to_string()
            } else {
                format!("{m} times")
            }
        }
        (0, Some(n)) => format!("up to {n}"),
        (m, Some(n)) => format!("{m}..{n} times"),
        (m, None) => format!("{m} or more"),
    }
}

/// Localized repeat caption used by the diagram and preview legends.
pub fn repeat_label_language(min: u32, max: Option<u32>, language: Language) -> String {
    if !language.is_chinese() {
        return repeat_label(min, max);
    }
    match (min, max) {
        (0, Some(1)) => "可选".to_string(),
        (0, None) => "0 次或更多".to_string(),
        (1, None) => "1 次或更多".to_string(),
        (m, Some(n)) if m == n => {
            if m == 1 {
                "一次".to_string()
            } else {
                format!("{m} 次")
            }
        }
        (0, Some(n)) => format!("最多 {n} 次"),
        (m, Some(n)) => format!("{m}–{n} 次"),
        (m, None) => format!("至少 {m} 次"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_ok(pattern: &str) -> Node {
        parse(pattern, Flags::default()).unwrap_or_else(|e| panic!("{pattern:?}: {e}"))
    }

    #[test]
    fn parses_literals_anchors_and_groups() {
        let ast = parse_ok(r"^(?<year>\d{4})-(?P<month>\d\d)$");
        assert_eq!(capture_count(&ast), 2);
        let text = describe(&ast);
        assert!(text.contains("anchor    start"));
        assert!(text.contains("group 1 · year"));
        assert!(text.contains("group 2 · month"));
        assert!(text.contains("repeat    4..4 times"));
    }

    #[test]
    fn parses_alternation_and_lazy_repeat() {
        let ast = parse_ok(r"cat|dog|(?:fox)+?");
        assert!(matches!(ast, Node::Alternation(_)));
        let text = describe(&ast);
        assert!(text.contains("choose one"));
        assert!(text.contains("lazy"));
    }

    #[test]
    fn respects_extended_mode_whitespace() {
        let flags = Flags {
            ignore_whitespace: true,
            ..Default::default()
        };
        let ast = parse("a  b # comment\n c", flags).unwrap();
        let text = describe(&ast);
        assert!(text.contains("literal   \"abc\""));
        assert!(!text.contains("comment"));
    }

    #[test]
    fn keeps_malformed_groups_as_errors() {
        assert!(parse("(abc", Flags::default()).is_err());
        assert!(parse("[abc", Flags::default()).is_err());
        assert!(parse("*abc", Flags::default()).is_err());
        assert!(parse("abc\\", Flags::default()).is_err());
    }

    #[test]
    fn preserves_escaped_glyphs_and_classes() {
        let ast = parse_ok(r"www\.\d+[a-z]+");
        let text = describe(&ast);
        assert!(text.contains("www."));
        assert!(text.contains("\\d"));
        assert!(text.contains("One of") || text.contains("class"));
    }

    #[test]
    fn chinese_text_outline_localizes_structure_but_keeps_syntax() {
        let ast = parse_ok(r"^(?<year>\d{4})-(?:a|b)+?$");
        let text = describe_language(&ast, Language::Chinese);
        assert!(text.contains("锚点"));
        assert!(text.contains("捕获组 1 · year"));
        assert!(text.contains("重复"));
        assert!(text.contains("4..4 次"));
        assert!(text.contains("分支（任选其一）"));
        assert!(text.contains("分组（非捕获）"));
        assert!(text.contains("惰性"));
        assert!(text.contains("一个数字"));
        assert!(text.contains("\\d"));
        assert_eq!(
            repeat_label_language(0, None, Language::Chinese),
            "0 次或更多"
        );
        assert_eq!(
            repeat_label_language(2, Some(5), Language::Chinese),
            "2–5 次"
        );
    }
}
