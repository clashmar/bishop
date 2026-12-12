use crate::tilemap::aseprite_import::grid_sheet::{
    source_resource_key, validate_source_file,
};
use engine_core::assets::{AssetKind, AssetRegistry};
use engine_core::storage::path_utils::resources_folder_current;
use engine_core::storage::resource_manifest::ResourceKey;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Debug)]
pub(super) struct ImportPaths {
    pub source_key: ResourceKey,
    pub source_path: PathBuf,
    pub sprite_path: PathBuf,
    pub sprite_asset_path: PathBuf,
    pub copy_source: bool,
    pub set_name: String,
}

pub(super) fn import_paths(source_file: &Path) -> Result<ImportPaths, String> {
    validate_source_file(source_file)?;
    let file_name = source_file
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .ok_or_else(|| "Aseprite source file name is not valid UTF-8".to_string())?;
    let set_name = source_file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .ok_or_else(|| "Aseprite source file has no name".to_string())?
        .to_string();
    let resources_root = resources_folder_current();
    let canonical_resources_root = resources_root
        .canonicalize()
        .map_err(|error| format!("Failed to resolve Resources directory: {error}"))?;
    let canonical_source = source_file
        .canonicalize()
        .map_err(|error| format!("Failed to resolve Aseprite source: {error}"))?;
    let absolute_source = if source_file.is_absolute() {
        source_file.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("Failed to resolve current directory: {error}"))?
            .join(source_file)
    };
    if absolute_source.starts_with(&resources_root)
        && !canonical_source.starts_with(&canonical_resources_root)
    {
        return Err("Aseprite source path resolves outside Resources".to_string());
    }
    let (source_relative_path, copy_source) = match canonical_source.strip_prefix(&canonical_resources_root) {
        Ok(relative_path) => (relative_path.to_path_buf(), false),
        Err(_) => (
            Path::new("assets").join("tile_sources").join(file_name),
            true,
        ),
    };
    let source_key = source_resource_key(&source_relative_path)?;
    let asset_root = AssetRegistry::asset_folder(AssetKind::Sprite);
    let sprite_file_name = Path::new(file_name)
        .with_extension("png")
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Aseprite source file name cannot produce a PNG".to_string())?
        .to_string();
    let sprite_resource_path = if !copy_source && source_relative_path.starts_with(&asset_root) {
        source_relative_path.with_extension("png")
    } else {
        asset_root.join("sprites").join(sprite_file_name)
    };
    let sprite_asset_path = sprite_resource_path
        .strip_prefix(&asset_root)
        .map(Path::to_path_buf)
        .map_err(|_| "Derived sprite path is outside the asset folder".to_string())?;
    ResourceKey::from_native(&sprite_resource_path)
        .map_err(|error| format!("Invalid derived sprite path: {error}"))?;
    Ok(ImportPaths {
        source_key,
        source_path: if copy_source {
            resources_root.join(&source_relative_path)
        } else {
            canonical_source
        },
        sprite_path: resources_root.join(sprite_resource_path),
        sprite_asset_path,
        copy_source,
        set_name,
    })
}

pub(super) fn create_parent_directories(
    targets: &[&Path],
    resources_root: &Path,
) -> Result<Vec<PathBuf>, String> {
    let canonical_root = resources_root
        .canonicalize()
        .map_err(|error| format!("Failed to resolve Resources directory: {error}"))?;
    let mut created = Vec::new();
    for target in targets {
        let parent = target
            .parent()
            .ok_or_else(|| "Import destination has no parent folder".to_string())?;
        let relative_parent = parent
            .strip_prefix(resources_root)
            .map_err(|_| "Import destination is outside Resources".to_string())?;
        let mut current = resources_root.to_path_buf();
        for component in relative_parent.components() {
            let Component::Normal(segment) = component else {
                remove_created_directories(&created);
                return Err("Import destination contains an unsafe path".to_string());
            };
            current.push(segment);
            if current.exists() {
                let canonical = match current.canonicalize() {
                    Ok(canonical) => canonical,
                    Err(error) => {
                        remove_created_directories(&created);
                        return Err(format!("Failed to resolve import folder: {error}"));
                    }
                };
                if !canonical.starts_with(&canonical_root) {
                    remove_created_directories(&created);
                    return Err("Import destination resolves outside Resources".to_string());
                }
                if !current.is_dir() {
                    remove_created_directories(&created);
                    return Err("Import destination parent is not a directory".to_string());
                }
            } else {
                if let Err(error) = fs::create_dir(&current) {
                    remove_created_directories(&created);
                    return Err(format!("Failed to create import folder: {error}"));
                }
                created.push(current.clone());
            }
        }
    }
    Ok(created)
}

pub(super) fn replace_file_atomically(
    path: &Path,
    expected_contents: &[u8],
    replacement: &[u8],
) -> Result<(), String> {
    replace_file_with(path, expected_contents, replacement, write_new_file)
}

fn replace_file_with(
    path: &Path,
    expected_contents: &[u8],
    replacement: &[u8],
    write_temporary: impl FnOnce(&Path, &[u8]) -> std::io::Result<()>,
) -> Result<(), String> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEMPORARY_ID: AtomicUsize = AtomicUsize::new(1);

    let current_contents = fs::read(path)
        .map_err(|error| format!("Failed to read tile-set sprite before replacement: {error}"))?;
    if current_contents != expected_contents {
        return Err("Tile-set sprite changed after the refresh preview".to_string());
    }
    let parent = path
        .parent()
        .ok_or_else(|| "Tile-set sprite path has no parent folder".to_string())?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "Tile-set sprite file name is not valid UTF-8".to_string())?;
    let (temporary_path, backup_path) = loop {
        let id = NEXT_TEMPORARY_ID.fetch_add(1, Ordering::Relaxed);
        let suffix = format!("{}-{id}", std::process::id());
        let temporary = parent.join(format!(".{file_name}.bishop-temp-{suffix}"));
        let backup = parent.join(format!(".{file_name}.bishop-backup-{suffix}"));
        if !temporary.exists() && !backup.exists() {
            break (temporary, backup);
        }
    };
    if let Err(error) = write_temporary(&temporary_path, replacement) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("Failed to write refreshed tile-set sprite: {error}"));
    }
    if let Err(error) = fs::rename(path, &backup_path) {
        let _ = fs::remove_file(&temporary_path);
        return Err(format!("Failed to stage tile-set sprite replacement: {error}"));
    }
    if let Err(error) = fs::rename(&temporary_path, path) {
        let restore_error = fs::rename(&backup_path, path).err();
        let _ = fs::remove_file(&temporary_path);
        return Err(match restore_error {
            Some(restore_error) => format!(
                "Failed to install refreshed tile-set sprite: {error}; restoring original also failed: {restore_error}"
            ),
            None => format!("Failed to install refreshed tile-set sprite: {error}"),
        });
    }
    if let Err(error) = fs::remove_file(&backup_path) {
        let _ = fs::remove_file(path);
        let restore_error = fs::rename(&backup_path, path).err();
        return Err(match restore_error {
            Some(restore_error) => format!(
                "Failed to remove tile-set sprite backup: {error}; restoring original also failed: {restore_error}"
            ),
            None => format!("Failed to remove tile-set sprite backup: {error}"),
        });
    }
    Ok(())
}

pub(super) fn write_new_file(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    if let Err(error) = file.write_all(contents) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

pub(super) fn remove_created_directories(directories: &[PathBuf]) {
    for directory in directories.iter().rev() {
        let _ = fs::remove_dir(directory);
    }
}

#[cfg(test)]
mod tests {
    use super::replace_file_with;
    use std::fs;
    use std::io;

    #[test]
    fn aseprite_tileset_refresh_when_temporary_write_fails_then_preserves_existing_file() {
        let directory = tempfile::tempdir().expect("temporary directory should be created");
        let path = directory.path().join("sheet.png");
        fs::write(&path, b"old pixels").expect("old PNG should be created");

        let result = replace_file_with(&path, b"old pixels", b"new pixels", |_path, _bytes| {
            Err(io::Error::new(io::ErrorKind::PermissionDenied, "simulated write failure"))
        });

        assert!(result.is_err());
        assert_eq!(fs::read(&path).expect("old PNG should remain"), b"old pixels");
        assert_eq!(
            fs::read_dir(directory.path())
                .expect("directory should remain readable")
                .count(),
            1,
        );
    }
}
