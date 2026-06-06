use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::{Path, PathBuf};

use crate::app::{executable_name, push_unique, AppSource, InstalledApp};

pub(crate) fn list() -> Result<impl Iterator<Item = InstalledApp>, Box<dyn Error>> {
    let apps = list_from_dirs(desktop_entry_dirs());
    Ok(apps.into_iter())
}

fn list_from_dirs(dirs: Vec<PathBuf>) -> Vec<InstalledApp> {
    let mut apps = Vec::new();
    let mut seen_ids = HashSet::new();

    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };

        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                continue;
            }

            let Ok(contents) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Some(app) = parse_desktop_entry(&path, &contents) else {
                continue;
            };
            if seen_ids.insert(app.id.to_lowercase()) {
                apps.push(app);
            }
        }
    }

    apps
}

fn desktop_entry_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Ok(data_home) = std::env::var("XDG_DATA_HOME") {
        dirs.push(PathBuf::from(data_home).join("applications"));
    } else if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(home).join(".local/share/applications"));
    }

    dirs.push(PathBuf::from("/usr/local/share/applications"));
    dirs.push(PathBuf::from("/usr/share/applications"));
    dirs
}

fn parse_desktop_entry(path: &Path, contents: &str) -> Option<InstalledApp> {
    let entry = parse_desktop_entry_fields(contents);

    if !entry
        .get("Type")
        .map(|value| value.eq_ignore_ascii_case("Application"))
        .unwrap_or(false)
    {
        return None;
    }
    if entry
        .get("NoDisplay")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return None;
    }
    if entry
        .get("Hidden")
        .map(|value| value.eq_ignore_ascii_case("true"))
        .unwrap_or(false)
    {
        return None;
    }

    let name = entry.get("Name")?.trim();
    if name.is_empty() {
        return None;
    }

    let desktop_id = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .trim_end_matches(".desktop");
    let startup_wm_class = entry
        .get("StartupWMClass")
        .map(String::as_str)
        .unwrap_or_default();
    let exec = entry.get("Exec").map(String::as_str).unwrap_or_default();
    let executable = clean_exec(exec);
    let executable_name = executable_name(&executable);

    let mut app = InstalledApp::new(AppSource::LinuxDesktopEntry);
    app.id = desktop_id.to_string();
    app.name = name.to_string();
    app.version = entry.get("X-Version").cloned().unwrap_or_default();
    app.publisher = entry.get("X-Flatpak").cloned().unwrap_or_default();
    app.executable = executable;
    app.executable_name = executable_name;
    app.launch_id = first_non_empty([startup_wm_class, desktop_id]).to_string();
    app.source_path = path.display().to_string();
    push_unique(&mut app.aliases, &app.name);
    push_unique(&mut app.aliases, &app.executable_name);
    push_unique(&mut app.aliases, &app.launch_id);
    push_unique(&mut app.aliases, desktop_id);
    Some(app)
}

fn parse_desktop_entry_fields(contents: &str) -> HashMap<String, String> {
    let mut fields = HashMap::new();
    let mut in_desktop_entry = false;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_desktop_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_desktop_entry {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.contains('[') {
            fields.insert(key.to_string(), unescape_desktop_value(value));
        }
    }

    fields
}

fn clean_exec(exec: &str) -> String {
    split_exec(exec)
        .into_iter()
        .filter(|token| !token.starts_with('%'))
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_exec(exec: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut chars = exec.chars().peekable();
    let mut quote = None;

    while let Some(ch) = chars.next() {
        match (quote, ch) {
            (Some(active_quote), ch) if ch == active_quote => quote = None,
            (Some(_), '\\') => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            (Some(_), ch) => current.push(ch),
            (None, '"' | '\'') => quote = Some(ch),
            (None, ch) if ch.is_whitespace() => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            (None, ch) => current.push(ch),
        }
    }

    if !current.is_empty() {
        tokens.push(current);
    }

    tokens
}

fn unescape_desktop_value(value: &str) -> String {
    value
        .replace("\\s", " ")
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\r", "\r")
        .replace("\\\\", "\\")
}

fn first_non_empty<'a>(values: impl IntoIterator<Item = &'a str>) -> &'a str {
    values
        .into_iter()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_desktop_entry_with_audio_matching_hints() {
        let app = parse_desktop_entry(
            Path::new("/usr/share/applications/spotify.desktop"),
            "[Desktop Entry]\nType=Application\nName=Spotify\nExec=spotify %U\nStartupWMClass=spotify\n",
        )
        .unwrap();

        assert_eq!(app.id, "spotify");
        assert_eq!(app.name, "Spotify");
        assert_eq!(app.executable, "spotify");
        assert_eq!(app.executable_name, "spotify");
        assert_eq!(app.launch_id, "spotify");
        assert!(app.aliases.iter().any(|alias| alias == "Spotify"));
    }

    #[test]
    fn skips_entries_without_name() {
        assert!(parse_desktop_entry(
            Path::new("/usr/share/applications/missing.desktop"),
            "[Desktop Entry]\nType=Application\nExec=missing\n",
        )
        .is_none());
    }

    #[test]
    fn skips_nodisplay_entries() {
        assert!(parse_desktop_entry(
            Path::new("/usr/share/applications/hidden.desktop"),
            "[Desktop Entry]\nType=Application\nName=Hidden\nNoDisplay=true\n",
        )
        .is_none());
    }

    #[test]
    fn skips_hidden_entries() {
        assert!(parse_desktop_entry(
            Path::new("/usr/share/applications/hidden.desktop"),
            "[Desktop Entry]\nType=Application\nName=Hidden\nHidden=true\n",
        )
        .is_none());
    }

    #[test]
    fn ignores_malformed_lines() {
        let app = parse_desktop_entry(
            Path::new("/usr/share/applications/app.desktop"),
            "[Desktop Entry]\nNot valid\nType=Application\nName=App\nExec=app --flag %f\n",
        )
        .unwrap();

        assert_eq!(app.executable, "app --flag");
        assert_eq!(app.executable_name, "app");
    }

    #[test]
    fn parses_quoted_exec_basename() {
        let app = parse_desktop_entry(
            Path::new("/usr/share/applications/quoted.desktop"),
            "[Desktop Entry]\nType=Application\nName=Quoted\nExec=\"/opt/Quoted App/quoted-app\" --open %U\n",
        )
        .unwrap();

        assert_eq!(app.executable, "/opt/Quoted App/quoted-app --open");
        assert_eq!(app.executable_name, "quoted-app");
    }

    #[test]
    fn duplicate_desktop_ids_keep_first_entry() {
        let temp = std::env::temp_dir().join(format!("installed-rs-test-{}", std::process::id()));
        let first = temp.join("first");
        let second = temp.join("second");
        std::fs::create_dir_all(&first).unwrap();
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(
            first.join("same.desktop"),
            "[Desktop Entry]\nType=Application\nName=First\nExec=first\n",
        )
        .unwrap();
        std::fs::write(
            second.join("same.desktop"),
            "[Desktop Entry]\nType=Application\nName=Second\nExec=second\n",
        )
        .unwrap();

        let apps = list_from_dirs(vec![first, second]);
        std::fs::remove_dir_all(temp).unwrap();

        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].name, "First");
    }
}
