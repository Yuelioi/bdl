//! Sanitization rules applied before diagnostic data leaves local storage.

use bdl_core::account::redact_sensitive;
use bdl_core::queue::{DownloadTask, QueueLogEntry};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DiagnosticEnvironment {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub device: crate::task_execution::DeviceEnvironment,
    pub device_info_available: bool,
    pub device_info_error: Option<String>,
    pub segment_count: usize,
    pub concurrent_tasks: usize,
    pub retry_count: usize,
    pub proxy_mode: bdl_core::settings::ProxyMode,
}

pub(crate) async fn collect_environment(
    state: &crate::state::AppState,
) -> bdl_core::BdlResult<DiagnosticEnvironment> {
    let settings = state.settings()?;
    let backend = state.task_execution();
    let device = tauri::async_runtime::spawn_blocking(move || backend.device_environment()).await;
    let (device, device_info_error) = match device {
        Ok(Ok(device)) => (device, None),
        Ok(Err(error)) => (
            Default::default(),
            Some(bdl_core::account::redact_diagnostic(&error.to_string())),
        ),
        Err(error) => (
            Default::default(),
            Some(bdl_core::account::redact_diagnostic(&error.to_string())),
        ),
    };
    Ok(DiagnosticEnvironment {
        app_version: crate::version().to_owned(),
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        device,
        device_info_available: device_info_error.is_none(),
        device_info_error,
        segment_count: settings.segment_count,
        concurrent_tasks: settings.concurrent_tasks,
        retry_count: settings.retry_count,
        proxy_mode: settings.proxy_mode,
    })
}

pub(crate) fn redact_url(raw: &str) -> String {
    let Some(scheme_end) = raw.find("://") else {
        return raw.to_owned();
    };
    let Some(credentials_end) = raw[scheme_end + 3..].find('@') else {
        return raw.to_owned();
    };
    let host_start = scheme_end + 3 + credentials_end + 1;
    format!("{}://<redacted>@{}", &raw[..scheme_end], &raw[host_start..])
}

pub(crate) fn redact_task(mut task: DownloadTask) -> DownloadTask {
    for resource in &mut task.resources {
        resource.current_urls = resource
            .current_urls
            .iter()
            .map(|url| redact_sensitive(url))
            .collect();
        for header in &mut resource.headers {
            if is_sensitive_header(&header.name) {
                header.value = "<redacted>".to_owned();
            } else {
                header.value = redact_sensitive(&header.value);
            }
        }
    }
    task
}

pub(crate) fn redact_log(mut log: QueueLogEntry) -> QueueLogEntry {
    log.message = bdl_core::account::redact_diagnostic(&log.message);
    log
}

fn is_sensitive_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "cookie" | "authorization" | "proxy-authorization"
    )
}

#[cfg(test)]
mod tests {
    use super::redact_url;
    use crate::runtime_environment::RuntimeEnvironment;
    use crate::task_execution::DeviceEnvironment;

    #[test]
    fn device_details_for_interactive_reports_stay_out_of_logs_and_exports() {
        let device: DeviceEnvironment = serde_json::from_value(serde_json::json!({
            "model": "Example phone", "font_scale": 1.25, "webview_package": "example.webview",
            "os_version": "15", "android_sdk": 35, "webview_version": "130.0"
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(&device).unwrap(),
            serde_json::json!({"os_version": "15", "android_sdk": 35, "webview_version": "130.0"})
        );
        let preview = serde_json::to_value(RuntimeEnvironment::from(device)).unwrap();
        assert_eq!(preview["model"], "Example phone");
        assert_eq!(preview["font_scale"], 1.25);
        assert_eq!(preview["webview_package"], "example.webview");
        assert_eq!(preview["android_sdk"], 35);
    }

    #[test]
    fn proxy_credentials_are_removed_without_changing_the_host() {
        assert_eq!(
            redact_url("https://user:secret@example.com/path"),
            "https://<redacted>@example.com/path"
        );
    }
}
