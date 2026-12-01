use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process::Command,
};

use chrono::Local;
use tauri::{AppHandle, Manager};
use tempfile::NamedTempFile;

pub fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    let paths = app.path();
    paths
        .picture_dir()
        .or_else(|_| paths.home_dir().map(|home| home.join("Pictures")))
        .map(|pictures| pictures.join("Camera"))
        .map_err(|_| "Could not find your Pictures folder.".into())
}

pub fn save(folder: &Path, jpeg: &[u8]) -> Result<String, String> {
    save_jpeg(folder, jpeg).map_err(|error| {
        let reason = match error.kind() {
            ErrorKind::AlreadyExists if folder.is_file() => {
                "A file named Camera is blocking the photo folder. Move it and try again.".into()
            }
            ErrorKind::PermissionDenied => {
                "Check that you have permission to write to the photo folder.".into()
            }
            ErrorKind::StorageFull => "Free some disk space and try again.".into(),
            _ => error.to_string(),
        };
        format!("Could not save the photo. {reason}")
    })
}

fn save_jpeg(folder: &Path, jpeg: &[u8]) -> std::io::Result<String> {
    fs::create_dir_all(folder)?;
    let mut photo = NamedTempFile::new_in(folder)?;
    photo.write_all(jpeg)?;
    photo.as_file().sync_all()?;

    // Publish a complete file in one step. Rapid shots and separate Camera
    // windows can share a timestamp without overwriting each other's photos.
    let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S");
    for index in 0.. {
        let name = if index == 0 {
            format!("{timestamp}.jpg")
        } else {
            format!("{timestamp}-{index}.jpg")
        };
        match photo.persist_noclobber(folder.join(&name)) {
            Ok(_) => return Ok(name),
            Err(error) if error.error.kind() == ErrorKind::AlreadyExists => photo = error.file,
            Err(error) => return Err(error.error),
        }
    }
    unreachable!()
}

pub fn open(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("Could not open the photo folder. {error}"))?;
    let status = Command::new("xdg-open")
        .arg(folder)
        .status()
        .map_err(|error| format!("Could not open the photo folder. {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Could not open the photo folder. Check your default file manager.".into())
    }
}
