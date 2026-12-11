//! Shared data types for clips, folders, snippets and settings.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Text,
    Link,
    Code,
    Image,
    Files,
    Contact,
    Colour,
    Data,
    Rich,
}

impl ClipKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ClipKind::Text => "text",
            ClipKind::Link => "link",
            ClipKind::Code => "code",
            ClipKind::Image => "image",
            ClipKind::Files => "files",
            ClipKind::Contact => "contact",
            ClipKind::Colour => "colour",
            ClipKind::Data => "data",
            ClipKind::Rich => "rich",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "link" => ClipKind::Link,
            "code" => ClipKind::Code,
            "image" => ClipKind::Image,
            "files" => ClipKind::Files,
            "contact" => ClipKind::Contact,
            "colour" => ClipKind::Colour,
            "data" => ClipKind::Data,
            "rich" => ClipKind::Rich,
            _ => ClipKind::Text,
        }
    }

    /// Default auto folder for this kind.
    pub fn default_folder(&self) -> &'static str {
        match self {
            ClipKind::Link => "links",
            ClipKind::Code => "code",
            ClipKind::Image => "images",
            ClipKind::Files => "files",
            ClipKind::Contact => "contacts",
            ClipKind::Colour => "colours",
            ClipKind::Data => "data",
            ClipKind::Rich => "notes",
            ClipKind::Text => "notes",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub id: i64,
    pub hash: String,
    pub kind: ClipKind,
    pub folder: String,
    pub content: Option<String>,
    pub preview: String,
    pub blob_path: Option<String>,
    pub byte_size: i64,
    pub source_app: Option<String>,
    pub ocr_text: Option<String>,
    pub pinned: bool,
    pub locked: bool,
    pub copy_count: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub expires_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderCount {
    pub id: String,
    pub name: String,
    pub colour: String,
    pub icon: String,
    pub auto: bool,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: String,
    pub trigger: String,
    pub body: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub record_enabled: bool,
    pub record_images: bool,
    pub max_items: i64,
    pub retention_days: i64,
    pub shortcut: String,
    pub start_minimised: bool,
    pub launch_at_login: bool,
    pub ignore_sensitive: bool,
    pub skip_duplicates: bool,
    pub max_blob_mb: i64,
    pub theme: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            record_enabled: true,
            record_images: true,
            max_items: 5000,
            retention_days: 0, // 0 = keep forever
            shortcut: "CommandOrControl+Shift+V".into(),
            start_minimised: false,
            launch_at_login: false,
            ignore_sensitive: true,
            skip_duplicates: true,
            max_blob_mb: 32,
            theme: "dark".into(),
        }
    }
}

impl Settings {
    pub fn apply(&mut self, key: &str, value: &str) {
        let b = || matches!(value, "1" | "true" | "True");
        let n = || value.parse::<i64>().unwrap_or(0);
        match key {
            "record_enabled" => self.record_enabled = b(),
            "record_images" => self.record_images = b(),
            "max_items" => self.max_items = n(),
            "retention_days" => self.retention_days = n(),
            "shortcut" => self.shortcut = value.to_string(),
            "start_minimised" => self.start_minimised = b(),
            "launch_at_login" => self.launch_at_login = b(),
            "ignore_sensitive" => self.ignore_sensitive = b(),
            "skip_duplicates" => self.skip_duplicates = b(),
            "max_blob_mb" => self.max_blob_mb = n(),
            "theme" => self.theme = value.to_string(),
            _ => {}
        }
    }

    pub fn to_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("record_enabled", (self.record_enabled as i64).to_string()),
            ("record_images", (self.record_images as i64).to_string()),
            ("max_items", self.max_items.to_string()),
            ("retention_days", self.retention_days.to_string()),
            ("shortcut", self.shortcut.clone()),
            ("start_minimised", (self.start_minimised as i64).to_string()),
            ("launch_at_login", (self.launch_at_login as i64).to_string()),
            ("ignore_sensitive", (self.ignore_sensitive as i64).to_string()),
            ("skip_duplicates", (self.skip_duplicates as i64).to_string()),
            ("max_blob_mb", self.max_blob_mb.to_string()),
            ("theme", self.theme.clone()),
        ]
    }
}

/// A payload captured from the Windows clipboard.
#[derive(Debug, Clone)]
pub enum Capture {
    Text(String),
    Image {
        png: Vec<u8>,
        width: u32,
        height: u32,
    },
    Files(Vec<String>),
}
