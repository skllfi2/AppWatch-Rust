//! ConsoleToolRunner — discovers and executes CLI package manager operations.
//! Ported from C# AppWatch.Core.Domain.ConsoleToolRunner.
//!
//! Supports: npm, bun, cargo, pipx, dotnet, scoop, chocolatey.
//! Gracefully handles absent runtimes by detecting them before execution.

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;

/// Package runner type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackageRunnerType {
    Npm,
    Bun,
    Cargo,
    Pipx,
    DotnetTool,
    Scoop,
    Chocolatey,
}

impl PackageRunnerType {
    /// Get the executable name for this runner type.
    pub fn executable_name(&self) -> &'static str {
        match self {
            PackageRunnerType::Npm => "npm.cmd",
            PackageRunnerType::Bun => "bun.exe",
            PackageRunnerType::Cargo => "cargo.exe",
            PackageRunnerType::Pipx => "pipx.exe",
            PackageRunnerType::DotnetTool => "dotnet.exe",
            PackageRunnerType::Scoop => "scoop.cmd",
            PackageRunnerType::Chocolatey => "choco.exe",
        }
    }

    /// Get the version argument for this runner type.
    pub fn version_arg(&self) -> &'static str {
        match self {
            PackageRunnerType::Npm => "--version",
            PackageRunnerType::Bun => "--version",
            PackageRunnerType::Cargo => "--version",
            PackageRunnerType::Pipx => "--version",
            PackageRunnerType::DotnetTool => "tool --version",
            PackageRunnerType::Scoop => "--version",
            PackageRunnerType::Chocolatey => "--version",
        }
    }

    /// Get the update command template for this runner type.
    pub fn update_command_template(&self) -> &'static str {
        match self {
            PackageRunnerType::Npm => "update -g {0}",
            PackageRunnerType::Bun => "update -g {0}",
            PackageRunnerType::Cargo => "install-update {0}",
            PackageRunnerType::Pipx => "upgrade {0}",
            PackageRunnerType::DotnetTool => "tool update -g {0}",
            PackageRunnerType::Scoop => "update {0}",
            PackageRunnerType::Chocolatey => "upgrade {0} -y",
        }
    }

    /// Get human-readable name for this runner type.
    pub fn display_name(&self) -> &'static str {
        match self {
            PackageRunnerType::Npm => "npm",
            PackageRunnerType::Bun => "bun",
            PackageRunnerType::Cargo => "cargo",
            PackageRunnerType::Pipx => "pipx",
            PackageRunnerType::DotnetTool => "dotnet",
            PackageRunnerType::Scoop => "scoop",
            PackageRunnerType::Chocolatey => "chocolatey",
        }
    }
}

/// Result of probing a package runner.
#[derive(Debug, Clone)]
pub struct PackageRunnerProbe {
    pub runner_type: PackageRunnerType,
    pub executable_name: String,
    pub is_available: bool,
    pub executable_path: Option<String>,
    pub version: Option<String>,
}

/// Result of executing a console tool command.
#[derive(Debug, Clone)]
pub struct ConsoleToolExecutionResult {
    pub success: bool,
    pub exit_code: i32,
    pub output: String,
    pub error: Option<String>,
}

/// Console tool runner — executes package manager operations.
pub struct ConsoleToolRunner {
    runner_specs: HashMap<PackageRunnerType, RunnerSpec>,
}

#[derive(Debug, Clone)]
struct RunnerSpec {
    exe: &'static str,
    version_arg: &'static str,
    update_command_template: &'static str,
}

impl ConsoleToolRunner {
    /// Create a new console tool runner.
    pub fn new() -> Self {
        let mut runner_specs = HashMap::new();

        runner_specs.insert(
            PackageRunnerType::Npm,
            RunnerSpec {
                exe: "npm.cmd",
                version_arg: "--version",
                update_command_template: "update -g {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::Bun,
            RunnerSpec {
                exe: "bun.exe",
                version_arg: "--version",
                update_command_template: "update -g {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::Cargo,
            RunnerSpec {
                exe: "cargo.exe",
                version_arg: "--version",
                update_command_template: "install-update {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::Pipx,
            RunnerSpec {
                exe: "pipx.exe",
                version_arg: "--version",
                update_command_template: "upgrade {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::DotnetTool,
            RunnerSpec {
                exe: "dotnet.exe",
                version_arg: "tool --version",
                update_command_template: "tool update -g {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::Scoop,
            RunnerSpec {
                exe: "scoop.cmd",
                version_arg: "--version",
                update_command_template: "update {0}",
            },
        );

        runner_specs.insert(
            PackageRunnerType::Chocolatey,
            RunnerSpec {
                exe: "choco.exe",
                version_arg: "--version",
                update_command_template: "upgrade {0} -y",
            },
        );

        Self { runner_specs }
    }

    /// Check if a package manager runtime is installed and accessible in the system PATH.
    pub fn probe_runner(&self, runner_type: PackageRunnerType) -> PackageRunnerProbe {
        let spec = match self.runner_specs.get(&runner_type) {
            Some(s) => s,
            None => {
                return PackageRunnerProbe {
                    runner_type,
                    executable_name: "unknown".to_string(),
                    is_available: false,
                    executable_path: None,
                    version: None,
                };
            }
        };

        // Find executable on PATH
        let mut path = Self::find_on_path(spec.exe);

        // On Windows, try .exe and .cmd extensions if not found
        if path.is_none() && cfg!(windows) {
            if !spec.exe.ends_with(".exe") && !spec.exe.ends_with(".cmd") {
                path = Self::find_on_path(&format!("{}.exe", spec.exe))
                    .or_else(|| Self::find_on_path(&format!("{}.cmd", spec.exe)));
            }
        }

        let path = match path {
            Some(p) => p,
            None => {
                return PackageRunnerProbe {
                    runner_type,
                    executable_name: spec.exe.to_string(),
                    is_available: false,
                    executable_path: None,
                    version: None,
                };
            }
        };

        // Try to get version
        let version = Self::get_version(&path, spec.version_arg);

        PackageRunnerProbe {
            runner_type,
            executable_name: spec.exe.to_string(),
            is_available: true,
            executable_path: Some(path),
            version,
        }
    }

    /// Execute a package tool update command.
    ///
    /// If the runner is missing, returns a clean failure result with an actionable message.
    pub async fn update_tool(
        &self,
        runner_type: PackageRunnerType,
        package_name: &str,
        log_progress: Option<&dyn Fn(&str)>,
    ) -> Result<ConsoleToolExecutionResult> {
        let probe = self.probe_runner(runner_type);

        if !probe.is_available {
            let exe_name = probe.executable_name;
            let runner_name = runner_type.display_name();
            let missing_msg = format!(
                "Package manager '{}' not found in system PATH. Install {} or switch the app to Portable/GitHub binary.",
                exe_name, runner_name
            );

            if let Some(log) = log_progress {
                log(&missing_msg);
            }

            return Ok(ConsoleToolExecutionResult {
                success: false,
                exit_code: -1,
                output: String::new(),
                error: Some(missing_msg),
            });
        }

        let spec = self
            .runner_specs
            .get(&runner_type)
            .context("runner spec not found")?;

        let executable_path = probe
            .executable_path
            .as_ref()
            .context("executable path not found")?;

        let args = spec.update_command_template.replace("{0}", package_name);

        Self::run_process(executable_path, &args, log_progress).await
    }

    /// Resolve an executable on system PATH.
    pub fn find_on_path(executable_name: &str) -> Option<String> {
        // Check if it's an absolute path
        if Path::new(executable_name).exists() {
            return Some(
                std::fs::canonicalize(executable_name)
                    .ok()?
                    .to_string_lossy()
                    .to_string(),
            );
        }

        // Search in PATH
        let path_var = std::env::var("PATH").ok()?;
        let separator = if cfg!(windows) { ';' } else { ':' };

        for dir in path_var.split(separator) {
            let dir = dir.trim();
            if dir.is_empty() {
                continue;
            }

            let full_path = Path::new(dir).join(executable_name);
            if full_path.exists() {
                return Some(full_path.to_string_lossy().to_string());
            }
        }

        None
    }

    /// Get version of an executable by running it with --version flag.
    fn get_version(executable_path: &str, version_arg: &str) -> Option<String> {
        let mut cmd = crate::process_utils::hidden_command(executable_path);
        let output = cmd
            .args(version_arg.split_whitespace())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
            .ok()?;

        if output.status.success() {
            let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !version.is_empty() {
                return Some(version);
            }
        }

        None
    }

    /// Run a process and capture output.
    async fn run_process(
        file_name: &str,
        arguments: &str,
        log_progress: Option<&dyn Fn(&str)>,
    ) -> Result<ConsoleToolExecutionResult> {
        let mut cmd = crate::process_utils::hidden_command(file_name);
        let mut child = cmd
            .args(arguments.split_whitespace())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("failed to spawn process")?;

        let mut output = String::new();
        let mut error = String::new();

        // Read stdout
        if let Some(mut stdout) = child.stdout.take() {
            use std::io::Read;
            let mut buf = [0u8; 1024];
            loop {
                match stdout.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]).to_string();
                        output.push_str(&chunk);
                        if let Some(log) = log_progress {
                            log(&chunk);
                        }
                    }
                    Err(_) => break,
                }
            }
        }

        // Read stderr
        if let Some(mut stderr) = child.stderr.take() {
            use std::io::Read;
            let mut buf = [0u8; 1024];
            loop {
                match stderr.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]).to_string();
                        error.push_str(&chunk);
                        if let Some(log) = log_progress {
                            log(&chunk);
                        }
                    }
                    Err(_) => break,
                }
            }
        }

        let status = child.wait().context("failed to wait for process")?;

        Ok(ConsoleToolExecutionResult {
            success: status.success(),
            exit_code: status.code().unwrap_or(-1),
            output,
            error: if error.is_empty() { None } else { Some(error) },
        })
    }
}

impl Default for ConsoleToolRunner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_package_runner_type_display_name() {
        assert_eq!(PackageRunnerType::Npm.display_name(), "npm");
        assert_eq!(PackageRunnerType::Cargo.display_name(), "cargo");
        assert_eq!(PackageRunnerType::Chocolatey.display_name(), "chocolatey");
    }

    #[test]
    fn test_package_runner_type_executable_name() {
        assert_eq!(PackageRunnerType::Npm.executable_name(), "npm.cmd");
        assert_eq!(PackageRunnerType::Cargo.executable_name(), "cargo.exe");
    }

    #[test]
    fn test_console_tool_runner_new() {
        let runner = ConsoleToolRunner::new();
        assert!(!runner.runner_specs.is_empty());
    }

    #[test]
    fn test_find_on_path_nonexistent() {
        let result = ConsoleToolRunner::find_on_path("nonexistent_executable_xyz_123");
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_update_tool_missing_runner() {
        let runner = ConsoleToolRunner::new();
        
        // Try to update with a runner that likely doesn't exist
        // Note: Bun might be installed on some systems, so we just check that
        // the result is either a failure or indicates the runner was found
        let result = runner
            .update_tool(PackageRunnerType::Bun, "test-package", None)
            .await
            .unwrap();

        // Should either fail gracefully or succeed (if bun is installed and package doesn't exist)
        // The key is that it doesn't panic and returns a result
        assert!(!result.success || result.error.is_some() || !result.output.is_empty());
    }
}
