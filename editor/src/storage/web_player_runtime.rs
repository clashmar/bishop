//! Web player runtime discovery and build support.

use engine_core::logging::omni_error;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const WEB_PLAYER_RUNTIME_ARGS: &[&str] = &[
    "run",
    "--locked",
    "-p",
    "xtask",
    "--",
    "build-web-player-runtime",
];

/// Returns the configured or bundled Web player runtime directory.
pub fn player_runtime_directory() -> PathBuf {
    if let Some(path) = std::env::var_os("BISHOP_WEB_PLAYER_RUNTIME_DIR") {
        return PathBuf::from(path);
    }
    let executable = std::env::current_exe().unwrap_or_default();
    let binary_dir = executable.parent().unwrap_or_else(|| Path::new("."));
    let bundle = binary_dir.join("../Resources/bundle_assets/web-player");
    for candidate in [
        &bundle,
        &binary_dir.join("../Resources/web-player"),
        &binary_dir.join("web-player"),
    ] {
        if candidate.is_dir() {
            return candidate.to_path_buf();
        }
    }
    if cfg!(debug_assertions) {
        if let Some(target) = binary_dir.parent() {
            let dev = target.join("web-player-runtime");
            if dev.is_dir() {
                return dev;
            }
        }
    }
    bundle
}

/// Builds the development player runtime when it is missing and returns its directory.
pub fn ensure_player_runtime_directory() -> io::Result<PathBuf> {
    let runtime = player_runtime_directory();
    if runtime.is_dir() {
        return Ok(runtime);
    }
    if std::env::var_os("BISHOP_WEB_PLAYER_RUNTIME_DIR").is_some() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "configured Web player runtime directory does not exist: {}",
                runtime.display()
            ),
        ));
    }
    if !cfg!(debug_assertions) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!(
                "required Web player runtime directory does not exist: {}",
                runtime.display()
            ),
        ));
    }

    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = workspace_root.parent().ok_or_else(|| {
        io::Error::other("could not locate the Bishop workspace for Web player runtime build")
    })?;
    let runtime = workspace_root.join("target").join("web-player-runtime");
    ensure_player_runtime_directory_with(&runtime, workspace_root, build_player_runtime)
}

fn ensure_player_runtime_directory_with(
    runtime: &Path,
    workspace_root: &Path,
    build: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<PathBuf> {
    if runtime.is_dir() {
        return Ok(runtime.to_path_buf());
    }
    build(workspace_root)?;
    if runtime.is_dir() {
        return Ok(runtime.to_path_buf());
    }
    Err(io::Error::new(
        io::ErrorKind::NotFound,
        format!("Web player runtime build did not create {}", runtime.display()),
    ))
}

struct RuntimeBuildFailure {
    diagnostic: String,
    user_message: String,
}

fn runtime_build_failure(stdout: &str, stderr: &str) -> RuntimeBuildFailure {
    let diagnostic = format!("Web player runtime build failed\n{stdout}{stderr}");
    let user_message = if diagnostic.contains("Missing Emscripten tools:") {
        "Web export needs Emscripten (emcc and em++). Activate Emscripten and retry.".to_owned()
    } else {
        "Web player runtime build failed. See the editor log for details.".to_owned()
    };
    RuntimeBuildFailure {
        diagnostic,
        user_message,
    }
}

fn find_emsdk_activation_script(
    emsdk_root: Option<&Path>,
    home: Option<&Path>,
    windows: bool,
) -> Option<PathBuf> {
    let script_name = if windows {
        "emsdk_env.bat"
    } else {
        "emsdk_env.sh"
    };
    let mut roots = Vec::new();
    if let Some(root) = emsdk_root {
        roots.push(root.to_path_buf());
    }
    if let Some(home) = home {
        roots.push(home.join("emsdk"));
        roots.push(home.join(".emsdk"));
    }
    roots
        .into_iter()
        .map(|root| root.join(script_name))
        .find(|script| script.is_file())
}

fn runtime_build_command(activation_script: Option<&Path>) -> Command {
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd.exe");
        let cargo_command = format!("cargo {}", WEB_PLAYER_RUNTIME_ARGS.join(" "));
        if let Some(script) = activation_script {
            command.arg("/C").arg(format!(
                "call \"{}\" && {cargo_command}",
                script.display()
            ));
        } else {
            command.args(["/C", &cargo_command]);
        }
        command
    }
    #[cfg(not(windows))]
    {
        if let Some(script) = activation_script {
            let mut command = Command::new("/bin/bash");
            let cargo_command = format!("exec cargo {}", WEB_PLAYER_RUNTIME_ARGS.join(" "));
            let shell_command = format!("source \"$1\" >/dev/null && {cargo_command}");
            command
                .args(["-c", &shell_command, "bishop-web-player-build"])
                .arg(script);
            command
        } else {
            let mut command = Command::new("cargo");
            command.args(WEB_PLAYER_RUNTIME_ARGS);
            command
        }
    }
}

fn build_player_runtime(workspace_root: &Path) -> io::Result<()> {
    let emsdk_root = std::env::var_os("EMSDK").map(PathBuf::from);
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from);
    let activation_script = find_emsdk_activation_script(
        emsdk_root.as_deref(),
        home.as_deref(),
        cfg!(windows),
    );
    let output = runtime_build_command(activation_script.as_deref())
        .current_dir(workspace_root)
        .output()?;
    if output.status.success() {
        return Ok(());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let failure = runtime_build_failure(&stdout, &stderr);
    omni_error!("{}", failure.diagnostic);
    Err(io::Error::other(failure.user_message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn sdk_activation_finds_default_home_install() -> io::Result<()> {
        let home = TempDir::new()?;
        let sdk_root = home.path().join("emsdk");
        fs::create_dir(&sdk_root)?;
        let activation = sdk_root.join("emsdk_env.sh");
        fs::write(&activation, "")?;

        assert_eq!(
            find_emsdk_activation_script(None, Some(home.path()), false),
            Some(activation)
        );
        Ok(())
    }

    #[test]
    fn sdk_activation_prefers_explicit_sdk_root() -> io::Result<()> {
        let temp = TempDir::new()?;
        let explicit_root = temp.path().join("explicit");
        let home_root = temp.path().join("home").join("emsdk");
        fs::create_dir_all(&explicit_root)?;
        fs::create_dir_all(&home_root)?;
        fs::write(explicit_root.join("emsdk_env.sh"), "")?;
        fs::write(home_root.join("emsdk_env.sh"), "")?;

        assert_eq!(
            find_emsdk_activation_script(
                Some(&explicit_root),
                Some(temp.path().join("home").as_path()),
                false,
            ),
            Some(explicit_root.join("emsdk_env.sh"))
        );
        Ok(())
    }

    #[test]
    fn sdk_activation_uses_windows_batch_entrypoint() -> io::Result<()> {
        let sdk_root = TempDir::new()?;
        let activation = sdk_root.path().join("emsdk_env.bat");
        fs::write(&activation, "")?;

        assert_eq!(
            find_emsdk_activation_script(Some(sdk_root.path()), None, true),
            Some(activation)
        );
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn runtime_build_sources_sdk_environment_before_launching_cargo() -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let temp = TempDir::new()?;
        let bin = temp.path().join("bin");
        fs::create_dir(&bin)?;
        let cargo = bin.join("cargo");
        fs::write(&cargo, "#!/bin/sh\nprintf '%s' \"$BISHOP_EMSDK_TEST\"\n")?;
        let mut permissions = fs::metadata(&cargo)?.permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&cargo, permissions)?;
        let activation = temp.path().join("emsdk_env.sh");
        fs::write(
            &activation,
            format!(
                "export PATH=\"{}:$PATH\"\nexport BISHOP_EMSDK_TEST=activated\n",
                bin.display()
            ),
        )?;

        let output = runtime_build_command(Some(&activation))
            .current_dir(temp.path())
            .output()?;

        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout), "activated");
        Ok(())
    }

    #[test]
    fn runtime_build_failure_keeps_details_out_of_user_message() {
        let failure = runtime_build_failure(
            "compilation output",
            "Missing Emscripten tools: emcc, em++\nActivate the SDK",
        );

        assert!(failure.diagnostic.contains("compilation output"));
        assert!(failure.diagnostic.contains("Missing Emscripten tools: emcc, em++"));
        assert!(failure.user_message.contains("Emscripten"));
        assert!(failure.user_message.contains("emcc"));
        assert!(!failure.user_message.contains("compilation output"));
        assert!(!failure.user_message.contains("Missing Emscripten tools"));
    }

    #[test]
    fn ensure_runtime_builds_missing_player_runtime() -> io::Result<()> {
        let root = TempDir::new()?;
        let runtime = root.path().join("web-player-runtime");
        let result = ensure_player_runtime_directory_with(&runtime, root.path(), |workspace| {
            assert_eq!(workspace, root.path());
            fs::create_dir_all(&runtime)?;
            fs::write(runtime.join("player.html"), "player")
        })?;

        assert_eq!(result, runtime);
        assert!(result.join("player.html").is_file());
        Ok(())
    }

    #[test]
    fn ensure_runtime_skips_build_when_player_runtime_exists() -> io::Result<()> {
        let root = TempDir::new()?;
        let runtime = root.path().join("web-player-runtime");
        fs::create_dir(&runtime)?;
        let result = ensure_player_runtime_directory_with(&runtime, root.path(), |_| {
            panic!("existing runtime should not trigger a build");
        })?;

        assert_eq!(result, runtime);
        Ok(())
    }
}
