//! Runs the real program on small folders of assets.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::{Duration, Instant, SystemTime},
};

use anyhow::{Context, Result, ensure};
use bevy::{
    asset::RenderAssetUsages,
    image::Image,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIZE: u32 = 16;
const MIP_LEVELS: u32 = 5;

/// A folder with one glTF file and one texture for each way a material can use one.
struct Project {
    root: PathBuf,
}

impl Project {
    fn new(name: &str) -> Result<Self> {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if root.exists() {
            fs::remove_dir_all(&root)?;
        }
        let project = Self { root };
        fs::create_dir_all(project.source())?;
        write_texture(&project.source().join("color.png"), 1)?;
        write_texture(&project.source().join("data.png"), 2)?;
        write_texture(&project.source().join("normal.png"), 3)?;
        write_meta(&project.source().join("data.png.meta"), false)?;
        write_meta(&project.source().join("normal.png.meta"), true)?;
        fs::write(
            project.source().join("scene.gltf"),
            r#"{
                "asset": { "version": "2.0" },
                "images": [{ "uri": "color.png" }, { "uri": "data.png" }, { "uri": "normal.png" }],
                "textures": [{ "source": 0 }, { "source": 1 }, { "source": 2 }],
                "materials": [{
                    "pbrMetallicRoughness": {
                        "baseColorTexture": { "index": 0 },
                        "metallicRoughnessTexture": { "index": 1 }
                    },
                    "normalTexture": { "index": 2 }
                }]
            }"#,
        )?;
        Ok(project)
    }

    fn source(&self) -> PathBuf {
        self.root.join("source")
    }

    fn output(&self) -> PathBuf {
        self.root.join("output")
    }

    fn process_into(&self, output: &Path) -> Result<Output> {
        run_program(&self.source(), output)
    }

    fn process(&self) -> Result<()> {
        let result = self.process_into(&self.output())?;
        ensure!(result.status.success(), "{}", stderr(&result));
        Ok(())
    }

    fn expect_failure(&self, file: &str, reason: &str) -> Result<()> {
        let result = self.process_into(&self.output())?;
        let message = stderr(&result);
        ensure!(!result.status.success(), "the program reported success");
        ensure!(
            message
                .lines()
                .any(|line| line.contains(file) && line.contains(reason)),
            "no line names {file} and says {reason:?}:\n{message}"
        );
        Ok(())
    }
}

fn run_program(source: &Path, output: &Path) -> Result<Output> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_process_assets"))
        .arg(source)
        .arg(output)
        // The BC set must not depend on the caller's environment.
        .env("BEVY_COMPRESSED_IMAGE_SAVER_ASTC", "8x8")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(120);
    while child.try_wait()?.is_none() {
        if Instant::now() > deadline {
            child.kill()?;
            anyhow::bail!("the program did not end by itself");
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok(child.wait_with_output()?)
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn write_texture(path: &Path, seed: u32) -> Result<()> {
    write_texture_of_size(path, seed, SIZE)
}

fn write_texture_of_size(path: &Path, seed: u32, size: u32) -> Result<()> {
    let pixels = (0..size * size)
        .flat_map(|pixel| [(pixel * seed) as u8, (pixel / size * 9) as u8, 200, 255])
        .collect();
    let image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.try_into_dynamic()?.to_rgb8().save(path)?;
    Ok(())
}

fn write_meta(path: &Path, is_normal_map: bool) -> Result<()> {
    let meta = format!(
        r#"(
            meta_format_version: "1.0",
            asset: Process(
                processor: "LoadTransformAndSave<ImageLoader, IdentityAssetTransformer<Image>, CompressedImageSaver>",
                settings: (
                    loader_settings: (
                        format: FromExtension,
                        is_srgb: false,
                        sampler: Default,
                        asset_usage: ("MAIN_WORLD | RENDER_WORLD"),
                    ),
                    transformer_settings: (),
                    saver_settings: (is_normal_map: {is_normal_map}),
                ),
            ),
        )"#
    );
    fs::write(path, meta)?;
    Ok(())
}

/// Reads every file below `root`, without the logs, which record the order of the work.
fn read_tree(root: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir()? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_none_or(|extension| extension != "log") {
                files.insert(path.strip_prefix(root)?.to_owned(), fs::read(&path)?);
            }
        }
    }
    Ok(files)
}

/// Runs `action` and returns the files below `root` that it wrote, even if their content is equal.
fn files_written_by(root: &Path, action: impl FnOnce() -> Result<()>) -> Result<Vec<String>> {
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1);
    for file in read_tree(root)?.keys() {
        File::options()
            .write(true)
            .open(root.join(file))?
            .set_modified(long_ago)?;
    }
    action()?;
    let mut written = Vec::new();
    for file in read_tree(root)?.keys() {
        if root.join(file).metadata()?.modified()? != long_ago {
            written.push(file.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(written)
}

/// Returns the Vulkan format and the number of mip levels from a KTX2 header.
fn format_and_levels(path: &Path) -> Result<(u32, u32)> {
    let bytes = fs::read(path)?;
    ensure!(bytes.starts_with(b"\xABKTX 20\xBB"), "not a KTX2 file");
    let number = |at: usize| -> Result<u32> {
        let field = bytes.get(at..at + 4).context("the header is too short")?;
        Ok(u32::from_le_bytes(field.try_into()?))
    };
    Ok((number(12)?, number(40)?))
}

#[test]
fn writes_the_right_format_for_each_use() -> Result<()> {
    const BC5_UNORM: u32 = 141;
    const BC7_UNORM: u32 = 145;
    const BC7_SRGB: u32 = 146;
    const ASTC_4X4_UNORM: u32 = 157;
    const ASTC_4X4_SRGB: u32 = 158;

    let project = Project::new("formats")?;
    project.process()?;
    for (file, format) in [
        ("bc/color.png", BC7_SRGB),
        ("bc/data.png", BC7_UNORM),
        ("bc/normal.png", BC5_UNORM),
        ("astc/color.png", ASTC_4X4_SRGB),
        ("astc/data.png", ASTC_4X4_UNORM),
        ("astc/normal.png", ASTC_4X4_UNORM),
    ] {
        assert_eq!(
            format_and_levels(&project.output().join(file))?,
            (format, MIP_LEVELS),
            "{file}"
        );
    }
    Ok(())
}

#[test]
fn processing_twice_gives_identical_files() -> Result<()> {
    let project = Project::new("twice")?;
    project.process()?;
    let first = read_tree(&project.output())?;
    assert!(!first.is_empty());

    let other_output = project.root.join("other_output");
    let result = project.process_into(&other_output)?;
    ensure!(result.status.success(), "{}", stderr(&result));
    assert!(first == read_tree(&other_output)?);

    let written = files_written_by(&project.output(), || project.process())?;
    assert_eq!(written, Vec::<String>::new());
    assert!(first == read_tree(&project.output())?);
    Ok(())
}

#[test]
fn changing_one_texture_processes_only_that_texture() -> Result<()> {
    let project = Project::new("one_change")?;
    project.process()?;
    let before = read_tree(&project.output())?;

    write_texture(&project.source().join("color.png"), 7)?;
    let written = files_written_by(&project.output(), || project.process())?;
    assert_eq!(
        written,
        [
            "astc/color.png",
            "astc/color.png.meta",
            "bc/color.png",
            "bc/color.png.meta"
        ]
    );
    let after = read_tree(&project.output())?;
    for file in ["astc/color.png", "bc/color.png"] {
        assert!(before[Path::new(file)] != after[Path::new(file)], "{file}");
    }
    Ok(())
}

#[test]
fn names_a_broken_texture_until_it_is_repaired() -> Result<()> {
    let project = Project::new("broken_texture")?;
    let texture = project.source().join("color.png");
    let good = fs::read(&texture)?;
    fs::write(&texture, &good[..good.len() / 2])?;
    project.expect_failure("color.png", "could not be processed")?;
    project.expect_failure("color.png", "could not be processed")?;

    fs::write(&texture, &good)?;
    project.process()
}

#[test]
fn names_a_texture_that_a_gpu_would_reject() -> Result<()> {
    let project = Project::new("odd_size")?;
    Image::new_fill(
        Extent3d {
            width: 30,
            height: 32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
    .try_into_dynamic()?
    .save(project.source().join("odd.png"))?;
    project.expect_failure("odd.png", "30 x 32")
}

#[test]
fn names_a_broken_gltf_file() -> Result<()> {
    let project = Project::new("broken_gltf")?;
    fs::write(project.source().join("broken.gltf"), "{")?;
    project.expect_failure("broken.gltf", "EOF")
}

#[test]
fn names_a_missing_texture() -> Result<()> {
    let project = Project::new("missing_texture")?;
    fs::remove_file(project.source().join("color.png"))?;
    project.expect_failure("scene.gltf", "color.png does not exist")
}

#[test]
fn names_a_normal_map_with_color_settings() -> Result<()> {
    let project = Project::new("wrong_meta")?;
    fs::remove_file(project.source().join("normal.png.meta"))?;
    project.expect_failure("normal.png", "is_normal_map: true")
}

#[test]
fn names_a_file_type_without_a_loader() -> Result<()> {
    let project = Project::new("no_loader")?;
    fs::write(project.source().join("music.ogg"), "")?;
    project.expect_failure("music.ogg", "no loader")
}

/// An empty folder for a test that needs more than one [`Project`] has.
fn empty_folder(name: &str) -> Result<PathBuf> {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if root.exists() {
        fs::remove_dir_all(&root)?;
    }
    fs::create_dir_all(&root)?;
    Ok(root)
}

/// Creates a folder with the kinds of files that Bevy deletes, overwrites or skips.
fn write_user_files(folder: &Path) -> Result<()> {
    fs::create_dir_all(folder.join("more"))?;
    fs::write(folder.join("notes.txt"), "notes")?;
    fs::write(folder.join("readme.md"), "read me")?;
    fs::write(folder.join("readme.md.meta"), "not from Bevy")?;
    fs::write(folder.join(".hidden"), "hidden")?;
    write_texture(&folder.join("more/color.png"), 5)
}

/// Windows normally has no `ln`, or one that copies instead. The tests of links stop early there.
fn can_make_links(folder: &Path) -> Result<bool> {
    let probe = folder.join("probe");
    fs::create_dir(folder.join("probe_target"))?;
    let can_make_links = make_link("probe_target", &probe).is_ok();
    if can_make_links {
        fs::remove_file(probe)?;
    } else {
        eprintln!("skipped: cannot make links here");
    }
    Ok(can_make_links)
}

fn make_link(target: &str, link: impl AsRef<Path>) -> Result<()> {
    let link = link.as_ref();
    Command::new("ln").args(["-s", target]).arg(link).status()?;
    ensure!(link.is_symlink(), "{} is not a link", link.display());
    Ok(())
}

/// Reads everything below `root`: the content of files, and `None` for folders.
fn snapshot(root: &Path) -> Result<BTreeMap<PathBuf, Option<Vec<u8>>>> {
    let mut entries = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in folder.read_dir()? {
            let path = entry?.path();
            let content = if path.is_dir() {
                folders.push(path.clone());
                None
            } else {
                Some(fs::read(&path)?)
            };
            entries.insert(path, content);
        }
    }
    Ok(entries)
}

/// Expects a message that names `culprit` and gives `advice`, and no change at all below `root`.
fn expect_refusal(
    root: &Path,
    source: &str,
    output: &str,
    culprit: &str,
    advice: &str,
) -> Result<()> {
    let before = snapshot(root)?;
    let result = run_program(&root.join(source), &root.join(output))?;
    let message = stderr(&result);
    ensure!(
        !result.status.success(),
        "{source} to {output}: the program reported success"
    );
    // Compares the end of the path only, because the program follows links in the folders above.
    let culprit = Path::new(culprit).display().to_string();
    ensure!(
        message.contains(&culprit) && message.contains(advice),
        "{source} to {output}: the message does not name {culprit} and say {advice:?}:\n{message}"
    );
    ensure!(
        before == snapshot(root)?,
        "{source} to {output}: files changed"
    );
    Ok(())
}

const OVERLAP: &str =
    "overlap, so processing would delete source files; choose an output folder where";
const NOT_OURS: &str = "choose another output folder, or delete it if it comes from an older";
const LINK: &str = "remove the link or choose another output folder";

#[test]
fn refuses_a_set_folder_that_overlaps_the_source() -> Result<()> {
    let root = empty_folder("overlap")?;
    for (source, output, set) in [
        ("equal/bc", "equal", "bc"),
        ("equal_astc/astc", "equal_astc", "astc"),
        ("source_in_set/bc/game", "source_in_set", "bc"),
        ("source_in_astc/astc/a/b", "source_in_astc", "astc"),
        ("set_in_source", "set_in_source", "bc"),
        ("deeper_in_source", "deeper_in_source/new/output", "bc"),
        ("parent/bc", "parent/bc/more/../..", "bc"),
        ("parent_of_new/bc", "parent_of_new/new/..", "bc"),
        ("parent_in_both/x/../bc/game", "parent_in_both/y/..", "bc"),
    ] {
        fs::create_dir_all(root.join("parent_in_both/x"))?;
        write_user_files(&root.join(source))?;
        expect_refusal(&root, source, output, set, OVERLAP)?;
    }
    Ok(())
}

#[test]
fn refuses_set_folders_that_it_did_not_make() -> Result<()> {
    let root = empty_folder("not_ours")?;
    write_user_files(&root.join("source"))?;
    for set in ["bc", "astc"] {
        let full = format!("full_{set}");
        write_user_files(&root.join(&full).join(set))?;
        expect_refusal(&root, "source", &full, set, NOT_OURS)?;

        let hidden = format!("hidden_{set}");
        fs::create_dir_all(root.join(&hidden).join(set))?;
        fs::write(root.join(&hidden).join(set).join(".hidden"), "hidden")?;
        expect_refusal(&root, "source", &hidden, set, NOT_OURS)?;

        let file = format!("file_{set}");
        fs::create_dir_all(root.join(&file))?;
        fs::write(root.join(&file).join(set), "a file")?;
        expect_refusal(&root, "source", &file, set, "choose another output folder")?;
    }
    Ok(())
}

#[test]
fn refuses_logs_that_it_did_not_make() -> Result<()> {
    let root = empty_folder("logs")?;
    write_user_files(&root.join("source"))?;
    for (output, log) in [("bc_log", "bc.log"), ("astc_log", "astc.log")] {
        fs::create_dir_all(root.join(output))?;
        fs::write(root.join(output).join(log), "Begin my own notes\n")?;
        expect_refusal(&root, "source", output, log, NOT_OURS)?;
    }
    Ok(())
}

#[test]
fn refuses_links_to_the_source() -> Result<()> {
    let root = empty_folder("links_to_source")?;
    if !can_make_links(&root)? {
        return Ok(());
    }
    write_user_files(&root.join("real/bc"))?;
    make_link("real", root.join("link"))?;
    expect_refusal(&root, "real/bc", "link", "real/bc", OVERLAP)?;
    expect_refusal(&root, "link/bc", "real", "real/bc", OVERLAP)?;
    expect_refusal(&root, "real/bc", "new/../link/new/..", "real/bc", OVERLAP)?;
    expect_refusal(&root, "real/bc", "link/bc/new", "real/bc/new/bc", OVERLAP)?;

    for set in ["bc", "astc"] {
        let output = format!("linked_{set}");
        fs::create_dir_all(root.join(&output))?;
        make_link("../real/bc", root.join(&output).join(set))?;
        expect_refusal(&root, "real/bc", &output, set, OVERLAP)?;
    }
    Ok(())
}

#[test]
fn refuses_links_to_other_folders() -> Result<()> {
    let project = Project::new("links_to_others")?;
    let root = &project.root;
    if !can_make_links(root)? {
        return Ok(());
    }
    write_user_files(&root.join("user"))?;
    fs::create_dir_all(root.join("empty"))?;

    fs::create_dir_all(root.join("new_output"))?;
    make_link("../empty", root.join("new_output/astc"))?;
    expect_refusal(root, "source", "new_output", "new_output/astc", LINK)?;

    project.process()?;
    fs::rename(root.join("output/astc"), root.join("old_astc"))?;
    make_link("../user", root.join("output/astc"))?;
    expect_refusal(root, "source", "output", "output/astc", LINK)?;

    fs::remove_file(root.join("output/astc"))?;
    make_link("../../user", root.join("output/bc/user"))?;
    expect_refusal(root, "source", "output", "output/bc/user", LINK)?;

    fs::remove_file(root.join("output/bc/user"))?;
    fs::remove_file(root.join("output/bc.log"))?;
    make_link("../user/notes.txt", root.join("output/bc.log"))?;
    expect_refusal(root, "source", "output", "output/bc.log", LINK)
}

#[test]
fn leaves_other_files_in_the_output_folder_alone() -> Result<()> {
    let project = Project::new("neighbours")?;
    write_user_files(&project.output())?;
    write_user_files(&project.output().join("other"))?;
    fs::create_dir_all(project.output().join("bc"))?;
    let before = snapshot(&project.output())?;
    project.process()?;
    project.process()?;

    let after = snapshot(&project.output())?;
    for (path, content) in &before {
        assert!(after.get(path) == Some(content), "{}", path.display());
    }
    Ok(())
}

#[test]
fn set_folders_hold_only_assets() -> Result<()> {
    let project = Project::new("only_assets")?;
    project.process()?;
    for set in ["bc", "astc"] {
        let files: Vec<_> = snapshot(&project.output().join(set))?
            .into_keys()
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect();
        assert_eq!(
            files,
            [
                "color.png",
                "color.png.meta",
                "data.png",
                "data.png.meta",
                "normal.png",
                "normal.png.meta",
                "scene.gltf",
                "scene.gltf.meta"
            ]
        );
    }
    Ok(())
}

#[test]
fn continues_a_killed_run() -> Result<()> {
    let project = Project::new("killed")?;
    // Large enough that it is still being compressed when the program is killed.
    write_texture_of_size(&project.source().join("color.png"), 1, 512)?;

    // Killing the usual command would leave the process it started for the set running.
    let mut child = Command::new(env!("CARGO_BIN_EXE_process_assets"))
        .args(["--one-set", "bc"])
        .arg(project.source())
        .arg(project.output())
        .env_remove("BEVY_COMPRESSED_IMAGE_SAVER_ASTC")
        .spawn()?;
    let log = project.output().join("bc.log");
    let read_log = || fs::read_to_string(&log).unwrap_or_default();
    while !read_log().contains("Begin color.png") {
        ensure!(child.try_wait()?.is_none(), "the program ended too early");
        thread::sleep(Duration::from_millis(1));
    }
    child.kill()?;
    child.wait()?;
    assert!(!read_log().contains("End color.png"));

    project.process()?;
    let clean_output = project.root.join("clean_output");
    let result = project.process_into(&clean_output)?;
    ensure!(result.status.success(), "{}", stderr(&result));
    assert!(read_tree(&project.output())? == read_tree(&clean_output)?);
    Ok(())
}

#[test]
fn continues_after_a_log_line_was_cut_short() -> Result<()> {
    let project = Project::new("cut_log")?;
    project.process()?;
    let before = read_tree(&project.output())?;
    fs::write(project.output().join("bc.log"), "Begin color.png\nEn")?;
    project.process()?;
    assert!(before == read_tree(&project.output())?);
    Ok(())
}
