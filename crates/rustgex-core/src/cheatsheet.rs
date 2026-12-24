use crate::language::Language;
use crate::parser::Flavor;

#[derive(Clone, Copy, Debug)]
pub struct CheatItem {
    pub syntax: &'static str,
    pub meaning: &'static str,
    pub meaning_zh: &'static str,
}

impl CheatItem {
    pub fn localized_meaning(&self, language: Language) -> &'static str {
        language.text(self.meaning, self.meaning_zh)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CheatSection {
    pub title: &'static str,
    pub title_zh: &'static str,
    pub subtitle: &'static str,
    pub subtitle_zh: &'static str,
    pub items: &'static [CheatItem],
}

impl CheatSection {
    pub fn localized_title(&self, language: Language) -> &'static str {
        language.text(self.title, self.title_zh)
    }

    pub fn localized_subtitle(&self, language: Language) -> &'static str {
        language.text(self.subtitle, self.subtitle_zh)
    }
}

macro_rules! item {
    ($syntax:expr, $meaning:expr, $meaning_zh:expr) => {
        CheatItem {
            syntax: $syntax,
            meaning: $meaning,
            meaning_zh: $meaning_zh,
        }
    };
}

const BASICS: &[CheatItem] = &[
    item!(
        ".",
        "Any character except a line break (unless s is on)",
        "除换行符以外的任意字符（开启 s 后包含换行）"
    ),
    item!(
        "[abx-z]",
        "One character: a, b, or a character from x to z",
        "匹配一个字符：a、b，或 x–z 范围内的字符"
    ),
    item!(
        "[^abx-z]",
        "One character that is not in the class",
        "匹配一个不属于该集合的字符"
    ),
    item!(
        "a|b",
        "Either a or b — alternation",
        "匹配 a 或 b——分支选择"
    ),
    item!(
        "(...)",
        "Capturing group; referenced as Group 1, 2, …",
        "捕获组，可引用为第 1、2……组"
    ),
    item!(
        "(?:...)",
        "Non-capturing group — group without a capture",
        "非捕获分组——只分组、不捕获"
    ),
    item!(
        "(?<name>...)",
        "Named capturing group (also (?P<name>...) in Python/PCRE)",
        "命名捕获组（Python/PCRE 也写作 (?P<name>...)）"
    ),
    item!(
        "\\",
        "Escapes the next character, or starts a shorthand below",
        "转义下一个字符，或开始下方的简写"
    ),
];

const QUANTIFIERS: &[CheatItem] = &[
    item!("a?", "Zero or one a (optional)", "零次或一次 a（可选）"),
    item!("a*", "Zero or more a's, greedy", "零次或多次 a，贪婪"),
    item!("a+", "One or more a's, greedy", "一次或多次 a，贪婪"),
    item!("a{4}", "Exactly four a's", "恰好 4 个 a"),
    item!(
        "a{4,8}",
        "Between 4 and 8 a's, inclusive",
        "4 到 8 个 a（含两端）"
    ),
    item!("a{9,}", "Nine or more a's", "9 个或更多 a"),
    item!(
        "a*?",
        "Lazy: match as few as possible",
        "惰性：尽可能少地匹配"
    ),
    item!(
        "a*+",
        "Possessive (PCRE): never give characters back",
        "占有量词（PCRE）：匹配后不回溯让出字符"
    ),
];

const SHORTHANDS: &[CheatItem] = &[
    item!(
        "\\d  \\D",
        "A digit  /  a non-digit",
        "一个数字 / 一个非数字"
    ),
    item!(
        "\\w  \\W",
        "A word character [A-Za-z0-9_]  /  non-word character",
        "单词字符 [A-Za-z0-9_] / 非单词字符"
    ),
    item!(
        "\\s  \\S",
        "Whitespace  /  non-whitespace",
        "空白字符 / 非空白字符"
    ),
    item!(
        "\\n  \\r  \\t",
        "Newline, carriage return, tab",
        "换行、回车、制表符"
    ),
    item!(
        "\\x41  \\u0041",
        "Character with the given hexadecimal code",
        "指定十六进制编码对应的字符"
    ),
    item!(
        "\\p{L}",
        "Unicode letter (flavour dependent)",
        "Unicode 字母（取决于正则风味）"
    ),
    item!(
        "\\1  \\k<name>",
        "Backreference to an earlier capturing group",
        "反向引用之前的捕获组"
    ),
    item!(
        "\\Q...\\E",
        "Quote everything in between literally (PCRE)",
        "将其中的内容全部按字面量匹配（PCRE）"
    ),
];

const ANCHORS: &[CheatItem] = &[
    item!(
        "^  $",
        "Start / end of text — or of each line with m",
        "文本开头 / 结尾；开启 m 后匹配每一行的开头 / 结尾"
    ),
    item!(
        "\\b  \\B",
        "Word boundary  /  not a word boundary",
        "词边界 / 非词边界"
    ),
    item!(
        "\\A  \\z",
        "Absolute start / end of the input",
        "输入的开头 / 结尾"
    ),
    item!(
        "\\Z",
        "End of input, or before a final line break",
        "输入结尾，或末尾换行之前"
    ),
    item!(
        "\\G",
        "Start of the current match / slider position (PCRE)",
        "当前匹配的起点 / 滑块位置（PCRE）"
    ),
];

const LOOKAROUND: &[CheatItem] = &[
    item!(
        "(?=...)",
        "Positive lookahead — what follows must match",
        "正向先行断言——后面的内容必须匹配"
    ),
    item!(
        "(?!...)",
        "Negative lookahead — what follows must not match",
        "负向先行断言——后面的内容不能匹配"
    ),
    item!(
        "(?<=...)",
        "Positive lookbehind — what precedes must match",
        "正向后行断言——前面的内容必须匹配"
    ),
    item!(
        "(?<!...)",
        "Negative lookbehind — what precedes must not match",
        "负向后行断言——前面的内容不能匹配"
    ),
    item!(
        "(?>...)",
        "Atomic group: once matched, never backtrack into it",
        "原子组：一旦匹配，就不再回溯进入"
    ),
    item!(
        "(?i:...)",
        "Scoped inline flags, applied only inside this group",
        "局部内联标志，仅对这个分组生效"
    ),
];

const FLAG_ROWS: &[CheatItem] = &[
    item!("i", "Ignore case", "忽略大小写"),
    item!(
        "m",
        "^ and $ also match at line breaks",
        "^ 和 $ 也匹配换行处"
    ),
    item!("s", ". matches newline", ". 可以匹配换行符"),
    item!(
        "x",
        "Ignore whitespace and # comments in the pattern (Python, PCRE)",
        "忽略正则中的空白与 # 注释（Python、PCRE）"
    ),
];

const SECTIONS: &[CheatSection] = &[
    CheatSection {
        title: "Characters & groups",
        title_zh: "字符与分组",
        subtitle: "Atoms and grouping",
        subtitle_zh: "原子与分组",
        items: BASICS,
    },
    CheatSection {
        title: "Quantifiers",
        title_zh: "量词",
        subtitle: "How many times",
        subtitle_zh: "重复次数",
        items: QUANTIFIERS,
    },
    CheatSection {
        title: "Shorthand escapes",
        title_zh: "简写转义",
        subtitle: "Character classes in two keystrokes",
        subtitle_zh: "两个按键表示字符类",
        items: SHORTHANDS,
    },
    CheatSection {
        title: "Anchors & boundaries",
        title_zh: "锚点与边界",
        subtitle: "Zero-width assertions",
        subtitle_zh: "零宽断言",
        items: ANCHORS,
    },
    CheatSection {
        title: "Lookaround & modifiers",
        title_zh: "环视与修饰",
        subtitle: "Inspect without consuming",
        subtitle_zh: "只检查、不消耗字符",
        items: LOOKAROUND,
    },
    CheatSection {
        title: "Flags",
        title_zh: "标志",
        subtitle: "Whole-pattern switches",
        subtitle_zh: "整条正则的开关",
        items: FLAG_ROWS,
    },
];

pub fn cheatsheet(_flavor: Flavor) -> &'static [CheatSection] {
    SECTIONS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_cheatsheet_is_complete_and_uses_real_translations() {
        let sections = cheatsheet(Flavor::JavaScript);
        assert_eq!(sections.len(), 6);
        for section in sections {
            assert!(!section.title_zh.is_empty());
            assert!(!section.subtitle_zh.is_empty());
            assert_ne!(section.title, section.title_zh);
            for item in section.items {
                assert!(!item.meaning_zh.is_empty(), "{}", item.syntax);
                assert_ne!(item.meaning, item.meaning_zh, "{}", item.syntax);
            }
        }
        assert_eq!(sections[0].localized_title(Language::Chinese), "字符与分组");
        assert_eq!(
            sections[1].items[0].localized_meaning(Language::Chinese),
            "零次或一次 a（可选）"
        );
        assert_eq!(
            sections[1].items[0].localized_meaning(Language::English),
            "Zero or one a (optional)"
        );
    }
}
