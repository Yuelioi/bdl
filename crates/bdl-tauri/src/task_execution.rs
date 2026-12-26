use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use bdl_core::BdlResult;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeviceEnvironment {
    // Only interactive environment reports include these fields, never general logs.
    #[serde(skip_serializing)]
    pub model: Option<String>,
    #[serde(skip_serializing)]
    pub font_scale: Option<f64>,
    #[serde(skip_serializing)]
    pub webview_package: Option<String>,
    pub os_version: Option<String>,
    pub android_sdk: Option<u32>,
    pub webview_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationPermissionState {
    Granted,
    Denied,
    Prompt,
    PromptWithRationale,
    Unsupported,
}

pub trait TaskExecutionBackendImpl: Send + Sync {
    fn device_environment(&self) -> BdlResult<DeviceEnvironment> {
        Ok(DeviceEnvironment::default())
    }
    fn set_active(&self, active: bool) -> BdlResult<()>;
    fn sync_scheduled_wakeups(&self, scheduled_at_unix_millis: &[i64]) -> BdlResult<()>;
    fn notification_permission_state(&self) -> BdlResult<NotificationPermissionState>;
    fn request_notification_permission(&self) -> BdlResult<NotificationPermissionState>;
}

#[derive(Clone)]
pub struct TaskExecutionBackend {
    inner: Arc<dyn TaskExecutionBackendImpl>,
    activity: Arc<Mutex<Activity>>,
}

#[derive(Default)]
struct Activity {
    downloads: bool,
    preparations: HashSet<String>,
}

impl TaskExecutionBackend {
    pub fn device_environment(&self) -> BdlResult<DeviceEnvironment> {
        self.inner.device_environment()
    }
    pub fn from_impl<T>(backend: T) -> Self
    where
        T: TaskExecutionBackendImpl + 'static,
    {
        Self {
            inner: Arc::new(backend),
            activity: Default::default(),
        }
    }

    pub fn noop() -> Self {
        Self::from_impl(NoopTaskExecutionBackend)
    }

    pub fn set_active(&self, active: bool) -> BdlResult<()> {
        self.sync_downloads(|| Ok(active)).map(|_| ())
    }

    /// Serialize the decision and native call, but never carry the caller's
    /// data locks across the platform boundary. Commit only on success.
    pub(crate) fn sync_downloads(
        &self,
        desired: impl FnOnce() -> BdlResult<bool>,
    ) -> BdlResult<bool> {
        let mut activity = self.activity.lock().map_err(|_| activity_unavailable())?;
        let active = desired()?;
        self.inner
            .set_active(active || !activity.preparations.is_empty())?;
        activity.downloads = active;
        Ok(active)
    }

    pub(crate) fn set_preparation_active(&self, id: &str, active: bool) -> BdlResult<()> {
        let mut activity = self.activity.lock().map_err(|_| activity_unavailable())?;
        let has_others = activity.preparations.iter().any(|key| key != id);
        self.inner
            .set_active(activity.downloads || active || has_others)?;
        if active {
            activity.preparations.insert(id.to_owned());
        } else {
            activity.preparations.remove(id);
        }
        Ok(())
    }

    pub fn sync_scheduled_wakeups(&self, scheduled_at_unix_millis: &[i64]) -> BdlResult<()> {
        self.inner.sync_scheduled_wakeups(scheduled_at_unix_millis)
    }

    pub fn notification_permission_state(&self) -> BdlResult<NotificationPermissionState> {
        self.inner.notification_permission_state()
    }

    pub fn request_notification_permission(&self) -> BdlResult<NotificationPermissionState> {
        self.inner.request_notification_permission()
    }
}

fn activity_unavailable() -> bdl_core::BdlError {
    bdl_core::BdlError::classified(
        bdl_core::public_error::ErrorCode::PlatformFailed,
        "后台执行状态不可用。",
    )
}

struct NoopTaskExecutionBackend;

impl TaskExecutionBackendImpl for NoopTaskExecutionBackend {
    fn set_active(&self, _active: bool) -> BdlResult<()> {
        Ok(())
    }

    fn sync_scheduled_wakeups(&self, _scheduled_at_unix_millis: &[i64]) -> BdlResult<()> {
        Ok(())
    }

    fn notification_permission_state(&self) -> BdlResult<NotificationPermissionState> {
        Ok(NotificationPermissionState::Unsupported)
    }

    fn request_notification_permission(&self) -> BdlResult<NotificationPermissionState> {
        Ok(NotificationPermissionState::Unsupported)
    }
}
