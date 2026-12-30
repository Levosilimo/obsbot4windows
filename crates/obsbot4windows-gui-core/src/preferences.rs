use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPreferences {
    pub preview_format: Option<String>,
    pub pause_preview_inactive: bool,
    pub compact_mode: bool,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            preview_format: None,
            pause_preview_inactive: true,
            compact_mode: false,
        }
    }
}

impl AppPreferences {
    pub fn encode(&self) -> String {
        json!({
            "preview_format": self.preview_format,
            "pause_preview_inactive": self.pause_preview_inactive,
            "compact_mode": self.compact_mode,
        })
        .to_string()
    }

    pub fn decode(text: &str) -> Self {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            return Self::default();
        };
        let default = Self::default();
        Self {
            preview_format: value
                .get("preview_format")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|key| !key.is_empty())
                .map(str::to_string),
            pause_preview_inactive: value
                .get("pause_preview_inactive")
                .and_then(Value::as_bool)
                .unwrap_or(default.pause_preview_inactive),
            compact_mode: value
                .get("compact_mode")
                .and_then(Value::as_bool)
                .unwrap_or(default.compact_mode),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_default_and_round_trip() {
        let default = AppPreferences::default();
        assert!(default.pause_preview_inactive);
        assert!(!default.compact_mode);
        assert_eq!(AppPreferences::decode("not json"), default);

        let prefs = AppPreferences {
            preview_format: Some("1920x1080@60/1:NV12".into()),
            pause_preview_inactive: false,
            compact_mode: true,
        };
        assert_eq!(AppPreferences::decode(&prefs.encode()), prefs);

        let parsed: Value = serde_json::from_str(&prefs.encode()).unwrap();
        assert_eq!(parsed["preview_format"], "1920x1080@60/1:NV12");
        assert_eq!(parsed["pause_preview_inactive"], false);
        assert_eq!(parsed["compact_mode"], true);
    }

    #[test]
    fn partial_preferences_keep_defaults() {
        let prefs = AppPreferences::decode(r#"{"compact_mode":true}"#);
        assert_eq!(prefs.preview_format, None);
        assert!(prefs.pause_preview_inactive);
        assert!(prefs.compact_mode);
    }
}
