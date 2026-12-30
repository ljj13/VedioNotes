//! Application-local bindings. Store only user overrides in appearance preferences.
use std::collections::BTreeMap;
use rune::{Key, KeyEvent};

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Shortcut {
    Palette,
    Sidebar,
    Settings,
}

impl Shortcut {
    pub const ALL: [Self; 3] = [Self::Palette, Self::Sidebar, Self::Settings];

    pub fn id(self) -> &'static str {
        match self {
            Self::Palette => "palette",
            Self::Sidebar => "sidebar",
            Self::Settings => "settings",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Palette => "命令面板",
            Self::Sidebar => "折叠或展开侧边栏",
            Self::Settings => "打开设置",
        }
    }

    fn default_key(self) -> &'static str {
        match self {
            Self::Palette => "K",
            Self::Sidebar => "B",
            Self::Settings => ",",
        }
    }
}

#[derive(Default)]
pub struct Shortcuts {
    pub overrides: BTreeMap<String, String>,
    pub expanded: bool,
    pub recording: Option<Shortcut>,
    pub error: Option<String>,
}

impl Shortcuts {
    fn key(&self, action: Shortcut) -> &str {
        self.overrides.get(action.id()).map(String::as_str).unwrap_or(action.default_key())
    }

    pub fn disabled(&self, action: Shortcut) -> bool {
        self.key(action).is_empty()
    }

    pub fn display(&self, action: Shortcut) -> String {
        let key = self.key(action);
        let primary = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
        if key.is_empty() { "已停用".into() } else { format!("{primary}+{key}") }
    }

    fn valid(key: &str) -> bool {
        let k = key.strip_prefix("Shift+").unwrap_or(key);
        (k == "," || (k.len() == 1 && k.as_bytes()[0].is_ascii_uppercase()))
            && !matches!(key, "A" | "C" | "V" | "X" | "Y" | "Z" | "Shift+Z")
    }

    pub fn load(&mut self, saved: &BTreeMap<String, String>) {
        self.overrides = saved.clone();
        let mut seen = std::collections::BTreeSet::new();
        for action in Shortcut::ALL {
            let key = self.key(action);
            if !key.is_empty() && (!Self::valid(key) || !seen.insert(key.to_string())) {
                self.overrides.clear();
                break;
            }
        }
    }

    pub fn chord(ev: &KeyEvent) -> Option<String> {
        if ev.mods.alt {
            return None;
        }
        let c = match &ev.key {
            Key::Command(k) => *k,
            Key::Text(t) if (ev.mods.cmd || ev.mods.ctrl || ev.mods.logo) && t.len() == 1 => {
                t.chars().next()?
            }
            _ => return None,
        };
        let shift = if ev.mods.shift { "Shift+" } else { "" };
        let key = format!("{shift}{}", c.to_ascii_uppercase());
        Self::valid(&key).then_some(key)
    }

    pub fn lookup(&self, key: &str) -> Option<Shortcut> {
        Shortcut::ALL.into_iter().find(|a| self.key(*a) == key)
    }

    pub fn bind(&mut self, action: Shortcut, key: String) -> bool {
        if !key.is_empty() {
            if let Some(other) = self.lookup(&key).filter(|other| *other != action) {
                self.error = Some(format!("该组合已用于「{}」，请换一组。", other.label()));
                return false;
            }
        }
        if key == action.default_key() {
            self.overrides.remove(action.id());
        } else {
            self.overrides.insert(action.id().into(), key);
        }
        self.recording = None;
        self.error = None;
        true
    }
}
