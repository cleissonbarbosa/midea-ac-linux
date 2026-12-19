use gtk::{
    gdk,
    gdk_pixbuf::{Pixbuf, PixbufLoader},
    prelude::*,
};
use std::{collections::BTreeMap, fs};

#[derive(Clone, PartialEq, Debug)]
pub struct Theme(BTreeMap<String, String>);
impl Theme {
    pub fn load() -> Self {
        let data = dirs::config_dir()
            .and_then(|d| fs::read_to_string(d.join("rice-theme/colors.sh")).ok());
        Self::parse(data.as_deref().unwrap_or(""))
    }
    // Only accept literal colors. Never source a shell script to get theme data.
    pub fn parse(data: &str) -> Self {
        let mut map: BTreeMap<_, _> = [
            ("BG", "#1e1e2e"),
            ("FG", "#cdd6f4"),
            ("SELECTION", "#313244"),
            ("ACCENT", "#cba6f7"),
            ("RED", "#f38ba8"),
            ("GREEN", "#a6e3a1"),
            ("CYAN", "#89dceb"),
            ("ORANGE", "#fab387"),
            ("BLUE", "#89b4fa"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        for line in data.lines() {
            if let Some((key, color)) = line.trim().split_once('=') {
                let c = color.trim().trim_matches(['\'', '"']);
                if c.len() == 7
                    && c.starts_with('#')
                    && c[1..].chars().all(|s| s.is_ascii_hexdigit())
                    && map.contains_key(key)
                {
                    map.insert(key.into(), c.into());
                }
            }
        }
        Self(map)
    }
    pub fn get(&self, key: &str) -> &str {
        &self.0[key]
    }
    pub fn apply(&self, provider: &gtk::CssProvider) {
        let mut css = include_str!("style.css").to_string();
        for (key, value) in &self.0 {
            css = css.replace(&format!("%{key}%"), value);
        }
        provider
            .load_from_data(css.as_bytes())
            .unwrap_or_else(|e| eprintln!("Falha no tema do aplicativo: {e}"));
    }
    pub fn icon(&self, name: &str, color: &str, size: i32) -> Pixbuf {
        let path = match name {
            "power" => "M12 2v9M6 5a9 9 0 1 0 12 0",
            "plus" => "M5 12h14M12 5v14",
            "minus" => "M5 12h14",
            "swing" => "M3 4h18v4H3z M6 12q6 2 12 0M12 14v7m-4-4 4 4 4-4",
            "leaf" => "M6 18c-4-5-3-12 6-13 4 0 6-1 8-3 2 13-2 20-14 16ZM3 21l12-11",
            "bolt" => "M14 2 4 14h7l-1 8 10-13h-7Z",
            "fan" => {
                "M10 11C1 7 10-2 16 4l-3 6M14 11c9-4 10 9 3 9l-4-6M11 14C9 24-1 18 3 12h7M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0"
            }
            "mode" => {
                "M4 4h16q2 0 2 2v6q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM5 11h14M7 17l-2 3m7-3v4m5-4 2 3"
            }
            "sleep" => "M20 15A9 9 0 0 1 9 3a9 9 0 1 0 11 12ZM18 2v6m-3-3h6",
            "sound" => "M3 9h4l5-4v14l-5-4H3Z M16 8q4 4 0 8M19 5q7 7 0 14",
            "led" => "M3 5h18v12H3ZM8 21h8M9 10h6M12 8v5",
            "close" => "M6 6l12 12M18 6 6 18",
            "reload" => "M21 4v6h-6M21 10a9 9 0 1 0-2 8",
            "wifi" => "M2 8q10-9 20 0M5 12q7-6 14 0m-11 4q4-4 8 0m-4 4h.01",
            "lock" => {
                "M6 10h12q2 0 2 2v7q0 2-2 2H6q-2 0-2-2v-7q0-2 2-2ZM8 10V7a4 4 0 0 1 8 0v3m-4 4v3"
            }
            "help" => {
                "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M9 9a3 3 0 1 1 4.5 2.6Q12 12.5 12 14M12 17h.01"
            }
            "open" => "M14 4h6v6m0-6L10 14M10 5H4v15h15v-6",
            "arrow" => "M4 12h16m-6-6 6 6-6 6",
            "logout" => "M10 4H4v16h6m-1-8h12m-5-5 5 5-5 5",
            "wave" => "M2 12h4l4-9 4 18 4-9h4",
            "drop" => "M12 2C8 7 5 10 5 14a7 7 0 1 0 14 0C19 10 16 7 12 2ZM9 14q0 2 2 3",
            "temp" => "M9 14V5a3 3 0 0 1 6 0v9a5 5 0 1 1-6 0M12 9v9",
            _ => {
                "M12 2v20M9 4l3 3 3-3m-6 16 3-3 3 3M3 7l18 10M3 11l4-2-1-4m12 14-1-4 4-2M3 17 21 7M3 13l4 2-1 4M18 5l-1 4 4 2"
            }
        };
        render(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
            self.get(color)
        ))
    }
    pub fn air(&self, display: &str, on: bool) -> Pixbuf {
        let mut svg = include_str!("../assets/air.svg")
            .replace("VALUE", display)
            .replace("BREEZE", if on { "1" } else { "0" });
        for name in ["BG", "FG", "ACCENT", "CYAN", "SELECTION"] {
            svg = svg.replace(&format!("%{name}%"), self.get(name))
        }
        render(&svg)
    }
}
pub fn install() -> gtk::CssProvider {
    let p = gtk::CssProvider::new();
    gtk::StyleContext::add_provider_for_screen(
        &gdk::Screen::default().unwrap(),
        &p,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 20,
    );
    p
}
fn render(svg: &str) -> Pixbuf {
    let loader = PixbufLoader::with_type("svg").expect("Instale librsvg2-common");
    loader.write(svg.as_bytes()).unwrap();
    loader.close().unwrap();
    loader.pixbuf().unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supports_theme_switching_without_executing_shell() {
        let t =
            Theme::parse("BG=\"#223344\"\nFG='$(echo #000000)'\nACCENT='#123456'\nORANGE='red;}'");
        assert_eq!(t.get("BG"), "#223344");
        assert_eq!(t.get("ACCENT"), "#123456");
        assert_eq!(t.get("FG"), "#cdd6f4");
        assert_eq!(t.get("ORANGE"), "#fab387");
    }
}
