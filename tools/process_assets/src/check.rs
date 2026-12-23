//! Checks glTF files before processing, because Bevy's processor copies them without reading them.
//!
//! Bevy's processor also cannot know what a texture is for. It takes that from the texture's `.meta`
//! file, and treats a texture without one as colour. A normal map without a `.meta` file would
//! therefore be compressed wrongly and without any message.

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, anyhow, bail, ensure};
use bevy::{
    asset::{
        meta::{AssetAction, AssetMeta},
        processor::{LoadTransformAndSave, LoadTransformAndSaveSettings},
        transformer::IdentityAssetTransformer,
    },
    gltf::gltf::{self, Gltf, material::AlphaMode},
    image::{
        CompressedImageSaver, CompressedImageSaverSettings, Image, ImageCompressorAlphaMode,
        ImageLoader, ImageLoaderSettings,
    },
};

use crate::list_files;

type CompressTexture =
    LoadTransformAndSave<ImageLoader, IdentityAssetTransformer<Image>, CompressedImageSaver>;
type CompressTextureSettings =
    LoadTransformAndSaveSettings<ImageLoaderSettings, (), CompressedImageSaverSettings>;

#[derive(Clone, Copy)]
enum TextureUse {
    Color,
    Data,
    NormalMap,
}

/// Fails with one line per problem, each naming the file to fix.
pub fn check_gltf_files(source: &Path) -> Result<()> {
    let mut problems = Vec::new();
    for file in list_files(source)? {
        let is_gltf = file
            .extension()
            .is_some_and(|extension| extension == "gltf" || extension == "glb");
        if is_gltf && let Err(error) = check_gltf(source, &file, &mut problems) {
            problems.push(format!("{}: {error:#}", file.display()));
        }
    }
    problems.sort();
    problems.dedup();
    ensure!(problems.is_empty(), "{}", problems.join("\n"));
    Ok(())
}

fn check_gltf(source: &Path, file: &Path, problems: &mut Vec<String>) -> Result<()> {
    let gltf = Gltf::from_slice(&fs::read(source.join(file))?)?;
    let folder = file.parent().unwrap_or(Path::new(""));

    for buffer in gltf.buffers() {
        if let gltf::buffer::Source::Uri(uri) = buffer.source()
            && !uri.starts_with("data:")
        {
            let path = folder.join(decode_uri(uri)?);
            let size = fs::metadata(source.join(&path))
                .with_context(|| format!("cannot open its buffer {}", path.display()))?
                .len();
            ensure!(
                size >= buffer.length() as u64,
                "its buffer {} has {size} bytes instead of {}",
                path.display(),
                buffer.length()
            );
        }
    }

    for image in gltf.images() {
        let path = image_path(folder, &image)?;
        ensure!(
            source.join(&path).is_file(),
            "its texture {} does not exist",
            path.display()
        );
    }

    for material in gltf.materials() {
        let pbr = material.pbr_metallic_roughness();
        let uses = [
            (
                pbr.base_color_texture().map(|info| info.texture()),
                TextureUse::Color,
            ),
            (
                material.emissive_texture().map(|info| info.texture()),
                TextureUse::Color,
            ),
            (
                pbr.metallic_roughness_texture().map(|info| info.texture()),
                TextureUse::Data,
            ),
            (
                material.occlusion_texture().map(|info| info.texture()),
                TextureUse::Data,
            ),
            (
                material.normal_texture().map(|info| info.texture()),
                TextureUse::NormalMap,
            ),
        ];
        for (texture, texture_use) in uses {
            let Some(texture) = texture else { continue };
            let path = image_path(folder, &texture.source())?;
            let is_transparent = material.alpha_mode() != AlphaMode::Opaque
                || is_png_with_alpha(&fs::read(source.join(&path))?);
            if let Err(error) = check_texture(source, &path, texture_use, is_transparent) {
                problems.push(format!("{}: {error:#}", path.display()));
            }
        }
    }
    Ok(())
}

fn check_texture(
    source: &Path,
    path: &Path,
    texture_use: TextureUse,
    is_transparent: bool,
) -> Result<()> {
    let settings = texture_settings(&source.join(path))?;
    let is_srgb = settings.loader_settings.is_srgb;
    let is_normal_map = settings.saver_settings.is_normal_map;
    match texture_use {
        TextureUse::Color => ensure!(
            is_srgb && !is_normal_map,
            "a glTF material uses it as colour, so its .meta file must set `is_srgb: true` and \
             `is_normal_map: false`"
        ),
        TextureUse::Data => ensure!(
            !is_srgb && !is_normal_map,
            "a glTF material uses it as metallic-roughness or occlusion data, so its .meta file \
             must set `is_srgb: false` and `is_normal_map: false`"
        ),
        TextureUse::NormalMap => ensure!(
            !is_srgb && is_normal_map,
            "a glTF material uses it as a normal map, so its .meta file must set `is_srgb: false` \
             and `is_normal_map: true`"
        ),
    }
    // glTF defines alpha as straight. Bevy's default multiplies the colour by it.
    ensure!(
        !is_transparent
            || settings.saver_settings.output_alpha_mode != ImageCompressorAlphaMode::Premultiplied,
        "it can have transparency, so its .meta file must set `output_alpha_mode: Straight`"
    );
    Ok(())
}

/// Reads the settings that Bevy's processor will use for this texture.
fn texture_settings(texture: &Path) -> Result<CompressTextureSettings> {
    let mut meta_path = texture.as_os_str().to_owned();
    meta_path.push(".meta");
    let meta_path = PathBuf::from(meta_path);
    if !meta_path.exists() {
        return Ok(CompressTextureSettings::default());
    }
    let meta = AssetMeta::<(), CompressTexture>::deserialize(&fs::read(meta_path)?)
        .context("its .meta file is not valid")?;
    match meta.asset {
        AssetAction::Process { settings, .. } => Ok(settings),
        AssetAction::Load { .. } | AssetAction::Ignore => {
            bail!("its .meta file turns compression off")
        }
    }
}

fn image_path(folder: &Path, image: &gltf::Image) -> Result<PathBuf> {
    match image.source() {
        gltf::image::Source::Uri { uri, .. } if !uri.starts_with("data:") => {
            Ok(folder.join(decode_uri(uri)?))
        }
        _ => bail!(
            "image {} is stored inside the glTF file, where it cannot be compressed; save it as a \
             separate file",
            image.index()
        ),
    }
}

/// Turns `my%20texture.png` into `my texture.png`.
fn decode_uri(uri: &str) -> Result<String> {
    let mut parts = uri.split('%');
    let mut bytes = parts.next().unwrap_or_default().as_bytes().to_vec();
    for part in parts {
        let code = part
            .get(..2)
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            .ok_or_else(|| anyhow!("the file name {uri} is not a valid URI"))?;
        bytes.push(code);
        bytes.extend_from_slice(&part.as_bytes()[2..]);
    }
    Ok(String::from_utf8(bytes)?)
}

/// Reads the colour type from the PNG header.
fn is_png_with_alpha(bytes: &[u8]) -> bool {
    const ALPHA_BIT: u8 = 4;
    bytes.starts_with(b"\x89PNG") && bytes.get(25).is_some_and(|kind| kind & ALPHA_BIT != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_assets_in_this_repository() -> Result<()> {
        check_gltf_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets"))
    }

    #[test]
    fn decodes_file_names() -> Result<()> {
        assert_eq!(decode_uri("a%20b%C3%A9.png")?, "a b\u{e9}.png");
        assert!(decode_uri("100%.png").is_err());
        Ok(())
    }
}
