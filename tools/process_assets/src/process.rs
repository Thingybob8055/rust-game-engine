//! Runs Bevy's asset processor once, without a window or a GPU, and reports what failed.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Read,
    panic,
    path::{Path, PathBuf},
    process,
};

use anyhow::{Context, Result, ensure};
use bevy::{
    app::{App, TaskPoolOptions, TaskPoolPlugin, TaskPoolThreadAssignmentPolicy},
    asset::{
        AssetApp, AssetMode, AssetPath, AssetPlugin,
        processor::{AssetProcessor, FileTransactionLogFactory, ProcessStatus},
    },
    gltf::GltfPlugin,
    image::{CompressedImageFormatSupport, CompressedImageFormats, ImageLoader, ImagePlugin},
    log::{Level, LogPlugin},
    tasks::{block_on, futures::now_or_never},
    utils::default,
};

use crate::list_files;

/// Width and height of a block in both sets. GPUs reject a texture whose size is not a multiple.
const BLOCK_SIZE: u32 = 4;

/// Files that games never load by themselves: glTF buffers, notes and licenses.
const EXTENSIONS_WITHOUT_LOADER: [&str; 3] = ["bin", "md", ""];

/// Bevy's log of started and finished files. It is next to the set folder, not in it, because Bevy
/// would treat it as an asset there.
pub fn log_file(output: &Path) -> PathBuf {
    output.with_extension("log")
}

pub fn process_folder(source: &Path, output: &Path) -> Result<()> {
    let log_file = log_file(output);
    exit_on_panic(log_file.clone());

    let mut app = App::new();
    app.insert_resource(CompressedImageFormatSupport(CompressedImageFormats::NONE))
        .add_plugins((
            LogPlugin {
                level: Level::WARN,
                // Bevy warns that it does not watch for changes, which this tool does not want.
                filter: "bevy_asset::io::source=error".into(),
                ..default()
            },
            TaskPoolPlugin {
                task_pool_options: TaskPoolOptions {
                    // Bevy compresses on the I/O pool, which by default has a quarter of the cores.
                    io: TaskPoolThreadAssignmentPolicy {
                        min_threads: 1,
                        max_threads: usize::MAX,
                        percent: 1.0,
                        on_thread_spawn: None,
                        on_thread_destroy: None,
                    },
                    ..default()
                },
            },
            AssetPlugin {
                mode: AssetMode::Processed,
                file_path: path_text(source)?,
                processed_file_path: path_text(output)?,
                watch_for_changes_override: Some(false),
                use_asset_processor_override: Some(true),
                ..default()
            },
            ImagePlugin::default(),
            // Without its loader, Bevy marks every glTF file in the output as not loadable.
            GltfPlugin::default(),
        ))
        // Normally done by Bevy's renderer.
        .register_asset_loader(ImageLoader::new(CompressedImageFormats::NONE));

    let processor = app.world().resource::<AssetProcessor>().clone();
    processor
        .data()
        .set_log_factory(Box::new(FileTransactionLogFactory {
            file_path: log_file,
        }))?;

    app.finish();
    app.cleanup();
    app.update();
    block_on(processor.data().wait_until_finished());

    let mut problems = Vec::new();
    for file in list_files(source)? {
        if let Some(problem) = find_problem(&processor, source, output, &file)? {
            problems.push(format!("{}: {problem}", file.display()));
        }
    }
    ensure!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}

fn find_problem(
    processor: &AssetProcessor,
    source: &Path,
    output: &Path,
    file: &Path,
) -> Result<Option<String>> {
    let extension = file.extension().unwrap_or_default().to_string_lossy();
    if extension == "meta" {
        return Ok(None);
    }

    let asset_path = AssetPath::from(file.to_owned());
    // A file that its `.meta` file tells Bevy to ignore never gets a status.
    let status = now_or_never(processor.data().wait_until_processed(asset_path.clone()));
    if status == Some(ProcessStatus::Failed) {
        return Ok(Some("could not be processed, see the log above".into()));
    }

    let has_loader = now_or_never(processor.server().get_path_asset_loader(asset_path))
        .is_some_and(|loader| loader.is_ok());
    let has_meta = source.join(format!("{}.meta", file.display())).exists();
    if status == Some(ProcessStatus::Processed)
        && !has_loader
        && !has_meta
        && !EXTENSIONS_WITHOUT_LOADER.contains(&&*extension)
    {
        return Ok(Some(
            "this tool has no loader for the file type, so Bevy would refuse to load the output; \
             add the plugin with the loader to tools/process_assets"
                .into(),
        ));
    }

    let was_compressed = extension != "ktx2" && status == Some(ProcessStatus::Processed);
    if was_compressed && let Some(header) = Ktx2Header::read(&output.join(file))? {
        return Ok(header.problem());
    }
    Ok(None)
}

struct Ktx2Header {
    vulkan_format: u32,
    width: u32,
    height: u32,
}

impl Ktx2Header {
    /// Returns `None` for other file types.
    fn read(path: &Path) -> Result<Option<Self>> {
        const IDENTIFIER: &[u8] = b"\xABKTX 20\xBB\r\n\x1A\n";
        const SIZE: usize = 28;
        let mut header = Vec::new();
        File::open(path)
            .with_context(|| format!("cannot open {}", path.display()))?
            .take(SIZE as u64)
            .read_to_end(&mut header)?;
        if header.len() < SIZE || !header.starts_with(IDENTIFIER) {
            return Ok(None);
        }
        let number = |at: usize| {
            u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
        };
        Ok(Some(Self {
            vulkan_format: number(12),
            width: number(20),
            height: number(24),
        }))
    }

    fn problem(&self) -> Option<String> {
        // From VK_FORMAT_BC1_RGB_UNORM_BLOCK to VK_FORMAT_BC7_SRGB_BLOCK, and from
        // VK_FORMAT_ASTC_4x4_UNORM_BLOCK to VK_FORMAT_ASTC_12x12_SRGB_BLOCK.
        if !matches!(self.vulkan_format, 131..=146 | 157..=184) {
            return Some(
                "Bevy cannot compress its pixel format; save it with 8 bits per channel".into(),
            );
        }
        let (width, height) = (self.width, self.height);
        (width % BLOCK_SIZE != 0 || height % BLOCK_SIZE != 0).then(|| {
            format!(
                "is {width} x {height} pixels, but compressed textures need multiples of \
                 {BLOCK_SIZE}"
            )
        })
    }
}

/// Bevy counts a file whose task panicked as still in progress, so waiting for it would never end.
fn exit_on_panic(log_file: PathBuf) {
    let print_panic = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        print_panic(info);
        eprintln!("error: Bevy's asset processor crashed");
        let log = fs::read_to_string(&log_file).unwrap_or_default();
        for file in unfinished_files(&log) {
            eprintln!("error: {file} was not finished");
        }
        process::exit(1);
    }));
}

fn unfinished_files(log: &str) -> Vec<&str> {
    let mut unfinished = BTreeSet::new();
    for line in log.lines() {
        if let Some(file) = line.strip_prefix("Begin ") {
            unfinished.insert(file);
        } else if let Some(file) = line.strip_prefix("End ") {
            unfinished.remove(file);
        }
    }
    unfinished.into_iter().collect()
}

fn path_text(path: &Path) -> Result<String> {
    Ok(path
        .to_str()
        .with_context(|| format!("{} is not valid Unicode", path.display()))?
        .to_owned())
}
