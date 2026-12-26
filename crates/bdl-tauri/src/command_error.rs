//! Translate typed failures into the stable command and diagnostic payload.
use bdl_core::BdlError;
use bdl_core::diagnostics::{FailureRule, classify_failure, rule_for_code, source_restriction};
use bdl_core::muxer::MuxError;
use bdl_core::public_error::{ErrorCode, ErrorCondition, PublicError};
use bdl_core::queue::{QueueLogEntry, QueueLogLevel};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::io::ErrorKind;

pub type CommandResult<T> = Result<T, CommandError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandError {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Box<PublicError>>,
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl From<BdlError> for CommandError {
    fn from(error: BdlError) -> Self {
        let problem = Some(Box::new(error.public_problem()));
        let cause = error.root_cause();
        if matches!(
            cause,
            BdlError::Classified { .. } | BdlError::DownloadHttp { .. }
        ) {
            let condition = error.public_condition();
            let detail = bdl_core::account::redact_diagnostic(&error.to_string());
            return Self {
                problem,
                code: condition.code.to_string(),
                message: condition.message(true),
                detail: Some(detail),
            };
        }
        if let BdlError::ParseRestricted { source, .. } = cause {
            let original = source.as_ref().map(ToString::to_string);
            let rule = source
                .as_deref()
                .and_then(source_restriction)
                .and_then(rule_for_code);
            let code = rule.map_or("source_access_restricted", |rule| rule.code.as_str());
            let reason = rule.map_or("B 站请求暂时受限", |rule| rule.summary.as_str());
            let message = format!("{reason}。{cause}");
            let detail = original.map_or_else(
                || error.to_string(),
                |original| format!("{error}\n原始错误：{original}"),
            );
            let detail = Some(bdl_core::account::redact_diagnostic(&detail));
            tracing::warn!(code, message, detail = ?detail, "BDL operation failed");
            return Self {
                problem,
                code: code.to_owned(),
                message,
                detail,
            };
        }
        let raw = bdl_core::account::redact_diagnostic(&error.to_string());
        let (code, message) = if let Some(rule) = bdl_core::diagnostics::explicit_failure(&raw) {
            rule_response(rule)
        } else {
            command_response(cause)
        };
        let message = bdl_core::account::redact_sensitive(&message);
        let detail = (raw != message).then_some(raw);
        tracing::warn!(code, message, detail = ?detail, "BDL operation failed");
        Self {
            problem,
            code: code.to_owned(),
            message,
            detail,
        }
    }
}

impl CommandError {
    pub fn coded(code: ErrorCode, diagnostic: impl std::fmt::Display) -> Self {
        let condition = ErrorCondition::new(code);
        Self {
            code: code.to_string(),
            message: condition.message(true),
            detail: Some(bdl_core::account::redact_diagnostic(
                &diagnostic.to_string(),
            )),
            problem: Some(Box::new(PublicError::new(condition))),
        }
    }

    pub(crate) fn with_context(mut self, context: &str) -> Self {
        let detail = self.detail.take().unwrap_or_else(|| self.message.clone());
        self.detail = Some(bdl_core::account::redact_diagnostic(&format!(
            "{context}\n{detail}"
        )));
        self
    }

    pub(crate) fn task_log(&self, task_id: &str, stage: &str) -> QueueLogEntry {
        QueueLogEntry {
            task_id: task_id.to_owned(),
            level: QueueLogLevel::Error,
            message: bdl_core::account::redact_diagnostic(&format!(
                "[stage={stage} code={}] {}",
                self.code,
                self.diagnostic_message()
            )),
            problem: self.problem.as_deref().cloned(),
            created_at: Utc::now().to_rfc3339(),
        }
    }

    pub(crate) fn diagnostic_message(&self) -> String {
        match &self.detail {
            Some(detail) => format!("{}\n原始错误：{detail}", self.message),
            None => self.message.clone(),
        }
    }
}

fn rule_response(rule: &'static FailureRule) -> (&'static str, String) {
    (&rule.code, format!("{}。{}", rule.summary, rule.detail))
}

fn command_response(error: &BdlError) -> (&'static str, String) {
    match error {
        BdlError::ParseCancelled { .. } => ("parse_cancelled", "解析已停止。".into()),
        BdlError::InvalidInput { message } => ("parse_unrecognized", message.clone()),
        BdlError::UnsupportedSource { kind } => (
            "unsupported_source",
            format!("暂不支持 `{kind}` 类型的来源。"),
        ),
        BdlError::DrmProtected => ("drm_protected", error.to_string()),
        BdlError::CoursePreviewOnly => ("course_preview_only", error.to_string()),
        BdlError::Storage(_) => (
            "database_error",
            "本地数据读写失败，请查看错误详情。".into(),
        ),
        BdlError::Serialization(_) => (
            "data_format_error",
            "应用数据格式异常，请查看错误详情。".into(),
        ),
        BdlError::Mux(MuxError::FfmpegNotFound { .. }) => (
            "missing_ffmpeg",
            "未找到 FFmpeg。请在设置中选择 FFmpeg 可执行文件，检查就绪并保存后重试。".into(),
        ),
        BdlError::Io(source) if source.kind() == ErrorKind::PermissionDenied => (
            "file_access_denied",
            "本地文件访问被拒绝，请检查文件或目录权限。".into(),
        ),
        BdlError::Io(_) => (
            "local_io_failed",
            "本地文件操作失败，请查看错误详情。".into(),
        ),
        _ => {
            let diagnostic = error.to_string();
            if let Some(rule) = classify_failure(&diagnostic) {
                return rule_response(rule);
            }
            match error {
                BdlError::Bpi(message) if message.contains("failed to decode response") => (
                    "bilibili_response_decode_failed",
                    "解析失败，返回的数据暂时无法解析。请稍后重试；如果持续失败，请反馈问题。"
                        .into(),
                ),
                BdlError::Bpi(_) | BdlError::BpiHttp { .. } => (
                    "bilibili_api_error",
                    "操作失败，暂时无法获取 Bilibili 数据，请稍后重试。".into(),
                ),
                BdlError::BpiTransport { source, .. } => (
                    if source.is_timeout() {
                        "network_timeout"
                    } else {
                        "bilibili_request_failed"
                    },
                    bdl_core::account::redact_diagnostic(&diagnostic),
                ),
                BdlError::Fetch { .. } => ("download_error", "下载失败，请查看错误详情。".into()),
                BdlError::Platform { message } => ("platform_error", message.clone()),
                _ => (
                    "core_error",
                    bdl_core::account::redact_diagnostic(&diagnostic),
                ),
            }
        }
    }
}

#[cfg(test)]
mod course_error_tests {
    use super::*;

    #[test]
    fn drm_error_preserves_actionable_message() {
        let error = CommandError::from(BdlError::DrmProtected);
        assert_eq!(error.code, "drm_protected");
        assert!(error.message.contains("DRM"));
        assert!(error.message.contains("暂不支持下载"));
    }

    #[test]
    fn preview_error_preserves_actionable_message() {
        let error = CommandError::from(BdlError::CoursePreviewOnly);
        assert_eq!(error.code, "course_preview_only");
        assert!(error.message.contains("只能试看"));
        assert!(error.message.contains("已购买"));
    }
}
