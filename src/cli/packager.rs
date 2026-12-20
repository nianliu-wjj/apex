//! Three-platform desktop bundle packager (macOS `.app`, Windows installer layout, Linux AppDir/deb).

use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::error::CliError;

/// Target desktop packaging format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPlatform {
    /// macOS `.app` bundle with `Info.plist`.
    MacOs,
    /// Windows distribution directory + NSIS installer script & DPI manifest.
    Windows,
    /// Linux AppDir + `.desktop` entry + Debian `DEBIAN/control` metadata.
    Linux,
}

impl TargetPlatform {
    /// Parses `macos`, `windows`, or `linux`.
    ///
    /// # Errors
    /// Returns [`CliError::InvalidName`] for unknown platforms.
    pub fn parse(raw: &str) -> Result<Self, CliError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "macos" | "darwin" => Ok(Self::MacOs),
            "windows" | "win" => Ok(Self::Windows),
            "linux" => Ok(Self::Linux),
            other => Err(CliError::InvalidName(format!(
                "unsupported target '{other}'; expected macos, windows, or linux"
            ))),
        }
    }
}

/// Packaging input descriptor.
#[derive(Debug, Clone, apex_macros::Builder, apex_macros::Validate)]
pub struct PackageConfig {
    #[validate(not_empty)]
    app_name: String,
    #[validate(not_empty)]
    bundle_id: String,
    #[validate(not_empty)]
    version: String,
    target: TargetPlatform,
    binary_path: PathBuf,
    output_dir: PathBuf,
    #[apex(default)]
    lsui_element: bool,
    #[apex(default)]
    ad_hoc_sign: bool,
    #[apex(default)]
    sign_identity: Option<String>,
}

impl PackageConfig {
    /// Creates a new packaging configuration.
    #[must_use]
    pub fn new(
        app_name: impl Into<String>,
        bundle_id: impl Into<String>,
        version: impl Into<String>,
        target: TargetPlatform,
        binary_path: impl Into<PathBuf>,
        output_dir: impl Into<PathBuf>,
    ) -> Self {
        Self {
            app_name: app_name.into(),
            bundle_id: bundle_id.into(),
            version: version.into(),
            target,
            binary_path: binary_path.into(),
            output_dir: output_dir.into(),
            lsui_element: false,
            ad_hoc_sign: false,
            sign_identity: None,
        }
    }

    /// Sets macOS `LSUIElement` in `Info.plist` (hides Dock icon for menu-bar / notch utilities).
    #[must_use]
    pub const fn with_lsui_element(mut self, enabled: bool) -> Self {
        self.lsui_element = enabled;
        self
    }

    /// 启用 macOS ad-hoc 签名（`codesign --force --deep --sign -`）。
    #[must_use]
    pub const fn with_ad_hoc_sign(mut self, enabled: bool) -> Self {
        self.ad_hoc_sign = enabled;
        self
    }

    /// 配置代码签名身份（如 `Developer ID Application: ...`）。
    #[must_use]
    pub fn with_sign_identity(mut self, identity: Option<String>) -> Self {
        self.sign_identity = identity;
        self
    }
}

/// Result returned after assembling a platform package directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageOutput {
    root_path: PathBuf,
    files_created: Vec<PathBuf>,
}

impl PackageOutput {
    /// Top-level output bundle directory.
    #[must_use]
    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    /// All files written during packaging.
    #[must_use]
    pub fn files_created(&self) -> &[PathBuf] {
        &self.files_created
    }
}

/// Assembles a target-specific desktop package tree from `config.binary_path`.
///
/// # Errors
/// Returns [`CliError`] if the binary is missing or target files cannot be created.
pub fn package_app(config: &PackageConfig) -> Result<PackageOutput, CliError> {
    let binary_bytes = fs::read(&config.binary_path).map_err(|source| CliError::Io {
        path: config.binary_path.display().to_string(),
        source,
    })?;
    let mut created = Vec::new();

    let root = match config.target {
        TargetPlatform::MacOs => {
            let app_dir = config.output_dir.join(format!("{}.app", config.app_name));
            let contents = app_dir.join("Contents");
            let macos_dir = contents.join("MacOS");
            let res_dir = contents.join("Resources");
            create_dir(&macos_dir)?;
            create_dir(&res_dir)?;

            let bin_dst = macos_dir.join(&config.app_name);
            write_bytes(&bin_dst, &binary_bytes)?;
            mark_executable(&bin_dst)?;
            created.push(bin_dst);

            let lsui_entry = if config.lsui_element {
                "  <key>LSUIElement</key><true/>\n"
            } else {
                ""
            };
            let xml_name = escape_xml(&config.app_name);
            let xml_bundle = escape_xml(&config.bundle_id);
            let xml_version = escape_xml(&config.version);
            let plist = format!(
                "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>\n  <key>CFBundleName</key><string>{name}</string>\n  <key>CFBundleDisplayName</key><string>{name}</string>\n  <key>CFBundleIdentifier</key><string>{bundle_id}</string>\n  <key>CFBundleShortVersionString</key><string>{version}</string>\n  <key>CFBundleVersion</key><string>{version}</string>\n  <key>CFBundlePackageType</key><string>APPL</string>\n  <key>CFBundleExecutable</key><string>{name}</string>\n  <key>LSMinimumSystemVersion</key><string>13.0</string>\n  <key>NSHighResolutionCapable</key><true/>\n  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>\n  <key>NSAppleEventsUsageDescription</key><string>Allow {name} to deliver system notifications and alerts.</string>\n  <key>NSPrincipalClass</key><string>NSApplication</string>\n{lsui_entry}</dict>\n</plist>\n",
                name = xml_name,
                bundle_id = xml_bundle,
                version = xml_version,
                lsui_entry = lsui_entry,
            );
            let plist_path = contents.join("Info.plist");
            write_bytes(&plist_path, plist.as_bytes())?;
            created.push(plist_path);
            let sign_id = config
                .sign_identity
                .as_deref()
                .or(config.ad_hoc_sign.then_some("-"));
            if let Some(identity) = sign_id {
                let status = std::process::Command::new("codesign")
                    .args(["--force", "--deep", "--sign", identity])
                    .arg(&app_dir)
                    .status()
                    .map_err(|source| CliError::Io {
                        path: String::from("codesign"),
                        source,
                    })?;
                if !status.success() {
                    return Err(CliError::InvalidArgs(format!(
                        "codesign failed for {} with status {status}",
                        app_dir.display()
                    )));
                }
            }
            app_dir
        }
        TargetPlatform::Windows => {
            let win_dir = config
                .output_dir
                .join(format!("{}-windows", config.app_name));
            create_dir(&win_dir)?;

            let exe_path = win_dir.join(format!("{}.exe", config.app_name));
            write_bytes(&exe_path, &binary_bytes)?;
            created.push(exe_path);

            let nsi = format!(
                "Name \"{}\"\nOutFile \"{}-{}-setup.exe\"\nInstallDir \"$PROGRAMFILES64\\{}\"\nSection \"Install\"\n  SetOutPath $INSTDIR\n  File \"{}.exe\"\nSectionEnd\n",
                config.app_name, config.app_name, config.version, config.app_name, config.app_name
            );
            let nsi_path = win_dir.join("installer.nsi");
            write_bytes(&nsi_path, nsi.as_bytes())?;
            created.push(nsi_path);

            let manifest = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\">\n  <application xmlns=\"urn:schemas-microsoft-com:asm.v3\">\n    <windowsSettings>\n      <dpiAwareness xmlns=\"http://schemas.microsoft.com/SMI/2016/WindowsSettings\">PerMonitorV2</dpiAwareness>\n      <activeCodePage xmlns=\"http://schemas.microsoft.com/SMI/2019/WindowsSettings\">UTF-8</activeCodePage>\n    </windowsSettings>\n  </application>\n  <compatibility xmlns=\"urn:schemas-microsoft-com:compatibility.v1\">\n    <application><supportedOS Id=\"{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}\"/></application>\n  </compatibility>\n</assembly>\n";
            let manifest_path = win_dir.join("app.manifest");
            write_bytes(&manifest_path, manifest.as_bytes())?;
            created.push(manifest_path);
            win_dir
        }
        TargetPlatform::Linux => {
            let app_dir = config
                .output_dir
                .join(format!("{}.AppDir", config.app_name));
            let bin_dir = app_dir.join("usr").join("bin");
            let deb_dir = app_dir.join("DEBIAN");
            create_dir(&bin_dir)?;
            create_dir(&deb_dir)?;

            let bin_dst = bin_dir.join(&config.app_name);
            write_bytes(&bin_dst, &binary_bytes)?;
            mark_executable(&bin_dst)?;
            created.push(bin_dst);

            let apprun = format!(
                "#!/bin/sh\nHERE=\"$(dirname \"$(readlink -f \"$0\")\")\"\nexec \"$HERE/usr/bin/{name}\" \"$@\"\n",
                name = config.app_name,
            );
            let apprun_path = app_dir.join("AppRun");
            write_bytes(&apprun_path, apprun.as_bytes())?;
            mark_executable(&apprun_path)?;
            created.push(apprun_path);

            let desktop = format!(
                "[Desktop Entry]\nType=Application\nVersion=1.0\nX-AppVersion={version}\nName={name}\nExec={name} %U\nIcon={lower}\nCategories=Utility;Development;\nMimeType=x-scheme-handler/{lower};\nStartupWMClass={name}\n",
                name = config.app_name,
                version = config.version,
                lower = config.app_name.to_ascii_lowercase(),
            );
            let desktop_path = app_dir.join(format!("{}.desktop", config.app_name));
            write_bytes(&desktop_path, desktop.as_bytes())?;
            created.push(desktop_path);

            let deb_arch = match std::env::consts::ARCH {
                "aarch64" => "arm64",
                "arm" => "armhf",
                "riscv64" => "riscv64",
                _ => "amd64",
            };
            let control = format!(
                "Package: {}\nVersion: {}\nSection: utils\nPriority: optional\nArchitecture: {}\nMaintainer: Apex Packager\nDescription: {} desktop application\n",
                config.app_name.to_ascii_lowercase(),
                config.version,
                deb_arch,
                config.app_name
            );
            let control_path = deb_dir.join("control");
            write_bytes(&control_path, control.as_bytes())?;
            created.push(control_path);
            app_dir
        }
    };

    apex::log::info!(
        target: "apex.cli",
        app = config.app_name.as_str(),
        target = ?config.target,
        files = created.len(),
        "desktop package assembled"
    );

    Ok(PackageOutput {
        root_path: root,
        files_created: created,
    })
}

fn create_dir(path: &Path) -> Result<(), CliError> {
    fs::create_dir_all(path).map_err(|source| CliError::Io {
        path: path.display().to_string(),
        source,
    })
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    fs::write(path, bytes).map_err(|source| CliError::Io {
        path: path.display().to_string(),
        source,
    })
}

fn escape_xml(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

fn mark_executable(path: &Path) -> Result<(), CliError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|source| {
            CliError::Io {
                path: path.display().to_string(),
                source,
            }
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}
