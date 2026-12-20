use std::env;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Id,
    En,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RakitConfig {
    pub lang: Lang,
    pub custom_adb_path: Option<String>,
    pub app_id: String,
    pub wireless_addr: String,
    pub apk_allow_downgrade: bool,
    pub apk_grant_permissions: bool,
    pub show_cli_preview: bool,
    pub log_autoscroll: bool,
    pub log_auto_reconnect: bool,
    pub apk_history: Vec<String>,
    pub wireless_history: Vec<String>,
    pub deeplink_history: Vec<String>,
}

impl Default for RakitConfig {
    fn default() -> Self {
        Self {
            lang: Lang::Id,
            custom_adb_path: None,
            app_id: String::new(),
            wireless_addr: String::new(),
            apk_allow_downgrade: false,
            apk_grant_permissions: false,
            show_cli_preview: true,
            log_autoscroll: true,
            log_auto_reconnect: true,
            apk_history: Vec::new(),
            wireless_history: Vec::new(),
            deeplink_history: Vec::new(),
        }
    }
}

pub fn config_file_path() -> Option<PathBuf> {
    if cfg!(windows) {
        if let Some(appdata) = env::var_os("APPDATA") {
            return Some(PathBuf::from(appdata).join("rakit").join("config.cfg"));
        }
        if let Some(profile) = env::var_os("USERPROFILE") {
            return Some(PathBuf::from(profile).join(".rakit").join("config.cfg"));
        }
        None
    } else {
        if let Some(xdg) = env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(xdg).join("rakit").join("config.cfg"));
        }
        if let Some(home) = env::var_os("HOME") {
            return Some(
                PathBuf::from(home)
                    .join(".config")
                    .join("rakit")
                    .join("config.cfg"),
            );
        }
        None
    }
}

impl RakitConfig {
    pub fn load() -> Self {
        let Some(path) = config_file_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(content) => Self::parse(&content),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let Some(path) = config_file_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, self.serialize());
    }

    pub fn parse(content: &str) -> Self {
        let mut cfg = Self::default();
        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let val = val.trim();
            match key {
                "lang" => {
                    cfg.lang = if val.eq_ignore_ascii_case("en") {
                        Lang::En
                    } else {
                        Lang::Id
                    };
                }
                "custom_adb_path" => {
                    if !val.is_empty() {
                        cfg.custom_adb_path = Some(val.to_string());
                    }
                }
                "app_id" => cfg.app_id = val.to_string(),
                "wireless_addr" => cfg.wireless_addr = val.to_string(),
                "apk_allow_downgrade" => cfg.apk_allow_downgrade = val == "true",
                "apk_grant_permissions" => cfg.apk_grant_permissions = val == "true",
                "show_cli_preview" => cfg.show_cli_preview = val != "false",
                "log_autoscroll" => cfg.log_autoscroll = val != "false",
                "log_auto_reconnect" => cfg.log_auto_reconnect = val != "false",
                "apk_history" => {
                    if !val.is_empty() && cfg.apk_history.len() < 5 && !cfg.apk_history.contains(&val.to_string()) {
                        cfg.apk_history.push(val.to_string());
                    }
                }
                "wireless_history" => {
                    if !val.is_empty() && cfg.wireless_history.len() < 5 && !cfg.wireless_history.contains(&val.to_string()) {
                        cfg.wireless_history.push(val.to_string());
                    }
                }
                "deeplink_history" => {
                    if !val.is_empty() && cfg.deeplink_history.len() < 5 && !cfg.deeplink_history.contains(&val.to_string()) {
                        cfg.deeplink_history.push(val.to_string());
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        let mut lines = Vec::new();
        lines.push("# Rakit local configuration".to_string());
        lines.push(format!(
            "lang={}",
            match self.lang {
                Lang::Id => "id",
                Lang::En => "en",
            }
        ));
        if let Some(p) = &self.custom_adb_path {
            lines.push(format!("custom_adb_path={}", sanitize_line(p)));
        }
        lines.push(format!("app_id={}", sanitize_line(&self.app_id)));
        lines.push(format!("wireless_addr={}", sanitize_line(&self.wireless_addr)));
        lines.push(format!("apk_allow_downgrade={}", self.apk_allow_downgrade));
        lines.push(format!("apk_grant_permissions={}", self.apk_grant_permissions));
        lines.push(format!("show_cli_preview={}", self.show_cli_preview));
        lines.push(format!("log_autoscroll={}", self.log_autoscroll));
        lines.push(format!("log_auto_reconnect={}", self.log_auto_reconnect));
        for item in self.apk_history.iter().take(5) {
            lines.push(format!("apk_history={}", sanitize_line(item)));
        }
        for item in self.wireless_history.iter().take(5) {
            lines.push(format!("wireless_history={}", sanitize_line(item)));
        }
        for item in self.deeplink_history.iter().take(5) {
            lines.push(format!("deeplink_history={}", sanitize_line(item)));
        }
        lines.join("\n") + "\n"
    }
}

fn sanitize_line(s: &str) -> String {
    s.replace(['\r', '\n'], "")
}

#[cfg(test)]
mod tests {
    use super::{Lang, RakitConfig};

    #[test]
    fn roundtrip_preserves_all_fields() {
        let cfg = RakitConfig {
            lang: Lang::En,
            custom_adb_path: Some(r"C:\Tools\platform-tools\adb.exe".to_string()),
            app_id: "com.example.app".to_string(),
            wireless_addr: "192.168.1.50:5555".to_string(),
            apk_allow_downgrade: true,
            apk_grant_permissions: true,
            show_cli_preview: false,
            log_autoscroll: false,
            log_auto_reconnect: true,
            apk_history: vec![
                r"C:\app\debug.apk".to_string(),
                r"C:\app\release.apk".to_string(),
            ],
            wireless_history: vec!["192.168.1.50:5555".to_string()],
            deeplink_history: vec!["myapp://home".to_string()],
        };
        let serialized = cfg.serialize();
        let parsed = RakitConfig::parse(&serialized);
        assert_eq!(parsed, cfg);
    }

    #[test]
    fn ignores_malformed_and_comment_lines() {
        let raw = "\
# comment
invalid_line_without_equals
app_id=com.test.demo
unknown_key=123
";
        let parsed = RakitConfig::parse(raw);
        assert_eq!(parsed.app_id, "com.test.demo");
        assert!(parsed.show_cli_preview);
        assert!(parsed.log_autoscroll);
    }
}
