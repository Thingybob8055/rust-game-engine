# process_assets

Compresses the textures in `assets/` twice: into BC for desktop GPUs, and into ASTC for phones and tablets. It runs Bevy's own asset processor once per format, because Bevy writes one format per run.

## Run it

From the root of the repository:

```sh
cargo run -p process_assets
```

This reads `assets/` and writes `target/processed_assets/bc/` and `target/processed_assets/astc/`, which git ignores. To use other folders, add both: `cargo run -p process_assets -- <source folder> <output folder>`.

It needs a C++ compiler, and on Linux also Bevy's [system packages](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md).

- **Only changed files are processed again.** Bevy compares a hash of each file and its `.meta` file. Delete the output folder after updating Bevy or this tool, because the hash does not cover them.
- **The same input gives the same bytes** on the same machine. The ASTC encoder is built without its option for identical results across CPU types, so another CPU may give different bytes.
- **It deletes files in its own output.** Bevy removes everything in `bc/` and `astc/` that does not come from the source folder, so don't keep your own files there.
- **A stopped run can be continued.** Run the tool again with the same folders.
- **Broken input stops the tool** with a non-zero exit code and a message that names the file. The output is then incomplete, so don't ship it.

## What it writes

`bc/` and `astc/` are what you ship. The files next to them are for the tool: `made_by_process_assets.txt` records that it made this output, and `bc.log` and `astc.log` let Bevy continue a stopped run.

Before it writes anything, the tool stops if:

- a set folder and the source folder overlap, also through links or `..`
- there is no `made_by_process_assets.txt`, but `bc/` or `astc/` has files in it, or `bc.log` or `astc.log` exists; delete them if they come from an older version of the tool
- a set folder or log is a link, or a set folder contains one

Each output folder has the same file names as `assets/`. A processed `.png` or `.jpg` keeps its name but holds KTX2 data, with all mipmaps and Zstandard compression. The `.meta` file next to it tells Bevy so, and must be shipped with it.

| Texture | BC | ASTC |
| --- | --- | --- |
| Colour | BC7, sRGB | 4x4, sRGB |
| Metallic-roughness, occlusion | BC7, linear | 4x4, linear |
| Normal map | BC5, linear | 4x4, linear |

**Normal maps keep only X and Y, and the two formats store them in different channels.** A shader must read `.rg` from BC5 and `.ag` from ASTC, then compute Z as `sqrt(1 - x² - y²)`.

Other files are copied unchanged.

## Add a texture

Bevy treats a texture as colour unless a `.meta` file next to it says otherwise. The tool compares these files with how the glTF materials use each texture, and stops if they disagree.

| Texture | `is_srgb` | `is_normal_map` | `.meta` file |
| --- | --- | --- | --- |
| Colour, emissive | `true` | `false` | Only needed with transparency |
| Metallic-roughness, occlusion | `false` | `false` | Needed |
| Normal map | `false` | `true` | Needed |

Copy a `.meta` file from `assets/scenes/reference/textures/` and change these values. Keep `output_alpha_mode: Straight`: glTF expects it, and Bevy's default multiplies the colour by the alpha.

The tool also stops for:

- a width or height that is not a multiple of 4, because GPUs reject it
- 16 bits per channel, because Bevy would leave the texture uncompressed
- an image stored inside a glTF file, because Bevy would not compress it
- a file type for which the tool has no Bevy loader, because Bevy would mark the output as not loadable

Two things are not checked:

- a normal map that no glTF core material uses, such as one that only an extension or a game uses
- files that are already `.ktx2`, which are copied
