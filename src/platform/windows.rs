use std::error::Error;

use winreg::enums::*;
use winreg::reg_key::RegKey;
use winreg::HKEY;

use crate::app::{executable_name, push_unique, AppSource, InstalledApp};

struct AppList {
    uninstalls: RegKey,
    index: usize,
}

impl Iterator for AppList {
    type Item = InstalledApp;

    fn next(&mut self) -> Option<Self::Item> {
        let key = self.uninstalls.enum_keys().nth(self.index)?.ok()?;
        self.index += 1;
        let reg = self.uninstalls.open_subkey(&key).ok()?;
        app_from_registry_key(key, reg)
    }
}

impl AppList {
    fn new(hive: HKEY, path: &str) -> Result<Self, Box<dyn Error>> {
        let hive = RegKey::predef(hive);
        let uninstalls = hive.open_subkey(path)?;

        Ok(AppList {
            uninstalls,
            index: 0,
        })
    }
}

pub(crate) fn list() -> Result<impl Iterator<Item = InstalledApp>, Box<dyn Error>> {
    let system_apps = AppList::new(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    )
    .ok()
    .into_iter()
    .flatten();
    let system_apps_32 = AppList::new(
        HKEY_LOCAL_MACHINE,
        "SOFTWARE\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    )
    .ok()
    .into_iter()
    .flatten();
    let user_apps = AppList::new(
        HKEY_CURRENT_USER,
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    )
    .ok()
    .into_iter()
    .flatten();
    let user_apps_32 = AppList::new(
        HKEY_CURRENT_USER,
        "SOFTWARE\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    )
    .ok()
    .into_iter()
    .flatten();

    Ok(system_apps
        .chain(system_apps_32)
        .chain(user_apps)
        .chain(user_apps_32))
}

fn app_from_registry_key(registry_id: String, reg: RegKey) -> Option<InstalledApp> {
    let name = get_value(&reg, "DisplayName");
    if name.trim().is_empty() {
        return None;
    }

    let display_icon = get_value(&reg, "DisplayIcon");
    let install_location = get_value(&reg, "InstallLocation");
    let uninstall_string = get_value(&reg, "UninstallString");
    let executable = first_non_empty([display_icon.as_str(), uninstall_string.as_str()]);

    let mut app = InstalledApp::new(AppSource::WindowsRegistry);
    app.id = registry_id;
    app.name = name;
    app.version = get_value(&reg, "DisplayVersion");
    app.publisher = get_value(&reg, "Publisher");
    app.executable = executable.to_string();
    app.executable_name = executable_name(executable);
    app.launch_id = app.executable_name.clone();
    app.source_path = install_location;
    push_unique(&mut app.aliases, &app.name);
    push_unique(&mut app.aliases, &app.executable_name);
    Some(app)
}

fn get_value(reg: &RegKey, name: &str) -> String {
    reg.get_value::<String, &str>(name).unwrap_or_default()
}

fn first_non_empty<'a>(values: impl IntoIterator<Item = &'a str>) -> &'a str {
    values
        .into_iter()
        .find(|value| !value.trim().is_empty())
        .unwrap_or_default()
}
