//! Backend persistence: small JSON files in the app's config directory.
//! User settings join them in Phase 6.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::button::Placement;

const PLACEMENT_FILE: &str = "button-position.json";

fn placement_path(app: &AppHandle) -> Option<PathBuf> {
    Some(app.path().app_config_dir().ok()?.join(PLACEMENT_FILE))
}

/// `None` on first launch, or if the file cannot be read or parsed.
pub fn load_placement(app: &AppHandle) -> Option<Placement> {
    read(&placement_path(app)?)
}

pub fn save_placement(app: &AppHandle, placement: &Placement) -> io::Result<()> {
    let path = placement_path(app).ok_or(io::ErrorKind::NotFound)?;
    write(&path, placement)
}

fn read(path: &Path) -> Option<Placement> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

/// Writes through a temporary file, so a crash cannot leave half a file behind.
fn write(path: &Path, placement: &Placement) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(placement)?)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Edge;

    #[test]
    fn placement_survives_a_round_trip_and_bad_files_are_ignored() {
        let directory =
            std::env::temp_dir().join(format!("assistive-button-{}", std::process::id()));
        let path = directory.join(PLACEMENT_FILE);
        assert_eq!(read(&path), None);

        let placement = Placement {
            monitor: Some(r"\\.\DISPLAY2".into()),
            edge: Edge::Bottom,
            ratio: 0.75,
        };
        write(&path, &placement).unwrap();
        // A second write must replace the first.
        write(&path, &placement).unwrap();
        assert_eq!(read(&path), Some(placement));

        fs::write(&path, "not json").unwrap();
        assert_eq!(read(&path), None);
        fs::remove_dir_all(directory).unwrap();
    }
}
