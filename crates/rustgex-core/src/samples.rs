use crate::language::Language;
use crate::parser::{Flags, Flavor};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Web,
    Data,
    Numbers,
    Programming,
    Dates,
}

impl Category {
    pub fn name(self) -> &'static str {
        match self {
            Category::Web => "Web",
            Category::Data => "Data validation",
            Category::Numbers => "Numbers",
            Category::Programming => "Programming",
            Category::Dates => "Dates & time",
        }
    }

    pub fn localized_name(self, language: Language) -> &'static str {
        language.text(
            self.name(),
            match self {
                Category::Web => "Web",
                Category::Data => "数据校验",
                Category::Numbers => "数字",
                Category::Programming => "编程",
                Category::Dates => "日期与时间",
            },
        )
    }
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    pub title_zh: &'static str,
    pub description_zh: &'static str,
    pub category: Category,
    pub pattern: &'static str,
    pub flavor: Flavor,
    pub flags: Flags,
    pub test: &'static str,
    pub start_at: usize,
}

impl Sample {
    pub fn flags_text(&self) -> String {
        self.flags.enabled_chars(self.flavor).into_iter().collect()
    }

    pub fn localized_title(&self, language: Language) -> &'static str {
        language.text(self.title, self.title_zh)
    }

    pub fn localized_description(&self, language: Language) -> &'static str {
        language.text(self.description, self.description_zh)
    }
}

#[allow(clippy::too_many_arguments)]
fn with_prefix(
    id: &'static str,
    title: &'static str,
    description: &'static str,
    category: Category,
    pattern: &'static str,
    flavor: Flavor,
    flags: Flags,
    prefix: &'static str,
    example: &'static str,
    suffix: &'static str,
) -> Sample {
    let test: &'static str = Box::leak(format!("{prefix}{example}{suffix}").into_boxed_str());
    Sample {
        id,
        title,
        description,
        title_zh: title,
        description_zh: description,
        category,
        pattern,
        flavor,
        flags,
        test,
        // Like Debuggex, every example opens with the START knob at position
        // zero. The test string may still contain a match later in the text;
        // the user drags START there to inspect it.
        start_at: 0,
    }
}

/// Build an example that carries both English and Simplified Chinese copy.
macro_rules! localized_sample {
    (
        $id:expr, $title:expr, $title_zh:expr, $desc:expr, $desc_zh:expr,
        $($rest:expr),+ $(,)?
    ) => {{
        let mut sample = with_prefix($id, $title, $desc, $($rest),+);
        sample.title_zh = $title_zh;
        sample.description_zh = $desc_zh;
        sample
    }};
}

/// A compact offline library inspired by Debuggex's example collection.
pub fn samples() -> Vec<Sample> {
    let plain = Flags::default();
    let i = Flags {
        ignore_case: true,
        ..Default::default()
    };
    let x = Flags {
        ignore_whitespace: true,
        ..Default::default()
    };
    let m = Flags {
        multiline: true,
        ..Default::default()
    };
    vec![
        localized_sample!(
            "email",
            "Email address",
            "电子邮箱地址",
            "Practical address matcher — try changing the domain.",
            "实用的邮箱匹配表达式——试着修改域名看看。",
            Category::Web,
            r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}",
            Flavor::JavaScript,
            plain,
            "Contact: ",
            "hello.rust@example.com",
            " for support.",
        ),
        localized_sample!(
            "url",
            "HTTP URL",
            "HTTP 网址",
            "Scheme, host, optional port and path. The x flag lets the pattern breathe.",
            "协议、主机、可选端口与路径。x 标志让正则更易读。",
            Category::Web,
            r"(?x)
https?://                    # scheme
(?:[\w-]+\.)+[a-z]{2,}       # host
(?::\d{2,5})?                # optional port
(?:/[^\s]*)?                 # optional path",
            Flavor::Python,
            x,
            "Docs: ",
            "https://debuggex.com/patterns/42",
            " — saved.",
        ),
        localized_sample!(
            "ipv4",
            "IPv4 address",
            "IPv4 地址",
            "Each octet is validated from 0 to 255.",
            "每个八位组都经过 0–255 的范围校验。",
            Category::Web,
            r"\b(?:(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\.){3}(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)\b",
            Flavor::JavaScript,
            plain,
            "gateway ",
            "192.168.1.42",
            " is online",
        ),
        localized_sample!(
            "quoted",
            "Quoted string",
            "带引号的字符串",
            "Escaped quotes and backslashes inside a double-quoted literal.",
            "双引号字面量中的转义引号与反斜杠。",
            Category::Programming,
            r#""(?:\\.|[^"\\])*""#,
            Flavor::JavaScript,
            plain,
            "let title = ",
            r#""Hello, \"Rust\"!""#,
            ";",
        ),
        localized_sample!(
            "duplicate",
            "Repeated word",
            "连续重复的单词",
            "Backreference catches a word repeated twice in a row.",
            "用反向引用捕获紧接着重复出现的同一个单词。",
            Category::Programming,
            r"\b(?P<word>[A-Za-z]+)\s+(?P=word)\b",
            Flavor::Python,
            i,
            "Say: ",
            "is is a repeated word.",
            "",
        ),
        localized_sample!(
            "tag",
            "HTML opening tag",
            "HTML 开始标签",
            "Named groups for the tag name and its attributes.",
            "用命名组分别捕获标签名和属性。",
            Category::Web,
            r#"<(?<tag>[a-zA-Z][\w-]*)(?<attrs>(?:\s+[\w:-]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+))?)*)\s*/?>"#,
            Flavor::Pcre,
            plain,
            "Markup: ",
            r#"<a href="https://example.com" title="Docs">"#,
            " link",
        ),
        localized_sample!(
            "isbn",
            "ISBN-13",
            "ISBN-13 书号",
            "The 978 / 979 prefix followed by ten digits or dashes.",
            "以 978 或 979 开头，后接十位数字或连字符。",
            Category::Data,
            r"\b97[89](?:-?\d){10}\b",
            Flavor::JavaScript,
            plain,
            "ISBN ",
            "978-0-13-110362-7",
            " (print)",
        ),
        localized_sample!(
            "hexcolor",
            "Hex colour",
            "十六进制颜色",
            "Three or six hexadecimal digits after a hash.",
            "# 号后面的三位或六位十六进制数字。",
            Category::Programming,
            r"#(?:[0-9a-fA-F]{3}){1,2}\b",
            Flavor::JavaScript,
            plain,
            "color: ",
            "#4f8fd7",
            ";",
        ),
        localized_sample!(
            "card",
            "Payment card (groups of four)",
            "银行卡号（四位分组）",
            "A layout-oriented card check; use Luhn for real validation.",
            "按版面分组的卡号检查；真正校验请使用 Luhn 算法。",
            Category::Data,
            r"\b(?:\d{4}[ -]?){3}\d{4}\b",
            Flavor::JavaScript,
            plain,
            "card: ",
            "4242 4242 4242 4242",
            " expires soon",
        ),
        localized_sample!(
            "number-0-255",
            "Number from 0 to 255",
            "0 到 255 的整数",
            "The same octet logic as the IPv4 example, standalone.",
            "与 IPv4 示例相同的八位组校验，单独使用。",
            Category::Numbers,
            r"^(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)$",
            Flavor::JavaScript,
            plain,
            "",
            "255",
            "",
        ),
        localized_sample!(
            "integer",
            "Signed integer",
            "带符号整数",
            "Optional sign, thousand separators and optional decimals.",
            "可选正负号、千位分隔符与可选小数。",
            Category::Numbers,
            r"^[+-]?(?:\d{1,3}(?:,\d{3})+|\d+)(?:\.\d+)?$",
            Flavor::JavaScript,
            plain,
            "",
            "-12,480.75",
            "",
        ),
        localized_sample!(
            "semver",
            "Semantic version",
            "语义化版本号",
            "major.minor.patch with an optional pre-release suffix.",
            "主版本.次版本.修订号，可带预发布后缀。",
            Category::Programming,
            r"^(?<major>0|[1-9]\d*)\.(?<minor>0|[1-9]\d*)\.(?<patch>0|[1-9]\d*)(?:-(?<pre>[0-9A-Za-z.-]+))?$",
            Flavor::Pcre,
            plain,
            "",
            "2.14.0-beta.1",
            "",
        ),
        localized_sample!(
            "date",
            "ISO date",
            "ISO 日期",
            "Named groups for year, month and day.",
            "用命名组分别捕获年、月、日。",
            Category::Dates,
            r"(?<year>\d{4})-(?<month>\d{2})-(?<day>\d{2})",
            Flavor::JavaScript,
            plain,
            "release ",
            "2026-12-23",
            " stable",
        ),
        localized_sample!(
            "time",
            "24-hour time",
            "24 小时制时间",
            "HH:MM with optional seconds.",
            "HH:MM，可选择包含秒。",
            Category::Dates,
            r"^(?:[01]\d|2[0-3]):[0-5]\d(?::[0-5]\d)?$",
            Flavor::JavaScript,
            plain,
            "",
            "23:59:59",
            "",
        ),
        localized_sample!(
            "logline",
            "Structured log line",
            "结构化日志行",
            "Multiline anchors and named fields make this easy to adapt.",
            "多行锚点配合命名字段，便于按需调整。",
            Category::Programming,
            r"^(?<level>INFO|WARN|ERROR)\s+(?<time>\d{2}:\d{2}:\d{2})\s+\[(?<module>[^\]]+)\]\s+(?<message>.*)$",
            Flavor::Python,
            m,
            "",
            "ERROR 09:42:17 [engine] pattern compiled",
            "",
        ),
        localized_sample!(
            "password",
            "Strong password rule",
            "强密码规则",
            "Lookaheads require an uppercase, lowercase, digit and symbol.",
            "用先行断言要求同时包含大写字母、小写字母、数字和符号。",
            Category::Web,
            r"^(?=.*[A-Z])(?=.*[a-z])(?=.*\d)(?=.*[^\w\s]).{8,}$",
            Flavor::Pcre,
            plain,
            "",
            "Regex!2026",
            "",
        ),
        localized_sample!(
            "markdown-link",
            "Markdown link",
            "Markdown 链接",
            "Captures the label and destination in one pass.",
            "一次捕获链接文字和目标地址。",
            Category::Programming,
            r#"\[(?<label>[^\]]+)\]\((?<href>[^)\s]+)(?:\s+"(?<title>[^"]*)")?\)"#,
            Flavor::Python,
            plain,
            "See ",
            "[Debuggex](https://www.debuggex.com/ \"Visual regex\")",
            " for details.",
        ),
        localized_sample!(
            "filename",
            "Source file name",
            "源代码文件名",
            "Letters, digits, underscores and hyphens followed by an extension.",
            "由字母、数字、下划线和连字符组成，并带扩展名。",
            Category::Programming,
            r"[\w-]+\.(?:rs|toml|md|py|js|ts|json|svg)\b",
            Flavor::JavaScript,
            plain,
            "Editing ",
            "regex_engine.rs",
            " now",
        ),
    ]
}

pub fn sample_by_id(id: &str) -> Option<Sample> {
    samples().into_iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;
    use crate::matcher::{evaluate, evaluate_all};

    #[test]
    fn every_sample_starts_at_zero_and_matches_within_its_example() {
        let list = samples();
        assert!(list.len() >= 15);
        let mut ids = std::collections::HashSet::new();
        for s in list {
            assert!(ids.insert(s.id), "duplicate sample id {}", s.id);
            assert_eq!(s.start_at, 0, "sample {} must open at START 0", s.id);
            let matches = evaluate_all(s.pattern, s.flavor, s.flags, s.test)
                .unwrap_or_else(|e| panic!("sample {} failed to compile: {e}", s.id));
            let first = matches
                .iter()
                .find(|m| !m.text.is_empty())
                .unwrap_or_else(|| {
                    panic!(
                        "sample {} ({}) has no match in {:?}",
                        s.id, s.pattern, s.test
                    )
                });
            // Anchored matching at that later position still works; only the
            // initial START position is zero instead of the curated offset.
            let anchored = evaluate(s.pattern, s.flavor, s.flags, s.test, first.start)
                .unwrap()
                .unwrap_or_else(|| panic!("sample {} lost its anchored match", s.id));
            assert_eq!(anchored.text, first.text);
        }
    }

    #[test]
    fn every_sample_has_complete_bilingual_metadata() {
        for sample in samples() {
            assert!(!sample.title_zh.is_empty(), "{}", sample.id);
            assert!(!sample.description_zh.is_empty(), "{}", sample.id);
            assert_ne!(sample.title, sample.title_zh, "{}", sample.id);
            assert_ne!(sample.description, sample.description_zh, "{}", sample.id);
            assert_ne!(
                sample.localized_title(Language::Chinese),
                sample.localized_title(Language::English)
            );
            assert_ne!(
                sample.localized_description(Language::Chinese),
                sample.localized_description(Language::English)
            );
        }
        assert_eq!(Category::Data.localized_name(Language::Chinese), "数据校验");
        assert_eq!(Category::Web.localized_name(Language::English), "Web");
    }
}
