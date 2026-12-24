use serde::{Deserialize, Serialize};

/// Interface and visualisation language. Regex syntax itself is never
/// translated: patterns, flags, sample test data and code remain untouched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    English,
    Chinese,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::Chinese];

    /// Label shown in the compact language switch.
    pub fn switch_label(self) -> &'static str {
        match self {
            Language::English => "EN",
            Language::Chinese => "中文",
        }
    }

    /// HTML/Bcp-47-style tag useful for accessibility and documentation.
    pub fn tag(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Chinese => "zh-CN",
        }
    }

    pub fn is_chinese(self) -> bool {
        matches!(self, Language::Chinese)
    }

    /// Pick a static string in the active language.
    pub fn text<'a>(self, english: &'a str, chinese: &'a str) -> &'a str {
        match self {
            Language::English => english,
            Language::Chinese => chinese,
        }
    }

    /// Pick an owned string (usually a formatted message).
    pub fn choose(self, english: impl Into<String>, chinese: impl Into<String>) -> String {
        match self {
            Language::English => english.into(),
            Language::Chinese => chinese.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_tags_and_helpers_are_stable() {
        assert_eq!(Language::default(), Language::English);
        assert_eq!(Language::English.switch_label(), "EN");
        assert_eq!(Language::Chinese.switch_label(), "中文");
        assert_eq!(Language::Chinese.tag(), "zh-CN");
        assert_eq!(Language::Chinese.text("Load", "加载"), "加载");
        assert_eq!(
            Language::English.choose("a".to_string(), "b".to_string()),
            "a"
        );
    }

    #[test]
    fn serde_uses_short_lowercase_names() {
        assert_eq!(
            serde_json::to_string(&Language::Chinese).unwrap(),
            "\"chinese\""
        );
        assert_eq!(
            serde_json::from_str::<Language>("\"english\"").unwrap(),
            Language::English
        );
    }
}
