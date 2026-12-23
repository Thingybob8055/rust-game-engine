//! Runs Bevy's asset processor over a folder of source assets twice: once for GPUs with BC textures
//! and once for GPUs with ASTC textures. See `README.md`.

mod check;
mod output;
mod process;

use std::{
    env,
    ffi::OsStr,
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

use anyhow::{Context, Result, bail, ensure};

const DEFAULT_SOURCE: &str = "assets";
const DEFAULT_OUTPUT: &str = "target/processed_assets";

/// Marks a run of this same program that writes a single set.
const ONE_SET: &str = "--one-set";

/// Bevy's texture compressor writes ASTC blocks of the size named here, and BC when it is unset.
const ASTC_VARIABLE: &str = "BEVY_COMPRESSED_IMAGE_SAVER_ASTC";

struct TextureSet {
    folder: &'static str,
    astc_block: Option<&'static str>,
}

const SETS: [TextureSet; 2] = [
    TextureSet {
        folder: "bc",
        astc_block: None,
    },
    TextureSet {
        folder: "astc",
        astc_block: Some("4x4"),
    },
];

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let arguments: Vec<&OsStr> = arguments.iter().map(AsRef::as_ref).collect();
    match arguments[..] {
        [] => process_all_sets(Path::new(DEFAULT_SOURCE), Path::new(DEFAULT_OUTPUT)),
        [mode, set, source, output] if mode == ONE_SET => {
            process_one_set(set, Path::new(source), Path::new(output))
        }
        [source, output] => process_all_sets(Path::new(source), Path::new(output)),
        _ => bail!(
            "usage: process_assets [<source folder> <output folder>]\n\
             The default folders are {DEFAULT_SOURCE} and {DEFAULT_OUTPUT}."
        ),
    }
}

fn process_all_sets(source: &Path, output: &Path) -> Result<()> {
    let source = output::resolve(source)?;
    ensure!(
        source.is_dir(),
        "the source folder {} is not an existing folder",
        source.display()
    );
    let output = output::resolve(output)?;
    output::check_output(&source, &output)?;
    check::check_gltf_files(&source)?;

    for set in &SETS {
        run_one_set(set, &source, &output)
            .with_context(|| format!("the {} set is not complete", set.folder))?;
        let folder = output.join(set.folder);
        println!(
            "{}: {} bytes in {}",
            set.folder,
            total_size(&folder)?,
            folder.display()
        );
    }
    Ok(())
}

/// Uses a new process because Bevy reads the block size from the environment, and changing the
/// environment of a running program is unsafe.
fn run_one_set(set: &TextureSet, source: &Path, output: &Path) -> Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command.args([ONE_SET, set.folder]).arg(source).arg(output);
    match set.astc_block {
        Some(block) => command.env(ASTC_VARIABLE, block),
        None => command.env_remove(ASTC_VARIABLE),
    };
    let status = command.status()?;
    ensure!(status.success(), "processing stopped with {status}");
    Ok(())
}

/// Checks the output again, because this is the process that lets Bevy delete files.
fn process_one_set(set: &OsStr, source: &Path, output: &Path) -> Result<()> {
    let set = SETS
        .iter()
        .find(|known| set == known.folder)
        .with_context(|| format!("there is no set named {}", set.display()))?;
    let source = output::resolve(source)?;
    let output = output::resolve(output)?;
    output::check_output(&source, &output)?;
    output::claim_output(&output)?;
    process::process_folder(&source, &output.join(set.folder))
}

fn total_size(folder: &Path) -> Result<u64> {
    let mut size = 0;
    for file in list_files(folder)? {
        size += folder.join(file).metadata()?.len();
    }
    Ok(size)
}

/// Lists every file below `root`, relative to it and in a fixed order.
fn list_files(root: &Path) -> Result<Vec<PathBuf>> {
    fn visit(root: &Path, folder: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
        let entries = folder
            .read_dir()
            .with_context(|| format!("cannot read the folder {}", folder.display()))?;
        for entry in entries {
            let path = entry?.path();
            if path.is_dir() {
                visit(root, &path, files)?;
            } else {
                files.push(path.strip_prefix(root)?.to_owned());
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    visit(root, root, &mut files)?;
    files.sort();
    Ok(files)
}
