use plist::Dictionary;

use crate::app::{push_unique, AppSource, InstalledApp};

#[inline]
fn read_key<'a>(dict: &'a Dictionary, key: &str) -> Option<&'a str> {
    dict.get(key).and_then(|v| v.as_string())
}

pub(crate) fn list() -> Result<impl Iterator<Item = InstalledApp>, Box<dyn std::error::Error>> {
    let sys_apps = std::fs::read_dir("/Applications")
        .ok()
        .into_iter()
        .flatten();
    let user_apps = std::env::var("HOME")
        .ok()
        .and_then(|home| std::fs::read_dir(home + "/Applications").ok())
        .into_iter()
        .flatten();

    Ok(sys_apps.chain(user_apps).filter_map(|entry| {
        let path = entry.ok()?.path();
        let plist_path = path.join("Contents").join("info.plist");
        let book = plist::Value::from_file(plist_path).ok()?;
        let dict = book.into_dictionary()?;
        Some(app_from_bundle(path.display().to_string(), dict))
    }))
}

fn app_from_bundle(source_path: String, dict: Dictionary) -> InstalledApp {
    let name = read_key(&dict, "CFBundleDisplayName")
        .or_else(|| read_key(&dict, "CFBundleName"))
        .unwrap_or_default();
    let id = read_key(&dict, "CFBundleIdentifier").unwrap_or_default();
    let executable = read_key(&dict, "CFBundleExecutable").unwrap_or_default();

    let mut app = InstalledApp::new(AppSource::MacosBundle);
    app.id = id.to_string();
    app.name = name.to_string();
    app.version = read_key(&dict, "CFBundleVersion")
        .unwrap_or_default()
        .to_string();
    app.publisher = publisher_from_bundle_id(id);
    app.executable = executable.to_string();
    app.executable_name = executable.to_string();
    app.launch_id = id.to_string();
    app.source_path = source_path;
    push_unique(&mut app.aliases, &app.name);
    push_unique(&mut app.aliases, &app.executable_name);
    push_unique(&mut app.aliases, &app.id);
    app
}

fn publisher_from_bundle_id(id: &str) -> String {
    let mut iter = id.split('.');
    let count = iter.clone().count();

    match count {
        1 | 2 => iter.next(),
        3 | 4 => iter.nth(1),
        _ => iter.next(),
    }
    .unwrap_or_default()
    .to_string()
}
