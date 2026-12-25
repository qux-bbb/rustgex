use anyhow::{Context as _, Result, anyhow};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rustgex_core::{Flags, Flavor, Language, sample_by_id};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const SHARE_PREFIX: &str = "rustgex://open?d=";
pub const SHARE_HTTP_PREFIX: &str = "https://rustgex.local/open?d=";

/// Find a rustgex share link even when it is wrapped in the old terminal
/// command, quotes, angle brackets or surrounding chat text. The payload is
/// unpadded URL-safe base64, so the link ends at the first character outside
/// that alphabet.
pub fn extract_share_link(text: &str) -> Option<&str> {
    [SHARE_PREFIX, SHARE_HTTP_PREFIX]
        .into_iter()
        .find_map(|prefix| {
            let start = text.find(prefix)?;
            let payload = &text[start + prefix.len()..];
            let payload_len = payload
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
                .unwrap_or(payload.len());
            (payload_len > 0).then(|| &text[start..start + prefix.len() + payload_len])
        })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Document {
    pub version: u32,
    pub title: String,
    pub description: String,
    pub pattern: String,
    pub test: String,
    pub flavor: Flavor,
    pub flags: Flags,
    /// Legacy anchor field. START is transient editor state like Debuggex's
    /// `startAt` (reset to zero on load and not written to history/share
    /// links), so this is read from older files for compatibility but never
    /// serialized again. The editor ignores it when loading any document.
    #[serde(default, skip_serializing)]
    pub start_at: usize,
    /// Interface language preference. `None` means "not specified" so older
    /// documents and shared links keep working without overriding the UI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<Language>,
    /// Library example this document came from, used to refresh localized
    /// titles and descriptions when the user switches languages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample_id: Option<String>,
}

impl Default for Document {
    fn default() -> Self {
        if let Some(s) = sample_by_id("date") {
            Self {
                version: 1,
                title: s.title.to_string(),
                description: s.description.to_string(),
                pattern: s.pattern.to_string(),
                test: s.test.to_string(),
                flavor: s.flavor,
                flags: s.flags,
                start_at: s.start_at,
                language: None,
                sample_id: None,
            }
        } else {
            Self {
                version: 1,
                title: "Untitled Regex".to_string(),
                description: "No description".to_string(),
                pattern: String::new(),
                test: String::new(),
                flavor: Flavor::JavaScript,
                flags: Flags::default(),
                start_at: 0,
                language: None,
                sample_id: None,
            }
        }
    }
}

impl Document {
    pub fn from_sample(sample: &rustgex_core::Sample) -> Self {
        Self {
            version: 1,
            title: sample.title.to_string(),
            description: sample.description.to_string(),
            pattern: sample.pattern.to_string(),
            test: sample.test.to_string(),
            flavor: sample.flavor,
            flags: sample.flags,
            start_at: sample.start_at,
            language: None,
            sample_id: Some(sample.id.to_string()),
        }
    }

    pub fn share_link(&self) -> String {
        let json = serde_json::to_vec(self).unwrap_or_default();
        format!("{SHARE_PREFIX}{}", URL_SAFE_NO_PAD.encode(json))
    }

    pub fn from_share_link(link: &str) -> Result<Self> {
        let link = extract_share_link(link).ok_or_else(|| anyhow!("Not a rustgex share link"))?;
        let payload = link
            .strip_prefix(SHARE_PREFIX)
            .or_else(|| link.strip_prefix(SHARE_HTTP_PREFIX))
            .ok_or_else(|| anyhow!("Not a rustgex share link"))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(payload.trim())
            .context("Share link payload is not valid base64")?;
        let doc: Document = serde_json::from_slice(&bytes)
            .context("Share link does not contain a rustgex document")?;
        Ok(doc)
    }

    /// Load a document from CLI (`--open path-or-link`), or restore the last
    /// interactive session, or fall back to the showcase ISO-date example.
    pub fn initial() -> Self {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let session = Self::load_session();
        if let Some(pos) = args.iter().position(|a| a == "--open" || a == "-o")
            && let Some(target) = args.get(pos + 1)
            && let Ok(mut doc) = Self::open_target(target)
        {
            if doc.language.is_none() {
                doc.language = session.as_ref().and_then(|s| s.language);
            }
            return doc;
        }
        session.unwrap_or_default()
    }

    pub fn open_target(target: &str) -> Result<Self> {
        let trimmed = target.trim();
        if extract_share_link(trimmed).is_some() {
            return Self::from_share_link(trimmed);
        }
        let text = std::fs::read_to_string(trimmed)
            .with_context(|| format!("Could not read {trimmed}"))?;
        if text.trim_start().starts_with('{') {
            Ok(serde_json::from_str(&text)?)
        } else {
            Self::from_share_link(&text)
        }
    }

    pub fn sanitize(mut self) -> Self {
        self.version = 1;
        if self.title.trim().is_empty() {
            self.title = "Untitled Regex".to_string();
        }
        if self.description.trim().is_empty() {
            self.description = "No description".to_string();
        }
        let count = self.test.chars().count();
        if self.start_at > count {
            self.start_at = count;
        }
        for def in self.flavor.flags() {
            if !matches!(
                def.token,
                "ignore_case" | "multiline" | "dotall" | "ignore_whitespace"
            ) {
                self.flags.set(def.token, false);
            }
        }
        if self.flavor == Flavor::JavaScript {
            self.flags.ignore_whitespace = false;
        }
        self
    }

    pub fn file_name(&self) -> String {
        let mut slug: String = self
            .title
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect();
        while slug.contains("--") {
            slug = slug.replace("--", "-");
        }
        let slug = slug.trim_matches('-').to_string();
        if slug.is_empty() {
            "regex".to_string()
        } else {
            slug
        }
    }

    fn data_dir() -> Option<PathBuf> {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            Some(PathBuf::from(appdata).join("rustgex"))
        } else {
            std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").join("rustgex"))
        }
    }

    pub fn session_path() -> Option<PathBuf> {
        Self::data_dir().map(|d| d.join("session.json"))
    }

    pub fn load_session() -> Option<Self> {
        let path = Self::session_path()?;
        let data = std::fs::read_to_string(path).ok()?;
        serde_json::from_str::<Document>(&data)
            .ok()
            .map(Self::sanitize)
    }

    pub fn save_session(&self) {
        let Some(path) = Self::session_path() else {
            return;
        };
        if let Some(parent) = path.parent()
            && std::fs::create_dir_all(parent).is_err()
        {
            return;
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_link_roundtrip() {
        let doc = Document {
            pattern: r"(?<word>\w+)".to_string(),
            title: "A/B test".to_string(),
            ..Document::default()
        };
        let link = doc.share_link();
        assert!(link.starts_with(SHARE_PREFIX));
        let back = Document::from_share_link(&link).unwrap();
        assert_eq!(back.pattern, doc.pattern);
        assert_eq!(back.flags, doc.flags);
    }

    #[test]
    fn share_link_is_extracted_from_commands_quotes_and_chat_text() {
        let doc = Document {
            pattern: "a+".to_string(),
            ..Document::default()
        };
        let link = doc.share_link();
        let wrapped = [
            format!("rustgex --open \"{link}\""),
            format!("<{link}>"),
            format!("“{link}”。"),
            format!("{link}\n发给朋友"),
            link.replacen(SHARE_PREFIX, SHARE_HTTP_PREFIX, 1),
        ];
        for text in wrapped {
            let extracted = extract_share_link(&text).expect("link should be found");
            let back = Document::from_share_link(&text).unwrap();
            assert_eq!(back.pattern, "a+");
            assert!(
                extracted.starts_with("rustgex://open?d=")
                    || extracted.starts_with(SHARE_HTTP_PREFIX)
            );
        }
        assert!(extract_share_link("https://example.com").is_none());
        assert!(extract_share_link("rustgex://open?d=").is_none());
    }

    #[test]
    fn sanitize_clamps_slider_and_strips_js_x_flag() {
        let doc = Document {
            start_at: 99,
            test: "abc".to_string(),
            flavor: Flavor::JavaScript,
            flags: Flags {
                ignore_whitespace: true,
                ..Default::default()
            },
            ..Document::default()
        }
        .sanitize();
        assert_eq!(doc.start_at, 3);
        assert!(!doc.flags.ignore_whitespace);
    }

    #[test]
    fn slug_is_safe_for_file_names() {
        let doc = Document {
            title: "A/B: test!".to_string(),
            ..Document::default()
        };
        assert_eq!(doc.file_name(), "a-b-test");
    }

    #[test]
    fn old_documents_without_language_fields_still_deserialize() {
        let old = r#"{
            "version": 1, "title": "Old", "description": "Legacy JSON",
            "pattern": "a+", "test": "aaa", "flavor": "javascript",
            "flags": {"ignore_case": false, "multiline": false, "dotall": false, "ignore_whitespace": false},
            "start_at": 0
        }"#;
        let doc: Document = serde_json::from_str(old).unwrap();
        assert_eq!(doc.language, None);
        assert_eq!(doc.sample_id, None);
        assert_eq!(doc.pattern, "a+");
    }

    #[test]
    fn share_link_roundtrip_preserves_language_and_sample_id() {
        let doc = Document {
            language: Some(Language::Chinese),
            sample_id: Some("date".to_string()),
            ..Document::default()
        };
        let back = Document::from_share_link(&doc.share_link()).unwrap();
        assert_eq!(back.language, Some(Language::Chinese));
        assert_eq!(back.sample_id.as_deref(), Some("date"));
    }

    #[test]
    fn start_position_is_not_part_of_session_or_share_state() {
        let doc = Document {
            start_at: 4,
            language: Some(Language::Chinese),
            ..Document::default()
        };
        let json = serde_json::to_string(&doc).unwrap();
        assert!(!json.contains("start_at"));
        let from_json: Document = serde_json::from_str(&json).unwrap();
        assert_eq!(from_json.start_at, 0);

        let back = Document::from_share_link(&doc.share_link()).unwrap();
        assert_eq!(back.start_at, 0);
        assert_eq!(back.language, Some(Language::Chinese));
    }

    #[test]
    fn legacy_start_at_is_read_but_not_written_back() {
        let old = r#"{
            "version": 1, "title": "Old", "description": "Legacy JSON",
            "pattern": "hel{2}o", "test": "hello", "flavor": "python",
            "flags": {"ignore_case": false, "multiline": false, "dotall": false, "ignore_whitespace": false},
            "start_at": 1
        }"#;
        let doc: Document = serde_json::from_str(old).unwrap();
        assert_eq!(doc.start_at, 1);
        let rewritten = serde_json::to_string(&doc).unwrap();
        assert!(!rewritten.contains("start_at"));
        let roundtrip: Document = serde_json::from_str(&rewritten).unwrap();
        assert_eq!(roundtrip.start_at, 0);
    }
}
