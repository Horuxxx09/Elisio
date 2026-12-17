//! Per-wallpaper settings (sliders, colours, lists…), read from the
//! `LivelyProperties.json` that web wallpapers ship, plus the values the user
//! picked, which Elisio keeps outside the wallpaper's own folder.

use serde::Serialize;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PropKind {
    Slider {
        min: f64,
        max: f64,
        step: f64,
    },
    Checkbox,
    Color,
    Dropdown {
        items: Vec<String>,
    },
    FolderDropdown {
        folder: String,
        filter: String,
        items: Vec<String>,
    },
    Textbox,
    Label,
}

#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Property {
    pub name: String,
    pub kind: PropKind,
    pub text: String,
    pub value: Value,
}

/// Removes `//` and `/* */` comments and trailing commas, which Lively's JSON reader accepts.
pub fn strip_json_extras(json: &str) -> String {
    // Pass 1: comments, outside strings.
    let chars: Vec<char> = json.chars().collect();
    let mut no_comments = String::with_capacity(json.len());
    let (mut i, mut in_string) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            no_comments.push(c);
            if c == '\\' && i + 1 < chars.len() {
                no_comments.push(chars[i + 1]);
                i += 1;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            no_comments.push(c);
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            no_comments.push(c);
        }
        i += 1;
    }
    // Pass 2: a comma followed only by whitespace and a closing bracket.
    let chars: Vec<char> = no_comments.chars().collect();
    let mut out = String::with_capacity(chars.len());
    let (mut i, mut in_string) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 1;
            } else if c == '"' {
                in_string = false;
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if c == ',' {
            let next = chars[i + 1..].iter().find(|n| !n.is_whitespace());
            if !matches!(next, Some('}') | Some(']')) {
                out.push(c);
            }
        } else {
            out.push(c);
        }
        i += 1;
    }
    out
}

fn hex_colour(value: &Value) -> String {
    let Some(text) = value.as_str() else {
        return "#000000".into();
    };
    if text.starts_with('#') {
        return text.to_lowercase();
    }
    let parts: Vec<f64> = text
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect();
    if parts.len() >= 3 {
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        return format!(
            "#{:02x}{:02x}{:02x}",
            byte(parts[0]),
            byte(parts[1]),
            byte(parts[2])
        );
    }
    "#000000".into()
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|i| i.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_properties(json: &str) -> Result<Vec<Property>, String> {
    let value: Value =
        serde_json::from_str(&strip_json_extras(json.trim_start_matches('\u{feff}')))
            .map_err(|e| format!("LivelyProperties.json: {e}"))?;
    let object = value
        .as_object()
        .ok_or("LivelyProperties.json: expected an object")?;
    let mut props = Vec::new();
    for (name, v) in object {
        let number =
            |key: &str, default: f64| v.get(key).and_then(|n| n.as_f64()).unwrap_or(default);
        let text = v
            .get("text")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        let raw = v.get("value").cloned().unwrap_or(Value::Null);
        let (kind, value) = match v.get("type").and_then(|t| t.as_str()) {
            Some("slider") => {
                let (min, max) = (number("min", 0.0), number("max", 100.0));
                (
                    PropKind::Slider {
                        min,
                        max,
                        step: number("step", 1.0),
                    },
                    if raw.is_number() { raw } else { json!(min) },
                )
            }
            Some("checkbox") => (PropKind::Checkbox, json!(raw.as_bool().unwrap_or(false))),
            Some("color") => (PropKind::Color, json!(hex_colour(&raw))),
            Some("dropdown") => (
                PropKind::Dropdown {
                    items: string_list(v.get("items")),
                },
                json!(raw.as_i64().unwrap_or(0)),
            ),
            Some("folderDropdown") => (
                PropKind::FolderDropdown {
                    folder: v
                        .get("folder")
                        .and_then(|f| f.as_str())
                        .unwrap_or("")
                        .to_string(),
                    filter: v
                        .get("filter")
                        .and_then(|f| f.as_str())
                        .unwrap_or("*.*")
                        .to_string(),
                    items: vec![],
                },
                json!(raw.as_str().unwrap_or("")),
            ),
            Some("textbox") => (PropKind::Textbox, json!(raw.as_str().unwrap_or(""))),
            Some("label") => (PropKind::Label, json!(raw.as_str().unwrap_or(""))),
            _ => continue,
        };
        props.push(Property {
            name: name.clone(),
            kind,
            text,
            value,
        });
    }
    Ok(props)
}

fn fits(kind: &PropKind, value: &Value) -> bool {
    match kind {
        PropKind::Slider { .. } => value.is_number(),
        PropKind::Checkbox => value.is_boolean(),
        PropKind::Color => value.as_str().map(|s| s.starts_with('#')).unwrap_or(false),
        PropKind::Dropdown { .. } => value.is_i64() || value.is_u64(),
        PropKind::FolderDropdown { .. } | PropKind::Textbox => value.is_string(),
        PropKind::Label => false,
    }
}

pub fn merge_values(props: &mut [Property], saved: &Map<String, Value>) {
    for prop in props {
        if let Some(value) = saved.get(&prop.name) {
            if fits(&prop.kind, value) {
                prop.value = value.clone();
            }
        }
    }
}

/// What to pass to the wallpaper's `livelyPropertyListener(name, value)`; `None` for labels.
pub fn listener_args(p: &Property) -> Option<(String, Value)> {
    (p.kind != PropKind::Label).then(|| (p.name.clone(), page_value(p, &p.value)))
}

/// What the page receives for `value`: Lively hands a folder dropdown over as `folder/file`
/// (pages load it relative to their own folder), so the bare file name is not enough.
pub fn page_value(p: &Property, value: &Value) -> Value {
    match (&p.kind, value.as_str()) {
        (PropKind::FolderDropdown { folder, .. }, Some(file)) if !file.is_empty() => {
            let folder = folder.trim_matches(|c| c == '/' || c == '\\');
            if folder.is_empty() {
                json!(file)
            } else {
                json!(format!("{folder}/{file}"))
            }
        }
        _ => value.clone(),
    }
}

/// Fills the file list of folder dropdowns from `wallpaper_dir/<folder>`.
pub fn fill_folder_items(props: &mut [Property], wallpaper_dir: &Path) {
    for prop in props {
        let PropKind::FolderDropdown {
            folder,
            filter,
            items,
        } = &mut prop.kind
        else {
            continue;
        };
        let relative = Path::new(folder.as_str());
        if relative
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
        {
            continue;
        }
        let extensions: Vec<String> = filter
            .split('|')
            .map(|f| f.trim().trim_start_matches("*.").to_lowercase())
            .collect();
        let Ok(read) = std::fs::read_dir(wallpaper_dir.join(relative)) else {
            continue;
        };
        let mut found: Vec<String> = read
            .flatten()
            .filter(|e| e.path().is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| {
                let ext = Path::new(name)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                extensions.iter().any(|f| f == "*" || *f == ext)
            })
            .collect();
        found.sort_by_key(|n| n.to_lowercase());
        *items = found;
    }
}

fn safe_id(id: &str) -> bool {
    !(id.is_empty() || id.contains(['/', '\\']) || id.contains(".."))
}

pub fn load_saved_in(dir: &Path, id: &str) -> Map<String, Value> {
    if !safe_id(id) {
        return Map::new();
    }
    std::fs::read_to_string(dir.join(format!("{id}.json")))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

pub fn save_value_in(dir: &Path, id: &str, name: &str, value: Value) -> Result<(), String> {
    if !safe_id(id) {
        return Err("Bad wallpaper id".into());
    }
    let mut saved = load_saved_in(dir, id);
    saved.insert(name.to_string(), value);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join(format!("{id}.json")),
        serde_json::to_string_pretty(&saved).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

pub fn values_dir() -> PathBuf {
    PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default())
        .join("Elisio")
        .join("fondos-valores")
}

/// The wallpaper's properties with the user's saved values applied.
pub fn properties_for(id: &str) -> Result<Vec<Property>, String> {
    if !safe_id(id) {
        return Err("Bad wallpaper id".into());
    }
    let folder = crate::wallpaper_library::library_dir().join(id);
    let Ok(json) = std::fs::read_to_string(folder.join("LivelyProperties.json")) else {
        return Ok(Vec::new());
    };
    let mut props = parse_properties(&json)?;
    merge_values(&mut props, &load_saved_in(&values_dir(), id));
    fill_folder_items(&mut props, &folder);
    Ok(props)
}

#[tauri::command]
pub async fn wallpaper_properties(id: String) -> Result<Vec<Property>, String> {
    properties_for(&id)
}

#[tauri::command]
pub async fn wallpaper_set_property(
    app: tauri::AppHandle,
    id: String,
    name: String,
    value: Value,
) -> Result<(), String> {
    save_value_in(&values_dir(), &id, &name, value.clone())?;
    let page = properties_for(&id)
        .ok()
        .and_then(|props| {
            props
                .iter()
                .find(|p| p.name == name)
                .map(|p| page_value(p, &value))
        })
        .unwrap_or(value);
    crate::wallpaper::push_property(&app, &id, &name, &page);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    use crate::test_support::Tmp;

    const SAMPLE: &str = r##"{
      // div by 100
      "zeta":   { "type": "slider", "text": "Zeta", "min": 0, "max": 10, "step": 0.5, "value": 2 },
      "alpha":  { "type": "color", "text": "Alpha", "value": "1 0 0" },
      "check":  { "type": "checkbox", "text": "Check", "value": true },
      "quality":{ "type": "dropdown", "text": "Quality", "value": 1, "items": ["High","Medium","Low"] },
      "lbl":    { "type": "label", "value": "Mesh" },
      "pick":   { "type": "filePicker", "text": "Raro", "value": "" },
      "img":    { "type": "folderDropdown", "text": "Image", "value": "a.jpg", "filter": "*.jpg|*.png", "folder": "wallpapers" },
      "txt":    { "type": "textbox", "text": "Texto", "value": "hola" },
    }"##;

    fn names(props: &[Property]) -> Vec<&str> {
        props.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn comments_and_trailing_commas_are_stripped_but_strings_are_kept() {
        let out = strip_json_extras("{ // c\n \"a\": \"http://x // y\", /* b */ \"b\": [1,2,], }");
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["a"], "http://x // y");
        assert_eq!(v["b"], json!([1, 2]));
    }

    #[test]
    fn parse_keeps_the_file_order_and_skips_unknown_types() {
        let props = parse_properties(SAMPLE).unwrap();
        assert_eq!(
            names(&props),
            ["zeta", "alpha", "check", "quality", "lbl", "img", "txt"]
        );
        assert_eq!(
            props[0].kind,
            PropKind::Slider {
                min: 0.0,
                max: 10.0,
                step: 0.5
            }
        );
        assert_eq!(props[1].value, json!("#ff0000"));
        assert_eq!(
            props[3].kind,
            PropKind::Dropdown {
                items: vec!["High".into(), "Medium".into(), "Low".into()]
            }
        );
        assert_eq!(props[4].kind, PropKind::Label);
        assert_eq!(
            props[5].kind,
            PropKind::FolderDropdown {
                folder: "wallpapers".into(),
                filter: "*.jpg|*.png".into(),
                items: vec![]
            }
        );
    }

    #[test]
    fn a_slider_without_step_steps_by_one_and_hex_colours_are_lowercased() {
        let props = parse_properties(r##"{"s":{"type":"slider","min":0,"max":1000,"tick":1001,"value":50},"c":{"type":"color","value":"#0E0E0E"}}"##).unwrap();
        assert_eq!(
            props[0].kind,
            PropKind::Slider {
                min: 0.0,
                max: 1000.0,
                step: 1.0
            }
        );
        assert_eq!(props[1].value, json!("#0e0e0e"));
    }

    #[test]
    fn empty_object_gives_no_properties_and_garbage_is_an_error() {
        assert!(parse_properties("{}").unwrap().is_empty());
        assert!(parse_properties("[1,2]").is_err());
        assert!(parse_properties("{ roto").is_err());
    }

    #[test]
    fn merge_overrides_defaults_ignores_unknown_names_and_wrong_types() {
        let mut props = parse_properties(SAMPLE).unwrap();
        let saved: Map<String, Value> = serde_json::from_value(json!({
            "zeta": 7.5, "check": false, "quality": 2, "alpha": "#00ff00", "txt": "adiós",
            "nadie": 1, "img": 5
        }))
        .unwrap();
        merge_values(&mut props, &saved);
        let get = |n: &str| props.iter().find(|p| p.name == n).unwrap().value.clone();
        assert_eq!(get("zeta"), json!(7.5));
        assert_eq!(get("check"), json!(false));
        assert_eq!(get("quality"), json!(2));
        assert_eq!(get("alpha"), json!("#00ff00"));
        assert_eq!(get("txt"), json!("adiós"));
        assert_eq!(
            get("img"),
            json!("a.jpg"),
            "a number cannot replace a file name"
        );
    }

    #[test]
    fn listener_args_follow_what_wallpapers_expect() {
        let props = parse_properties(SAMPLE).unwrap();
        let arg = |n: &str| props.iter().find(|p| p.name == n).and_then(listener_args);
        assert_eq!(arg("quality"), Some(("quality".to_string(), json!(1))));
        assert_eq!(arg("alpha"), Some(("alpha".to_string(), json!("#ff0000"))));
        assert_eq!(arg("check"), Some(("check".to_string(), json!(true))));
        assert_eq!(
            arg("img"),
            Some(("img".to_string(), json!("wallpapers/a.jpg")))
        );
        assert_eq!(arg("lbl"), None);
    }

    #[test]
    fn a_folder_dropdown_reaches_the_page_as_folder_slash_file_and_others_are_untouched() {
        let props = parse_properties(SAMPLE).unwrap();
        let find = |n: &str| props.iter().find(|p| p.name == n).unwrap();
        assert_eq!(
            page_value(find("img"), &json!("b.PNG")),
            json!("wallpapers/b.PNG")
        );
        assert_eq!(page_value(find("img"), &json!("")), json!(""));
        assert_eq!(page_value(find("check"), &json!(false)), json!(false));
    }

    #[test]
    fn folder_dropdown_lists_matching_files_sorted_and_ignores_case() {
        let tmp = Tmp::new();
        let folder = tmp.0.join("wallpapers");
        fs::create_dir_all(&folder).unwrap();
        for f in ["b.PNG", "a.jpg", "c.gif", "notes.txt"] {
            fs::write(folder.join(f), b"x").unwrap();
        }
        let mut props = parse_properties(SAMPLE).unwrap();
        fill_folder_items(&mut props, &tmp.0);
        let img = props.iter().find(|p| p.name == "img").unwrap();
        assert_eq!(
            img.kind,
            PropKind::FolderDropdown {
                folder: "wallpapers".into(),
                filter: "*.jpg|*.png".into(),
                items: vec!["a.jpg".into(), "b.PNG".into()]
            }
        );
    }

    #[test]
    fn a_folder_that_climbs_out_of_the_wallpaper_is_not_listed() {
        let tmp = Tmp::new();
        let mut props = parse_properties(
            r#"{"i":{"type":"folderDropdown","value":"","filter":"*.*","folder":"../.."}}"#,
        )
        .unwrap();
        fill_folder_items(&mut props, &tmp.0);
        assert_eq!(
            props[0].kind,
            PropKind::FolderDropdown {
                folder: "../..".into(),
                filter: "*.*".into(),
                items: vec![]
            }
        );
    }

    #[test]
    fn saved_values_round_trip_and_a_missing_or_corrupt_file_is_empty() {
        let tmp = Tmp::new();
        assert!(load_saved_in(&tmp.0, "w").is_empty());
        save_value_in(&tmp.0, "w", "a", json!(1)).unwrap();
        save_value_in(&tmp.0, "w", "b", json!("x")).unwrap();
        let saved = load_saved_in(&tmp.0, "w");
        assert_eq!(saved["a"], json!(1));
        assert_eq!(saved["b"], json!("x"));
        fs::write(tmp.0.join("w.json"), "{ corrupto").unwrap();
        assert!(load_saved_in(&tmp.0, "w").is_empty());
        assert!(save_value_in(&tmp.0, "../x", "a", json!(1)).is_err());
    }
}
