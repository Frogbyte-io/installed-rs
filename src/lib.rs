mod app;
mod platform;

pub use app::{App, AppSource, InstalledApp};

// passthru static
#[inline(always)]
pub fn list() -> Result<impl Iterator<Item = InstalledApp>, Box<dyn std::error::Error>> {
    platform::list()
}
