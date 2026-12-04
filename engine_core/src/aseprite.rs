use std::path::{Path, PathBuf};
use std::process::Command;

/// Resolves to the Aseprite command failure category and diagnostic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsepriteCliError {
    /// The Aseprite executable could not be started because it was not found.
    ExecutableNotFound,
    /// The command failed to start or returned a non-success status.
    CommandFailed(String),
}

/// Returns the Aseprite executable path for the current platform.
pub fn executable_path() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let macos_path = "/Applications/Aseprite.app/Contents/MacOS/aseprite";
        if Path::new(macos_path).exists() {
            return PathBuf::from(macos_path);
        }
    }

    #[cfg(target_os = "windows")]
    {
        let common_paths = [
            r"C:\Program Files\Aseprite\Aseprite.exe",
            r"C:\Program Files (x86)\Aseprite\Aseprite.exe",
            r"C:\Program Files\Steam\steamapps\common\Aseprite\Aseprite.exe",
        ];
        for path in common_paths {
            if Path::new(path).exists() {
                return PathBuf::from(path);
            }
        }
    }

    PathBuf::from("aseprite")
}

/// Runs Aseprite with the supplied arguments from `current_dir`.
pub fn run(args: &[&str], current_dir: &Path) -> Result<(), AsepriteCliError> {
    run_with_executable(&executable_path(), args, current_dir)
}

fn run_with_executable(
    executable: &Path,
    args: &[&str],
    current_dir: &Path,
) -> Result<(), AsepriteCliError> {
    let output = Command::new(executable)
        .args(args)
        .current_dir(current_dir)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                AsepriteCliError::ExecutableNotFound
            } else {
                AsepriteCliError::CommandFailed(error.to_string())
            }
        })?;

    if output.status.success() {
        Ok(())
    } else {
        Err(AsepriteCliError::CommandFailed(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::{AsepriteCliError, run_with_executable};
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use tempfile::TempDir;

    fn temporary_directory() -> TempDir {
        match TempDir::new() {
            Ok(directory) => directory,
            Err(error) => panic!("temporary directory should be created: {error}"),
        }
    }

    fn executable_script(directory: &Path, body: &str) -> PathBuf {
        let path = directory.join("fake-aseprite");
        if let Err(error) = fs::write(&path, format!("#!/bin/sh\n{body}\n")) {
            panic!("fake Aseprite script should be written: {error}");
        }
        let Ok(metadata) = fs::metadata(&path) else {
            panic!("fake Aseprite script metadata should be readable");
        };
        let mut permissions = metadata.permissions();
        permissions.set_mode(0o755);
        if let Err(error) = fs::set_permissions(&path, permissions) {
            panic!("fake Aseprite script should be executable: {error}");
        }
        path
    }

    #[test]
    fn aseprite_cli_when_running_then_preserves_argument_order() {
        let directory = temporary_directory();
        let executable = executable_script(
            &directory.path(),
            "printf '%s\\n' \"$@\" > arguments.txt",
        );

        let result = run_with_executable(
            &executable,
            &[
                "-b",
                "tiles.aseprite",
                "--sheet",
                "tiles.png",
                "--data",
                "tiles.json",
            ],
            directory.path(),
        );
        assert!(result.is_ok());

        let Ok(arguments) = fs::read_to_string(directory.path().join("arguments.txt")) else {
            panic!("fake Aseprite should record its arguments");
        };
        assert_eq!(
            arguments.lines().collect::<Vec<_>>(),
            ["-b", "tiles.aseprite", "--sheet", "tiles.png", "--data", "tiles.json"],
        );
    }

    #[test]
    fn aseprite_cli_when_executable_is_missing_then_reports_not_found() {
        let directory = temporary_directory();
        let missing = directory.path().join("missing-aseprite");

        let result = run_with_executable(&missing, &[], directory.path());

        assert!(matches!(result, Err(AsepriteCliError::ExecutableNotFound)));
    }

    #[test]
    fn aseprite_cli_when_process_fails_then_returns_stderr() {
        let directory = temporary_directory();
        let executable = executable_script(
            &directory.path(),
            "printf 'export failed\\n' >&2\nexit 7",
        );

        let result = run_with_executable(&executable, &[], directory.path());

        let Err(AsepriteCliError::CommandFailed(stderr)) = result else {
            panic!("failed Aseprite process should return stderr");
        };
        assert_eq!(stderr.trim(), "export failed");
    }

    #[test]
    fn aseprite_cli_when_current_directory_is_set_then_process_writes_there() {
        let directory = temporary_directory();
        let executable = executable_script(&directory.path(), ": > working-directory.marker");

        let result = run_with_executable(&executable, &[], directory.path());

        assert!(result.is_ok());
        assert!(directory.path().join("working-directory.marker").is_file());
    }
}
