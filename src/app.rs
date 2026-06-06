use std::borrow::Cow;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AppSource {
    WindowsRegistry,
    MacosBundle,
    LinuxDesktopEntry,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InstalledApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub executable: String,
    pub executable_name: String,
    pub launch_id: String,
    pub source_path: String,
    pub source: AppSource,
    pub aliases: Vec<String>,
}

impl InstalledApp {
    pub fn new(source: AppSource) -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            version: String::new(),
            publisher: String::new(),
            executable: String::new(),
            executable_name: String::new(),
            launch_id: String::new(),
            source_path: String::new(),
            source,
            aliases: Vec::new(),
        }
    }

    pub fn name(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.name)
    }

    pub fn publisher(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.publisher)
    }

    pub fn version(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.version)
    }

    pub fn id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.id)
    }

    pub fn executable(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.executable)
    }

    pub fn executable_name(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.executable_name)
    }

    pub fn launch_id(&self) -> Cow<'_, str> {
        Cow::Borrowed(&self.launch_id)
    }

    pub fn matching_hints(&self) -> Vec<Cow<'_, str>> {
        let mut hints = Vec::new();
        push_hint(&mut hints, &self.name);
        push_hint(&mut hints, &self.executable_name);
        push_hint(&mut hints, &self.launch_id);
        push_hint(&mut hints, &self.id);
        for alias in &self.aliases {
            push_hint(&mut hints, alias);
        }
        hints
    }

    pub fn dump(&self) -> String {
        format!("{:#?}", self)
    }
}

pub type App = InstalledApp;

pub(crate) fn executable_name(command: &str) -> String {
    let command = command.trim();
    if command.is_empty() {
        return String::new();
    }

    let first = first_command_token(command);
    let path = first.trim_matches('"').trim_matches('\'');
    path.rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .trim_end_matches(".exe")
        .to_string()
}

pub(crate) fn push_unique(values: &mut Vec<String>, value: impl AsRef<str>) {
    let value = value.as_ref().trim();
    if value.is_empty() {
        return;
    }
    if !values
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(value))
    {
        values.push(value.to_string());
    }
}

fn push_hint<'a>(hints: &mut Vec<Cow<'a, str>>, value: &'a str) {
    if value.trim().is_empty() {
        return;
    }
    if !hints
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(value))
    {
        hints.push(Cow::Borrowed(value));
    }
}

fn first_command_token(command: &str) -> &str {
    let trimmed = command.trim_start();
    if let Some(rest) = trimmed.strip_prefix('"') {
        return rest.split('"').next().unwrap_or_default();
    }
    if let Some(rest) = trimmed.strip_prefix('\'') {
        return rest.split('\'').next().unwrap_or_default();
    }
    trimmed.split_whitespace().next().unwrap_or_default()
}
