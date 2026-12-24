use crate::language::Language;
use crate::parser::{
    AnchorKind, FlagDelta, GroupKind, Node, localize_class_label, repeat_label_language,
};
use std::fmt::Write as _;

pub const CAPTURE_COLORS: [&str; 6] = [
    "#2f6fb0", "#c2477d", "#7b56b3", "#c46a26", "#8a613e", "#2a8c82",
];
pub const STEP_MARKER_COLOR: &str = "#d544d5";
const PATH: &str = "#969696";
const PATH_DARK: &str = "#7f7f7f";
const LABEL: &str = "#4a5562";
const INK: &str = "#1c2430";
const ESCAPE_BLUE: &str = "#236f9e";
const LITERAL_FILL: &str = "#f0dfb9";
const LITERAL_STROKE: &str = "#c9a96a";
const CLASS_FILL: &str = "#eadfce";
const CLASS_STROKE: &str = "#c6b495";
const MONO: &str = "Consolas, 'Cascadia Mono', 'Courier New', monospace";
const SANS: &str = "'Microsoft YaHei', 'Segoe UI', Verdana, sans-serif";
const BOX_H: f32 = 24.0;

#[derive(Clone, Debug)]
pub struct Diagram {
    pub width: f32,
    pub height: f32,
    pub svg: String,
}

#[derive(Clone, Debug)]
enum Prim {
    Path {
        d: String,
        fill: Option<String>,
        stroke: Option<String>,
        width: f32,
        dash: Option<Vec<f32>>,
        tx: f32,
        ty: f32,
    },
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        rx: f32,
        fill: String,
        fill_opacity: f32,
        stroke: Option<String>,
        stroke_width: f32,
        dash: Option<Vec<f32>>,
    },
    Circle {
        cx: f32,
        cy: f32,
        r: f32,
        fill: String,
        stroke: Option<String>,
        stroke_width: f32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        size: f32,
        fill: String,
        mono: bool,
        bold: bool,
        italic: bool,
        anchor: &'static str,
    },
}

impl Prim {
    fn shift(&mut self, dx: f32, dy: f32) {
        match self {
            Prim::Path { tx, ty, .. } => {
                *tx += dx;
                *ty += dy;
            }
            Prim::Rect { x, y, .. } | Prim::Text { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Prim::Circle { cx, cy, .. } => {
                *cx += dx;
                *cy += dy;
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Fragment {
    w: f32,
    up: f32,
    down: f32,
    prims: Vec<Prim>,
    hits: Vec<AtomHit>,
}

#[derive(Clone, Debug)]
struct AtomHit {
    ordinal: usize,
    x: f32,
    top: f32,
    bottom: f32,
}

impl Fragment {
    fn new(w: f32, up: f32, down: f32, prims: Vec<Prim>) -> Self {
        Self {
            w,
            up,
            down,
            prims,
            hits: Vec::new(),
        }
    }

    fn with_hits(mut self, hits: Vec<AtomHit>) -> Self {
        self.hits = hits;
        self
    }

    fn with_start_hit(mut self) -> Self {
        self.hits.push(AtomHit {
            ordinal: 0,
            // Debuggex places the active-state line just before the token's
            // glyph, inside the box's left padding, not through the glyph.
            x: 17.0,
            top: -BOX_H / 2.0,
            bottom: BOX_H / 2.0,
        });
        self
    }

    fn shift(mut self, dx: f32, dy: f32) -> Self {
        for p in &mut self.prims {
            p.shift(dx, dy);
        }
        for hit in &mut self.hits {
            hit.x += dx;
            hit.top += dy;
            hit.bottom += dy;
        }
        self
    }
}

fn fmt(v: f32) -> String {
    let s = format!("{v:.2}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        s
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn line(x1: f32, y1: f32, x2: f32, y2: f32) -> Prim {
    Prim::Path {
        d: format!("M{},{} L{},{}", fmt(x1), fmt(y1), fmt(x2), fmt(y2)),
        fill: None,
        stroke: Some(PATH.to_string()),
        width: 1.8,
        dash: None,
        tx: 0.0,
        ty: 0.0,
    }
}

fn label(x: f32, y: f32, text: impl Into<String>) -> Prim {
    Prim::Text {
        x,
        y,
        text: text.into(),
        size: 10.0,
        fill: LABEL.to_string(),
        mono: false,
        bold: false,
        italic: false,
        anchor: "middle",
    }
}

fn mono_advance(c: char) -> f32 {
    match c {
        'i' | 'l' | 'I' | '1' | '.' | ',' | ':' | ';' | '!' | '\'' | '|' => 5.2,
        'm' | 'w' | 'M' | 'W' => 10.2,
        ' ' | '_' | '␣' => 6.2,
        c if c.is_ascii_uppercase() => 8.6,
        c if (c as u32) > 0x2e80 => 13.0,
        _ => 7.7,
    }
}

fn glyphs_width(glyphs: &[Glyph]) -> f32 {
    glyphs.iter().map(|g| text_width(&g.text, 13.0, true)).sum()
}

#[derive(Clone)]
struct Glyph {
    text: String,
    fill: String,
    bold: bool,
}

fn text_width(text: &str, size: f32, mono: bool) -> f32 {
    if mono {
        text.chars().map(mono_advance).sum::<f32>() * (size / 13.0)
    } else {
        text.chars()
            .map(|c| {
                if c.is_ascii_whitespace() {
                    size * 0.32
                } else if c.is_ascii_uppercase() {
                    size * 0.64
                } else if c.is_ascii_punctuation() {
                    size * 0.36
                } else {
                    size * 0.56
                }
            })
            .sum()
    }
}

fn draw_glyphs(prims: &mut Vec<Prim>, glyphs: &[Glyph], x0: f32, y0: f32, size: f32) -> f32 {
    let mut x = x0;
    for g in glyphs {
        let w = text_width(&g.text, size, true);
        prims.push(Prim::Text {
            x,
            y: y0,
            text: g.text.clone(),
            size,
            fill: g.fill.clone(),
            mono: true,
            bold: g.bold,
            italic: false,
            anchor: "start",
        });
        x += w;
    }
    x - x0
}

fn class_space() -> Glyph {
    Glyph {
        text: " ".to_string(),
        fill: INK.to_string(),
        bold: false,
    }
}

/// Render a bracket class the way Debuggex does: drop `[ ]`, separate each
/// member with a space and turn `a-z` into `a - z`. Shorthand classes such as
/// `\d` or `\p{L}` stay as a single escape glyph.
fn class_glyphs(raw: &str) -> Vec<Glyph> {
    if raw.starts_with('\\') || !(raw.starts_with('[') && raw.ends_with(']')) {
        let fill = if raw.starts_with('\\') {
            ESCAPE_BLUE
        } else {
            INK
        };
        return vec![Glyph {
            text: raw.to_string(),
            fill: fill.to_string(),
            bold: raw.starts_with('\\'),
        }];
    }
    let inner = &raw[1..raw.len() - 1];
    let chars: Vec<char> = inner.chars().collect();
    let mut index = 0;
    let mut negated = false;
    if chars.first() == Some(&'^') {
        negated = true;
        index = 1;
    }
    let mut atoms = Vec::new();
    while index < chars.len() {
        let ch = chars[index];
        if ch == '\\' {
            let mut token = String::from("\\");
            index += 1;
            if index < chars.len() {
                let next = chars[index];
                token.push(next);
                index += 1;
                if matches!(next, 'p' | 'P' | 'x' | 'u')
                    && index < chars.len()
                    && chars[index] == '{'
                {
                    while index < chars.len() {
                        let brace_char = chars[index];
                        token.push(brace_char);
                        index += 1;
                        if brace_char == '}' {
                            break;
                        }
                    }
                }
            }
            atoms.push(token);
        } else if ch == '[' && chars.get(index + 1) == Some(&':') {
            let mut token = String::from("[");
            index += 1;
            while index < chars.len() {
                let posix_char = chars[index];
                token.push(posix_char);
                index += 1;
                if posix_char == ':' && chars.get(index) == Some(&']') {
                    token.push(']');
                    index += 1;
                    break;
                }
            }
            atoms.push(token);
        } else {
            atoms.push(ch.to_string());
            index += 1;
        }
    }

    let mut tokens = Vec::new();
    let mut atom = 0;
    while atom < atoms.len() {
        if atom + 2 < atoms.len() && atoms[atom + 1] == "-" {
            tokens.push(format!("{} - {}", atoms[atom], atoms[atom + 2]));
            atom += 3;
        } else {
            tokens.push(atoms[atom].clone());
            atom += 1;
        }
    }

    let mut glyphs = Vec::new();
    if negated {
        glyphs.push(Glyph {
            text: "^".to_string(),
            fill: "#8f8576".to_string(),
            bold: false,
        });
    }
    for token in tokens {
        if !glyphs.is_empty() {
            glyphs.push(class_space());
        }
        let escaped = token.contains('\\');
        glyphs.push(Glyph {
            fill: if escaped { ESCAPE_BLUE } else { INK }.to_string(),
            bold: escaped,
            text: token,
        });
    }
    glyphs
}

/// A boxed atom fragment. The box is vertically centred on the flow axis.
fn atom_fragment(
    glyphs: Vec<Glyph>,
    box_label: Option<String>,
    fill: &str,
    stroke: &str,
    min_w: f32,
    dash: bool,
) -> Fragment {
    let text_w = glyphs_width(&glyphs);
    let box_w = (text_w + 10.0).max(min_w);
    let w = box_w + 24.0;
    let mut prims = Vec::new();
    prims.push(Prim::Rect {
        x: 12.0,
        y: -BOX_H / 2.0,
        w: box_w,
        h: BOX_H,
        rx: 3.0,
        fill: fill.to_string(),
        fill_opacity: 1.0,
        stroke: Some(stroke.to_string()),
        stroke_width: 1.0,
        dash: dash.then(|| vec![3.0, 2.0]),
    });
    prims.push(line(0.0, 0.0, 12.0, 0.0));
    prims.push(line(12.0 + box_w, 0.0, w, 0.0));
    draw_glyphs(&mut prims, &glyphs, 17.0, 4.5, 13.0);
    if let Some(t) = box_label {
        prims.push(label(12.0 + box_w / 2.0, -17.0, t));
    }
    Fragment::new(w, 29.0, 16.0, prims)
}

fn brace_spec(delta: &FlagDelta) -> String {
    let mut s = String::new();
    s.extend(delta.enabled.iter());
    if !delta.disabled.is_empty() {
        s.push('-');
        s.extend(delta.disabled.iter());
    }
    s
}

fn layout(node: &Node, language: Language) -> Fragment {
    match node {
        Node::Empty => Fragment::new(32.0, 8.0, 8.0, vec![line(0.0, 0.0, 32.0, 0.0)]),
        Node::Sequence(items) => {
            let mut out = Vec::new();
            let mut hits = Vec::new();
            let mut x = 0.0;
            let mut up: f32 = 8.0;
            let mut down: f32 = 8.0;
            for item in items {
                let child = layout(item, language).shift(x, 0.0);
                up = up.max(child.up);
                down = down.max(child.down);
                x += child.w;
                out.extend(child.prims);
                hits.extend(child.hits);
            }
            if items.is_empty() {
                out.push(line(0.0, 0.0, 32.0, 0.0));
                x = 32.0;
            }
            Fragment::new(x, up, down, out).with_hits(hits)
        }
        Node::Alternation(branches) => layout_alternation(branches, language),
        Node::Literals(items) => {
            let glyphs: Vec<Glyph> = items
                .iter()
                .map(|g| Glyph {
                    text: g.display.clone(),
                    fill: if g.muted {
                        "#8e8a82".to_string()
                    } else if g.escaped {
                        ESCAPE_BLUE.to_string()
                    } else {
                        INK.to_string()
                    },
                    bold: g.escaped,
                })
                .collect();
            let mut hits = Vec::new();
            let mut gx = 17.0;
            for glyph in &glyphs {
                let width = text_width(&glyph.text, 13.0, true);
                hits.push(AtomHit {
                    ordinal: 0,
                    // Boundary before this glyph: between `h` and `e` inside a
                    // shared literal box, or before the first glyph of a box.
                    x: gx,
                    top: -BOX_H / 2.0,
                    bottom: BOX_H / 2.0,
                });
                gx += width;
            }
            atom_fragment(glyphs, None, LITERAL_FILL, LITERAL_STROKE, 18.0, false).with_hits(hits)
        }
        Node::CharClass {
            raw,
            label: box_label,
            ..
        } => {
            let glyphs = class_glyphs(raw);
            atom_fragment(
                glyphs,
                Some(localize_class_label(box_label, language)),
                CLASS_FILL,
                CLASS_STROKE,
                30.0,
                false,
            )
            .with_start_hit()
        }
        Node::Dot => atom_fragment(
            vec![Glyph {
                text: ".".to_string(),
                fill: INK.to_string(),
                bold: false,
            }],
            Some(language.text("any char", "任意字符").to_string()),
            "#eef4fa",
            "#a9bfd4",
            28.0,
            false,
        )
        .with_start_hit(),
        Node::Anchor(kind) => {
            let raw = match kind {
                AnchorKind::Start => "^",
                AnchorKind::End => "$",
                AnchorKind::WordBoundary => "\\b",
                AnchorKind::NonWordBoundary => "\\B",
                AnchorKind::StartOfInput => "\\A",
                AnchorKind::EndOfInput => "\\z",
                AnchorKind::EndOfInputBeforeNewline => "\\Z",
                AnchorKind::StartOfMatch => "\\G",
            };
            atom_fragment(
                vec![Glyph {
                    text: raw.to_string(),
                    fill: "#215b8d".to_string(),
                    bold: true,
                }],
                Some(kind.localized_label(language).to_string()),
                "#edf4fb",
                "#9bb8d4",
                22.0,
                false,
            )
            .with_start_hit()
        }
        Node::Group { kind, body } => layout_group(kind, body, language),
        Node::Repeat {
            body,
            min,
            max,
            lazy,
            possessive,
            ..
        } => layout_repeat(body, *min, *max, *lazy, *possessive, language),
        Node::Backref(raw) => {
            let glyphs = vec![Glyph {
                text: raw.clone(),
                fill: "#4d3675".to_string(),
                bold: true,
            }];
            atom_fragment(
                glyphs,
                Some(language.text("backreference", "反向引用").to_string()),
                "#ece5f5",
                "#b6a4d0",
                30.0,
                false,
            )
            .with_start_hit()
        }
        Node::Flags(delta) => {
            let spec = brace_spec(delta);
            let raw = format!("(?{spec})");
            atom_fragment(
                vec![Glyph {
                    text: raw,
                    fill: "#3f642d".to_string(),
                    bold: true,
                }],
                Some(language.text("flags", "标志").to_string()),
                "#edf5e4",
                "#a7c18f",
                30.0,
                false,
            )
        }
        Node::Comment(text) => {
            let shown: String = if text.chars().count() > 26 {
                format!("{}…", text.chars().take(25).collect::<String>())
            } else {
                text.clone()
            };
            atom_fragment(
                vec![Glyph {
                    text: format!("(?#{shown})"),
                    fill: "#6b7280".to_string(),
                    bold: false,
                }],
                Some(language.text("comment", "注释").to_string()),
                "#f4f5f6",
                "#c4c9cf",
                30.0,
                true,
            )
        }
        Node::Raw(raw) => {
            let shown: String = if raw.chars().count() > 28 {
                format!("{}…", raw.chars().take(27).collect::<String>())
            } else {
                raw.clone()
            };
            atom_fragment(
                vec![Glyph {
                    text: shown,
                    fill: "#7d3e3e".to_string(),
                    bold: true,
                }],
                Some(language.text("construct", "结构").to_string()),
                "#fbefef",
                "#d2a8a8",
                30.0,
                true,
            )
            .with_start_hit()
        }
    }
}

fn layout_alternation(branches: &[Node], language: Language) -> Fragment {
    if branches.is_empty() {
        return Fragment::new(32.0, 8.0, 8.0, vec![line(0.0, 0.0, 32.0, 0.0)]);
    }
    if branches.len() == 1 {
        return layout(&branches[0], language);
    }
    let children: Vec<Fragment> = branches.iter().map(|b| layout(b, language)).collect();
    let gap = 18.0;
    let total_h: f32 =
        children.iter().map(|c| c.up + c.down).sum::<f32>() + gap * (children.len() as f32 - 1.0);
    let max_w = children.iter().map(|c| c.w).fold(0.0f32, f32::max);
    let margin = 26.0;
    let width = max_w + margin * 2.0;
    let mut prims = Vec::new();
    let mut hits = Vec::new();
    let mut cursor_top = -total_h / 2.0;
    for child in children {
        let cy = cursor_top + child.up;
        let x = margin + (max_w - child.w) / 2.0;
        let child_up = child.up;
        let child_down = child.down;
        prims.push(bezier_to(margin, cy));
        prims.push(bezier_from(width - margin, cy, width, 0.0));
        let shifted = child.shift(x, cy);
        prims.extend(shifted.prims);
        hits.extend(shifted.hits);
        cursor_top += child_up + child_down + gap;
    }
    Fragment::new(width, total_h / 2.0, total_h / 2.0, prims).with_hits(hits)
}

/// Entry curve from the flow axis at `(0, 0)` to `(x, y)`.
fn bezier_to(x: f32, y: f32) -> Prim {
    if y.abs() < 0.01 {
        line(0.0, 0.0, x, y)
    } else {
        let dx = x * 0.55;
        Prim::Path {
            d: format!(
                "M0,0 C{},0 {},{} {},{}",
                fmt(dx),
                fmt(dx),
                fmt(y),
                fmt(x),
                fmt(y)
            ),
            fill: None,
            stroke: Some(PATH.to_string()),
            width: 1.8,
            dash: None,
            tx: 0.0,
            ty: 0.0,
        }
    }
}

/// Exit curve from `(x, y)` back to the flow axis at `(width, 0)`.
fn bezier_from(x: f32, y: f32, width: f32, end_y: f32) -> Prim {
    if y.abs() < 0.01 {
        line(x, y, width, end_y)
    } else {
        let dx = (width - x) * 0.55;
        Prim::Path {
            d: format!(
                "M{},{} C{},{} {},{} {},{}",
                fmt(x),
                fmt(y),
                fmt(x + dx),
                fmt(y),
                fmt(x + dx),
                fmt(end_y),
                fmt(width),
                fmt(end_y)
            ),
            fill: None,
            stroke: Some(PATH.to_string()),
            width: 1.8,
            dash: None,
            tx: 0.0,
            ty: 0.0,
        }
    }
}

fn layout_group(kind: &GroupKind, body: &Node, language: Language) -> Fragment {
    let inner = layout(body, language);
    struct GroupStyle {
        pad_l: f32,
        pad_r: f32,
        top_extra: f32,
        bottom_pad: f32,
        stroke: String,
        fill: Option<(String, f32)>,
        label: String,
        dashed: bool,
        label_color: String,
    }
    let GroupStyle {
        pad_l,
        pad_r,
        top_extra,
        bottom_pad,
        stroke,
        fill,
        label: frame_label,
        dashed,
        label_color,
    } = match kind {
        GroupKind::Capturing { index, name } => {
            let color = CAPTURE_COLORS[index.saturating_sub(1) % CAPTURE_COLORS.len()].to_string();
            let group_word = language.text("Group", "捕获组");
            let label = match name {
                Some(n) => format!("{group_word} {index} · {n}"),
                None => format!("{group_word} {index}"),
            };
            GroupStyle {
                pad_l: 11.0,
                pad_r: 11.0,
                top_extra: 10.0,
                bottom_pad: 9.0,
                stroke: color.clone(),
                fill: Some((color.clone(), 0.035)),
                label,
                dashed: false,
                label_color: color,
            }
        }
        GroupKind::NonCapturing => GroupStyle {
            pad_l: 8.0,
            pad_r: 8.0,
            top_extra: 8.0,
            bottom_pad: 6.0,
            stroke: "#b8c0ca".to_string(),
            fill: None,
            label: language.text("(group)", "(分组)").to_string(),
            dashed: true,
            label_color: "#7f8a97".to_string(),
        },
        GroupKind::Lookahead { positive } => {
            let color = if *positive { "#c18a2f" } else { "#b2623f" }.to_string();
            let label = if *positive {
                language.text("positive lookahead", "正向先行断言")
            } else {
                language.text("negative lookahead", "负向先行断言")
            }
            .to_string();
            GroupStyle {
                pad_l: 11.0,
                pad_r: 11.0,
                top_extra: 10.0,
                bottom_pad: 9.0,
                stroke: color.clone(),
                fill: Some(("#fff8e9".to_string(), 0.55)),
                label,
                dashed: true,
                label_color: color,
            }
        }
        GroupKind::Lookbehind { positive } => {
            let color = if *positive { "#3f8792" } else { "#a14f73" }.to_string();
            let label = if *positive {
                language.text("positive lookbehind", "正向后行断言")
            } else {
                language.text("negative lookbehind", "负向后行断言")
            }
            .to_string();
            GroupStyle {
                pad_l: 11.0,
                pad_r: 11.0,
                top_extra: 10.0,
                bottom_pad: 9.0,
                stroke: color.clone(),
                fill: Some(("#eef8f9".to_string(), 0.55)),
                label,
                dashed: true,
                label_color: color,
            }
        }
        GroupKind::Atomic => GroupStyle {
            pad_l: 11.0,
            pad_r: 11.0,
            top_extra: 10.0,
            bottom_pad: 9.0,
            stroke: "#7b56b3".to_string(),
            fill: Some(("#f5f0fb".to_string(), 0.5)),
            label: language.text("atomic group", "原子组").to_string(),
            dashed: true,
            label_color: "#6f4ca3".to_string(),
        },
    };
    let w = inner.w + pad_l + pad_r;
    let top = -inner.up - top_extra;
    let bottom = inner.down + bottom_pad;
    let mut prims = Vec::new();
    if let Some((fill, opacity)) = fill.clone() {
        prims.push(Prim::Rect {
            x: 0.0,
            y: top,
            w,
            h: bottom - top,
            rx: 5.0,
            fill,
            fill_opacity: opacity,
            stroke: Some(stroke.clone()),
            stroke_width: 1.2,
            dash: dashed.then(|| vec![4.0, 3.0]),
        });
    } else {
        prims.push(Prim::Rect {
            x: 0.0,
            y: top,
            w,
            h: bottom - top,
            rx: 5.0,
            fill: "#ffffff".to_string(),
            fill_opacity: 0.0,
            stroke: Some(stroke.clone()),
            stroke_width: 1.1,
            dash: dashed.then(|| vec![4.0, 3.0]),
        });
    }
    prims.push(line(0.0, 0.0, pad_l, 0.0));
    let shifted = inner.clone().shift(pad_l, 0.0);
    prims.extend(shifted.prims);
    let hits = shifted.hits;
    prims.push(line(w - pad_r, 0.0, w, 0.0));
    prims.push(Prim::Text {
        x: 6.0,
        y: top - 4.0,
        text: frame_label,
        size: 10.2,
        fill: label_color,
        mono: false,
        bold: matches!(kind, GroupKind::Capturing { .. }),
        italic: false,
        anchor: "start",
    });
    Fragment::new(
        w,
        inner.up + top_extra + 13.0,
        inner.down + bottom_pad,
        prims,
    )
    .with_hits(hits)
}

fn layout_repeat(
    body: &Node,
    min: u32,
    max: Option<u32>,
    lazy: bool,
    possessive: bool,
    language: Language,
) -> Fragment {
    let inner = layout(body, language);
    let ow = inner.w.max(68.0);
    let ox = (ow - inner.w) / 2.0;
    let mut prims = Vec::new();
    prims.push(line(0.0, 0.0, ox, 0.0));
    let shifted = inner.clone().shift(ox, 0.0);
    let hits = shifted.hits;
    prims.extend(shifted.prims);
    prims.push(line(ox + inner.w, 0.0, ow, 0.0));
    let mut text = if max.is_none() && min > 1 {
        language.choose(format!("{min}+ times"), format!("至少 {min} 次"))
    } else {
        repeat_label_language(min, max, language)
    };
    if lazy {
        text.push_str(language.text(" · lazy", " · 惰性"));
    }
    if possessive {
        text.push_str(language.text(" · possessive", " · 占有"));
    }
    if min == 0 && max == Some(1) {
        let ty = -(inner.up + 24.0);
        let x1 = (ow * 0.22).max(8.0);
        let x2 = (ow - 16.0).max(x1 + 1.0);
        let d = format!(
            "M0,0 C0,{} 6,{} {},{} L{},{} C{},{} {},{} {},0",
            fmt(ty * 0.55),
            fmt(ty),
            fmt(x1),
            fmt(ty),
            fmt(x2),
            fmt(ty),
            fmt(x2 + 6.0),
            fmt(ty),
            fmt(ow - 1.0),
            fmt(ty * 0.55),
            fmt(ow)
        );
        prims.push(Prim::Path {
            d,
            fill: None,
            stroke: Some(PATH_DARK.to_string()),
            width: 1.8,
            dash: lazy.then(|| vec![4.0, 3.0]),
            tx: 0.0,
            ty: 0.0,
        });
        let tx = ow * 0.6;
        prims.push(Prim::Path {
            d: format!(
                "M{},{} L{},{} L{},{} Z",
                fmt(tx),
                fmt(ty),
                fmt(tx - 7.0),
                fmt(ty - 3.4),
                fmt(tx - 7.0),
                fmt(ty + 3.4)
            ),
            fill: Some("#7d7d7d".to_string()),
            stroke: None,
            width: 1.0,
            dash: None,
            tx: 0.0,
            ty: 0.0,
        });
        prims.push(label(ow / 2.0, ty - 6.0, text));
        return Fragment::new(ow, inner.up + 24.0 + 23.0, inner.down + 3.0, prims).with_hits(hits);
    }
    let ly = inner.down + 22.0;
    let d = format!(
        "M{},0 C{},{} {},{} {},{} L16,{} C8,{} 0,{} 0,0",
        fmt(ow),
        fmt(ow),
        fmt(ly),
        fmt(ow - 6.0),
        fmt(ly),
        fmt(ow - 16.0),
        fmt(ly),
        fmt(ly),
        fmt(ly),
        fmt(ly)
    );
    prims.push(Prim::Path {
        d,
        fill: None,
        stroke: Some(PATH_DARK.to_string()),
        width: 1.8,
        dash: lazy.then(|| vec![4.0, 3.0]),
        tx: 0.0,
        ty: 0.0,
    });
    // Direction arrow on the return rail (points back toward the entry).
    let ax = 30.0;
    prims.push(Prim::Path {
        d: format!(
            "M{},{} L{},{} L{},{} Z",
            fmt(ax),
            fmt(ly),
            fmt(ax + 7.0),
            fmt(ly - 3.4),
            fmt(ax + 7.0),
            fmt(ly + 3.4)
        ),
        fill: Some("#7d7d7d".to_string()),
        stroke: None,
        width: 1.0,
        dash: None,
        tx: 0.0,
        ty: 0.0,
    });
    // Debuggex leaves plain `+`/`*` loops unlabelled; explicit bounds/counts
    // are written under the return loop (e.g. `2+ times`) instead of adding
    // another line above the token label.
    let show_caption = max.is_some() || min > 1;
    let bottom = if show_caption {
        prims.push(label(ow / 2.0, ly + 16.0, text));
        ly + 24.0
    } else {
        ly + 6.0
    };
    Fragment::new(ow, inner.up + 8.0, bottom, prims).with_hits(hits)
}

/// Build the complete diagram SVG. Coordinates are CSS pixels in the
/// diagram's intrinsic coordinate system.
pub fn build_diagram(ast: &Node) -> Diagram {
    build_diagram_language(ast, Language::English)
}

/// Build the diagram with labels and captions in the requested language.
/// Regex atoms and literal boxes always retain their original spelling.
pub fn build_diagram_language(ast: &Node, language: Language) -> Diagram {
    build_diagram_highlighted(ast, language, &[], false)
}

/// Build the diagram with Debuggex-style active state markers: a magenta
/// vertical tick through every active atom and a magenta accept circle when
/// the accepting state is active.
pub fn build_diagram_highlighted(
    ast: &Node,
    language: Language,
    active_atoms: &[usize],
    accept: bool,
) -> Diagram {
    let root = layout(ast, language);
    let content_w = root.w;
    let width = (content_w + 132.0).max(420.0);
    let content_h = root.up + root.down;
    let height = (content_h + 76.0).max(184.0);
    let axis_y = height / 2.0;
    let origin_x = (width - content_w) / 2.0;
    let mut prims = Vec::new();
    let start_x = origin_x - 11.0;
    prims.push(Prim::Circle {
        cx: start_x,
        cy: axis_y,
        r: 6.5,
        fill: "#000000".to_string(),
        stroke: Some("#000000".to_string()),
        stroke_width: 1.0,
    });
    prims.push(line(start_x + 6.5, axis_y, origin_x, axis_y));
    let shifted = root.shift(origin_x, axis_y);
    let mut hits = shifted.hits;
    for (ordinal, hit) in hits.iter_mut().enumerate() {
        hit.ordinal = ordinal;
    }
    prims.extend(shifted.prims);
    let end_x = origin_x + content_w + 11.0;
    prims.push(line(origin_x + content_w, axis_y, end_x - 6.0, axis_y));
    prims.push(Prim::Circle {
        cx: end_x,
        cy: axis_y,
        r: 6.0,
        fill: "#ffffff".to_string(),
        stroke: Some("#111111".to_string()),
        stroke_width: 2.0,
    });
    let mut active = active_atoms.to_vec();
    active.sort_unstable();
    active.dedup();
    for hit in &hits {
        if active.binary_search(&hit.ordinal).is_ok() {
            prims.push(Prim::Path {
                d: format!(
                    "M{},{} L{},{}",
                    fmt(hit.x),
                    fmt(hit.top - 2.0),
                    fmt(hit.x),
                    fmt(hit.bottom + 2.0)
                ),
                fill: None,
                stroke: Some(STEP_MARKER_COLOR.to_string()),
                width: 2.4,
                dash: None,
                tx: 0.0,
                ty: 0.0,
            });
        }
    }
    if accept {
        prims.push(Prim::Circle {
            cx: end_x,
            cy: axis_y,
            r: 5.6,
            fill: STEP_MARKER_COLOR.to_string(),
            stroke: Some("#111111".to_string()),
            stroke_width: 2.0,
        });
    }
    let svg = render_svg(width, height, &prims, language);
    Diagram { width, height, svg }
}

fn render_svg(width: f32, height: f32, prims: &[Prim], language: Language) -> String {
    let mut svg = String::new();
    let aria_label = language.text("Regular expression diagram", "正则表达式图示");
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}" role="img" aria-label="{}">"#,
        fmt(width),
        fmt(height),
        fmt(width),
        fmt(height),
        esc(aria_label)
    );
    let _ = writeln!(
        svg,
        r##"<rect x="0" y="0" width="{}" height="{}" fill="#ffffff"/>"##,
        fmt(width),
        fmt(height)
    );
    for prim in prims {
        match prim {
            Prim::Path {
                d,
                fill,
                stroke,
                width: sw,
                dash,
                tx,
                ty,
            } => {
                let transform = if tx.abs() > 0.001 || ty.abs() > 0.001 {
                    format!(r#" transform="translate({},{})""#, fmt(*tx), fmt(*ty))
                } else {
                    String::new()
                };
                let _ = write!(
                    svg,
                    r#"<path d="{}" fill="{}"{transform}"#,
                    d,
                    fill.as_deref().unwrap_or("none")
                );
                if let Some(stroke) = stroke {
                    let _ = write!(
                        svg,
                        r#" stroke="{}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round""#,
                        stroke,
                        fmt(*sw)
                    );
                }
                if let Some(dash) = dash {
                    let _ = write!(
                        svg,
                        r#" stroke-dasharray="{}""#,
                        dash.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")
                    );
                }
                let _ = writeln!(svg, "/>");
            }
            Prim::Rect {
                x,
                y,
                w,
                h,
                rx,
                fill,
                fill_opacity,
                stroke,
                stroke_width,
                dash,
            } => {
                let _ = write!(
                    svg,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{}""#,
                    fmt(*x),
                    fmt(*y),
                    fmt(*w),
                    fmt(*h),
                    fmt(*rx),
                    fill
                );
                if *fill_opacity < 0.999 {
                    let _ = write!(svg, r#" fill-opacity="{}""#, fmt(*fill_opacity));
                }
                if let Some(stroke) = stroke {
                    let _ = write!(
                        svg,
                        r#" stroke="{}" stroke-width="{}""#,
                        stroke,
                        fmt(*stroke_width)
                    );
                }
                if let Some(dash) = dash {
                    let _ = write!(
                        svg,
                        r#" stroke-dasharray="{}""#,
                        dash.iter().map(|v| fmt(*v)).collect::<Vec<_>>().join(" ")
                    );
                }
                let _ = writeln!(svg, "/>");
            }
            Prim::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
                stroke_width,
            } => {
                let _ = write!(
                    svg,
                    r#"<circle cx="{}" cy="{}" r="{}" fill="{}""#,
                    fmt(*cx),
                    fmt(*cy),
                    fmt(*r),
                    fill
                );
                if let Some(stroke) = stroke {
                    let _ = write!(
                        svg,
                        r#" stroke="{}" stroke-width="{}""#,
                        stroke,
                        fmt(*stroke_width)
                    );
                }
                let _ = writeln!(svg, "/>");
            }
            Prim::Text {
                x,
                y,
                text,
                size,
                fill,
                mono,
                bold,
                italic,
                anchor,
            } => {
                let _ = write!(
                    svg,
                    r#"<text x="{}" y="{}" font-family="{}" font-size="{}" fill="{}" text-anchor="{}""#,
                    fmt(*x),
                    fmt(*y),
                    esc(if *mono { MONO } else { SANS }),
                    fmt(*size),
                    fill,
                    anchor
                );
                if *bold {
                    let _ = write!(svg, r#" font-weight="700""#);
                }
                if *italic {
                    let _ = write!(svg, r#" font-style="italic""#);
                }
                let _ = writeln!(svg, ">{}</text>", esc(text));
            }
        }
    }
    let _ = writeln!(svg, "</svg>");
    svg
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use crate::parser::{Flags, parse};

    fn diagram(pattern: &str) -> Diagram {
        let ast = parse(pattern, Flags::default()).unwrap();
        build_diagram(&ast)
    }

    #[test]
    fn simple_literal_diagram_has_expected_structure() {
        let d = diagram("hello");
        assert!(d.width >= 420.0);
        assert!(d.height >= 184.0);
        assert!(d.svg.starts_with("<svg"));
        assert!(d.svg.contains("hello") || (d.svg.contains(">h<") && d.svg.contains(">o<")));
        assert!(d.svg.contains("<circle"));
        assert!(!d.svg.contains("NaN"));
    }

    #[test]
    fn alternation_repeats_groups_and_anchors_render() {
        for pattern in [
            r"^(?<year>\d{4})-(?P<month>\d{2})-(?<day>\d{2})$",
            r"(?:cat|dog|fox)+?",
            r"(?=foo)(?!bar)(?<=baz)(?<!qux)(?>atomic)(\w+)\1",
            r"[a-zA-Z0-9_.-]+@[a-z]+\.[a-z]{2,}",
            r"(?i:hello)\s+#[^\n]*",
            r"(?R)|(?(1)a|b)|\k<name>|(?P=name)",
            r"a{2,5}b{0,}c?d+e*",
            r"",
        ] {
            let d = diagram(pattern);
            assert!(d.width >= 420.0, "{pattern}");
            assert!(d.width.is_finite() && d.height.is_finite(), "{pattern}");
            assert!(!d.svg.contains("NaN"), "{pattern}");
            assert!(d.svg.ends_with("</svg>\n"), "{pattern}");
        }
    }

    #[test]
    fn group_labels_and_quantifier_captions_are_present() {
        let svg = diagram(r"(?<word>[a-z]+)-(\d{4})").svg;
        assert!(svg.contains("Group 1 · word"));
        assert!(svg.contains("Group 2"));
        assert!(!svg.contains("1 or more"));
        assert!(svg.contains("4 times"));
        assert!(svg.contains("One of"));
    }

    #[test]
    fn svg_escapes_special_characters() {
        let svg = diagram(r#"[<>&'"]"#).svg;
        assert!(svg.contains("&lt;"));
        assert!(svg.contains("&amp;"));
        assert!(svg.contains("&gt;"));
    }

    #[test]
    fn chinese_diagram_localizes_captions_and_keeps_syntax() {
        let ast = parse(r"^(?<year>\d{4})-(?:[a-z]|b)+$", Flags::default()).unwrap();
        let diagram = build_diagram_language(&ast, Language::Chinese);
        assert!(diagram.svg.contains("捕获组 1 · year"));
        assert!(diagram.svg.contains("任选其一"));
        assert!(diagram.svg.contains("一个数字"));
        assert!(diagram.svg.contains("4 次"));
        assert!(!diagram.svg.contains("1 次或更多"));
        assert!(diagram.svg.contains("起点"));
        assert!(diagram.svg.contains("Microsoft YaHei"));
        // Regex glyphs always stay literal even when captions are Chinese.
        assert!(diagram.svg.contains(">\\d<") || diagram.svg.contains(">\\<"));
        assert!(!diagram.svg.contains("NaN"));
        assert!(diagram.svg.contains("aria-label=\"正则表达式图示\""));

        let look = parse(r"(?=foo)(?!bar)(?<=baz)(?>qux)\1", Flags::default()).unwrap();
        let svg = build_diagram_language(&look, Language::Chinese).svg;
        assert!(svg.contains("正向先行断言"));
        assert!(svg.contains("负向先行断言"));
        assert!(svg.contains("正向后行断言"));
        assert!(svg.contains("原子组"));
        assert!(svg.contains("反向引用"));
    }

    #[test]
    fn char_classes_expand_and_explicit_repeat_counts_sit_below_the_arc() {
        let svg = diagram(r"[a-zA-Z0-9._%+-]+@[a-zA-Z]{2,}").svg;
        assert!(svg.contains(">a - z<"));
        assert!(svg.contains(">A - Z<"));
        assert!(svg.contains(">0 - 9<"));
        assert!(!svg.contains("[a-zA-Z0-9._%+-]"));
        assert!(svg.contains("2+ times"));
        assert!(!svg.contains("1 or more"));

        let chinese = build_diagram_language(
            &parse(r"[a-zA-Z]{2,}", Flags::default()).unwrap(),
            Language::Chinese,
        );
        assert!(chinese.svg.contains("至少 2 次"));
        assert!(chinese.svg.contains(">a - z<"));
        assert!(!chinese.svg.contains("[a-zA-Z]"));
    }

    #[test]
    fn highlighted_diagram_marks_active_atoms_and_accept_state() {
        let ast = parse("hel{2}o", Flags::default()).unwrap();
        let base = build_diagram(&ast);
        assert!(
            !base
                .svg
                .contains(&format!(r#"stroke="{}""#, STEP_MARKER_COLOR))
        );
        let mid = build_diagram_highlighted(&ast, Language::English, &[2], false);
        assert!(
            mid.svg
                .contains(&format!(r#"stroke="{}""#, STEP_MARKER_COLOR))
        );
        assert!(
            !mid.svg
                .contains(&format!(r#"fill="{}""#, STEP_MARKER_COLOR))
        );
        let done = build_diagram_highlighted(&ast, Language::English, &[], true);
        assert!(
            done.svg
                .contains(&format!(r#"fill="{}""#, STEP_MARKER_COLOR))
        );
        assert!(
            !done
                .svg
                .contains(&format!(r#"stroke="{}""#, STEP_MARKER_COLOR))
        );
    }

    #[test]
    fn atom_hits_follow_the_same_leaf_order_as_the_stepper() {
        let flags = Flags::default();
        let literal = parse("hel{2}o", flags).unwrap();
        let literal_hits = layout(&literal, Language::English).hits;
        assert_eq!(literal_hits.len(), 4);
        // Inside the shared `he` box the marker jumps to the boundary before
        // `e` (after `h`), rather than sitting through the middle of `e`.
        let h_width = text_width("h", 13.0, true);
        assert!((literal_hits[1].x - (literal_hits[0].x + h_width)).abs() < 0.01);
        let comment = parse("a(?#ignored)b", flags).unwrap();
        let hits = layout(&comment, Language::English).hits;
        assert_eq!(hits.len(), 2);
        assert!(hits[0].x < hits[1].x);
        let empty = parse("", flags).unwrap();
        assert!(layout(&empty, Language::English).hits.is_empty());
    }
}
