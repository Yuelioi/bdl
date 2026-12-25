use crate::task_execution::DeviceEnvironment;

/// Shared by the startup failure page and the user-initiated settings preview.
/// This type is never persisted as part of a task or operation error.
#[derive(serde::Serialize)]
pub struct RuntimeEnvironment {
    app_version: &'static str,
    os: &'static str,
    arch: &'static str,
    model: Option<String>,
    font_scale: Option<f64>,
    webview_package: Option<String>,
    #[serde(flatten)]
    device: DeviceEnvironment,
}

impl From<DeviceEnvironment> for RuntimeEnvironment {
    fn from(mut device: DeviceEnvironment) -> Self {
        #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
        {
            device.os_version = desktop_os_version();
            device.webview_version = tauri::webview_version().ok();
        }
        Self {
            app_version: crate::version(),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            model: device.model.take(),
            font_scale: device.font_scale,
            webview_package: device.webview_package.take(),
            device,
        }
    }
}

#[cfg(target_os = "windows")]
fn desktop_os_version() -> Option<String> {
    let version = windows_version::OsVersion::current();
    Some(format!(
        "NT {}.{}.{}",
        version.major, version.minor, version.build
    ))
}

#[cfg(target_os = "macos")]
fn desktop_os_version() -> Option<String> {
    let version = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
    Some(format!(
        "{}.{}.{}",
        version.majorVersion, version.minorVersion, version.patchVersion
    ))
}

#[cfg(target_os = "linux")]
fn desktop_os_version() -> Option<String> {
    std::fs::read_to_string("/etc/os-release")
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|name| name.trim_matches('"').to_owned())
}
