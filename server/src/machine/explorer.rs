//! Shows a file or the folder of the project where the user keeps theirs: in the file explorer of Windows under WSL,
//! else in the one of the desktop.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::{ApiError, Result};
use crate::fennec::Fennec;
use crate::preview::pages;

/// Shows a file of a conversation in its folder, or the folder of its project when no file is named.
pub fn show(app: &Fennec, id: &str, path: &str) -> Result<()> {
    let file = place_of(app, id, path)?;
    let (program, arguments) = command(&file, windows(&file).as_deref());
    let mut opened = Command::new(program)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| {
            ApiError::new(
                500,
                format!("No file explorer opens here: look in {}", file.display()),
            )
        })?;
    // Its code says nothing: the one of Windows is 1 when all went well.
    std::thread::spawn(move || opened.wait());
    Ok(())
}

/// Where a file is for the user: in their folder when it is the same there, else in the copy of the agent. Without a
/// name, their folder itself.
pub fn place_of(app: &Fennec, id: &str, path: &str) -> Result<PathBuf> {
    let c = app.store.get(id)?;
    if path.is_empty() {
        let folder = c.source.map(PathBuf::from).filter(|folder| folder.is_dir());
        return folder.ok_or_else(|| ApiError::missing("The folder of this project is not there"));
    }
    let work = app.store.copies(id).work();
    let made = pages::find(&work, path)?;
    let theirs = c
        .source
        .and_then(|source| pages::find(Path::new(&source), path).ok());
    Ok(theirs
        .filter(|theirs| is_same(theirs, &made))
        .unwrap_or(made))
}

/// Two files hold the same.
fn is_same(one: &Path, other: &Path) -> bool {
    let size = |path: &Path| fs::metadata(path).map(|file| file.len()).ok();
    size(one) == size(other)
        && matches!((fs::read(one), fs::read(other)), (Ok(one), Ok(other)) if one == other)
}

/// The address of a file for Windows, `None` out of WSL.
fn windows(file: &Path) -> Option<String> {
    let told = Command::new("wslpath").arg("-w").arg(file).output().ok()?;
    let address = String::from_utf8(told.stdout).ok()?;
    (told.status.success() && !address.trim().is_empty()).then(|| address.trim().to_owned())
}

/// What shows a place. A folder opens. Windows selects a file; elsewhere the folder that holds it opens.
fn command(place: &Path, windows: Option<&str>) -> (&'static str, Vec<String>) {
    let is_folder = place.is_dir();
    match windows {
        Some(address) if is_folder => ("explorer.exe", vec![address.into()]),
        // Two arguments: quotes around both would make it open another folder when there is a space in the address.
        Some(address) => ("explorer.exe", vec!["/select,".into(), address.into()]),
        None => {
            let holder = place.parent().filter(|_| !is_folder);
            let folder = holder.unwrap_or(place);
            ("xdg-open", vec![folder.to_string_lossy().into_owned()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_selects_the_file_and_the_others_open_its_folder() {
        let file = Path::new("/home/me/shop/my logo.png");
        let address = r"\\wsl.localhost\Ubuntu\home\me\shop\my logo.png";
        assert_eq!(
            command(file, Some(address)),
            ("explorer.exe", vec!["/select,".into(), address.into()])
        );
        assert_eq!(
            command(file, None),
            ("xdg-open", vec!["/home/me/shop".into()])
        );
    }
    #[test]
    fn a_folder_opens_itself() {
        let folder = tempfile::tempdir().unwrap();
        let shown = folder.path().to_string_lossy().into_owned();
        let address = r"\\wsl.localhost\Ubuntu\home\me\my shop";
        assert_eq!(
            command(folder.path(), Some(address)),
            ("explorer.exe", vec![address.into()])
        );
        assert_eq!(command(folder.path(), None), ("xdg-open", vec![shown]));
    }
}
