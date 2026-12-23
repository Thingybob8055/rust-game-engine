//! Protects the user's files from Bevy, which deletes every file in a set folder that does not come
//! from the source folder, and empties the whole set folder when it cannot read its log.

use std::{
    fs,
    io::ErrorKind,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, Result, ensure};

use crate::{SETS, process::log_file};

/// Its presence in the output folder means that the set folders and logs there are this tool's own.
///
/// It is next to the set folders because Bevy may empty those, and because games ship them.
const MARKER: &str = "made_by_process_assets.txt";

const MARKER_TEXT: &str = "\
The process_assets tool made the bc and astc folders and the .log files next to this file.
It deletes and overwrites files there, so do not keep your own files in them.
";

/// Fails if processing could delete or overwrite a file that this tool did not write. Changes
/// nothing. Both paths must come from [`resolve`].
pub fn check_output(source: &Path, output: &Path) -> Result<()> {
    let is_ours = output.join(MARKER).is_file();
    for set in &SETS {
        let folder = output.join(set.folder);
        let log = log_file(&folder);

        let resolved = resolve(&folder)?;
        ensure!(
            !resolved.starts_with(source) && !source.starts_with(&resolved),
            "the output folder {} and the source folder {} overlap, so processing would delete \
             source files; choose an output folder where they do not",
            folder.display(),
            source.display()
        );
        if !is_ours {
            for (path, is_unused) in [(&folder, is_empty(&folder)?), (&log, !log.exists())] {
                ensure!(
                    is_unused,
                    "{} has no record of being made by this tool, which would delete or overwrite \
                     it; choose another output folder, or delete it if it comes from an older \
                     version of this tool",
                    path.display()
                );
            }
        }
        refuse_links(&folder)?;
        refuse_links(&log)?;
    }
    Ok(())
}

/// Marks the set folders as this tool's own. Must run before Bevy writes to them, so that the next
/// run can continue if this one is killed.
pub fn claim_output(output: &Path) -> Result<()> {
    let marker = output.join(MARKER);
    if !marker.is_file() {
        fs::create_dir_all(output)
            .with_context(|| format!("cannot create the folder {}", output.display()))?;
        fs::write(&marker, MARKER_TEXT)
            .with_context(|| format!("cannot write {}", marker.display()))?;
    }
    Ok(())
}

/// Makes a path absolute and follows every link and `..` in it, even if its end does not exist yet.
pub fn resolve(path: &Path) -> Result<PathBuf> {
    let mut resolved = PathBuf::new();
    for component in std::path::absolute(path)?.components() {
        match component {
            // On Windows, `C:` without a slash means the current folder of that drive.
            Component::Prefix(_) => {
                resolved.push(component);
                continue;
            }
            Component::ParentDir => {
                resolved.pop();
            }
            _ => resolved.push(component),
        }
        resolved = match resolved.symlink_metadata() {
            Err(error) if error.kind() == ErrorKind::NotFound => resolved,
            _ => resolved.canonicalize().with_context(|| {
                format!(
                    "cannot open {}; repair or remove it, or choose another folder",
                    resolved.display()
                )
            })?,
        };
    }
    Ok(resolved)
}

fn is_empty(folder: &Path) -> Result<bool> {
    match folder.read_dir() {
        Ok(mut entries) => Ok(entries.next().is_none()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(true),
        Err(error) => Err(error).with_context(|| {
            format!(
                "cannot read {} as a folder; choose another output folder",
                folder.display()
            )
        }),
    }
}

/// Bevy follows links, so it would delete files outside the set folder.
fn refuse_links(path: &Path) -> Result<()> {
    let metadata = match path.symlink_metadata() {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        metadata => metadata.with_context(|| format!("cannot open {}", path.display()))?,
    };
    ensure!(
        !metadata.is_symlink(),
        "{} is a link, and this tool would delete or overwrite files behind it; remove the link \
         or choose another output folder",
        path.display()
    );
    if metadata.is_dir() {
        for entry in path.read_dir()? {
            refuse_links(&entry?.path())?;
        }
    }
    Ok(())
}
