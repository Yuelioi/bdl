use std::{collections::HashMap, fs::File, os::fd::BorrowedFd, path::Path};

use bdl_core::naming::DuplicateNamingStrategy;
use bdl_core::queue::DownloadExportTarget;
use bdl_core::settings::DocumentTreeDirectory;
use bdl_core::{BdlError, BdlResult};
use bdl_tauri::mobile_storage::{
    DocumentSnapshot, ExportResult, MobileStorage, MobileStorageBackend,
};
use serde::{Deserialize, Serialize};
use tauri::{
    Manager, Runtime,
    plugin::{Builder, PermissionState as TauriPermissionState, PluginHandle, TauriPlugin},
};

const PLUGIN_IDENTIFIER: &str = "com.yueli.bdl.storage";
const LEGACY_GALLERY_PERMISSION_ALIAS: &str = "legacyGallery";

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("bdl-mobile-storage")
        .setup(|app, api| {
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "StoragePlugin")?;
            app.manage(MobileStorage::from_backend(AndroidStorageBackend {
                handle,
            }));
            Ok(())
        })
        .build()
}

struct AndroidStorageBackend<R: Runtime> {
    handle: PluginHandle<R>,
}

#[derive(Debug, Deserialize)]
struct PickDirectoryResponse {
    directory: Option<DocumentTreeDirectory>,
}

#[derive(Debug, Deserialize)]
struct ClipboardTextResponse {
    text: String,
}

#[derive(Debug, Deserialize)]
struct DiagnosticSaveResponse {
    saved: bool,
}

#[derive(Debug, Deserialize)]
struct LegacyGalleryPermissionResponse {
    required: bool,
}

#[derive(Debug, Deserialize)]
struct GallerySaveResponse {
    uri: String,
}

#[derive(Serialize)]
struct PermissionRequestPayload<'a> {
    permissions: [&'a str; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveImagePayload<'a> {
    file_name: &'a str,
    mime_type: &'a str,
    base64_data: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportFilePayload<'a> {
    source_path: &'a str,
    tree_uri: &'a str,
    relative_path: &'a str,
    duplicate_naming_strategy: DuplicateNamingStrategy,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenExportPayload<'a> {
    tree_uri: &'a str,
    relative_path: &'a str,
    document_uri: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentPayload<'a> {
    tree_uri: &'a str,
    document_uri: Option<&'a str>,
    relative_path: Option<&'a str>,
    expected: Option<&'a DocumentSnapshot>,
}
#[derive(Deserialize)]
struct DocumentResponse {
    document: Option<DocumentSnapshot>,
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum MuxDocument {
    Unsupported,
    Published { result: ExportResult },
    Writable { fd: i32, lease: String },
}

/// The JVM keeps the original ParcelFileDescriptor until this lease ends,
/// including across Activity recreation. Rust owns only a duplicate.
struct MuxLease<'a, R: Runtime> {
    handle: &'a PluginHandle<R>,
    key: &'a str,
    lease: String,
    active: bool,
}

impl<R: Runtime> MuxLease<'_, R> {
    fn finish(&mut self, commit: bool) -> BdlResult<Option<ExportResult>> {
        #[derive(Deserialize)]
        struct Response {
            result: Option<ExportResult>,
        }
        self.active = false;
        let response = self
            .handle
            .run_mobile_plugin::<Response>(
                "finishMuxDocument",
                serde_json::json!({"key": self.key, "lease": self.lease, "commit": commit}),
            )
            .map_err(|error| platform_error("结束媒体文档写入", error))?;
        Ok(response.result)
    }
}

impl<R: Runtime> Drop for MuxLease<'_, R> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.finish(false);
        }
    }
}

impl<R: Runtime> MobileStorageBackend for AndroidStorageBackend<R> {
    fn mux_document(
        &self,
        key: &str,
        target: &DownloadExportTarget,
        write: &mut dyn FnMut(File) -> BdlResult<()>,
    ) -> BdlResult<Option<ExportResult>> {
        let DownloadExportTarget::DocumentTree {
            tree_uri,
            relative_path,
            duplicate_naming_strategy,
            ..
        } = target;
        let document = self
            .handle
            .run_mobile_plugin::<MuxDocument>(
                "beginMuxDocument",
                serde_json::json!({
                    "key": key, "treeUri": tree_uri, "relativePath": relative_path,
                    "duplicateNamingStrategy": duplicate_naming_strategy
                }),
            )
            .map_err(|error| platform_error("准备媒体文档", error))?;
        let (fd, lease) = match document {
            MuxDocument::Unsupported => return Ok(None),
            MuxDocument::Published { result } => return Ok(Some(result)),
            MuxDocument::Writable { fd, lease } => (fd, lease),
        };
        let mut lease = MuxLease {
            handle: &self.handle,
            key,
            lease,
            active: true,
        };
        if fd < 0 {
            return Err(platform_error("打开媒体文档", "invalid descriptor"));
        }
        // SAFETY: beginMuxDocument installed the descriptor in the process-wide
        // lease table. Only finishMuxDocument with this lease token can close it.
        let owned = unsafe { BorrowedFd::borrow_raw(fd) }
            .try_clone_to_owned()
            .map_err(|error| platform_error("复制媒体文件描述符", error))?;
        // The Java Os.fcntlInt API needs Android 11. Query the descriptor in
        // native code on every supported API level, before FFmpeg writes to it.
        // SAFETY: F_GETFL takes no additional argument and never takes ownership.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 {
            return Err(platform_error(
                "读取媒体文件标志",
                std::io::Error::last_os_error(),
            ));
        }
        if flags & libc::O_ACCMODE != libc::O_RDWR || flags & libc::O_APPEND != 0 {
            drop(owned);
            lease.finish(false)?;
            return Ok(None);
        }
        if let Err(error) = write(File::from(owned)) {
            if let Err(cleanup) = lease.finish(false) {
                return Err(error.with_context(format!("清理临时文档失败：{cleanup}")));
            }
            return Err(error);
        }
        let result = lease
            .finish(true)?
            .ok_or_else(|| platform_error("提交媒体文档", "missing receipt"))?;
        Ok(Some(result))
    }

    fn confirm_mux_document(&self, key: &str, target: &DownloadExportTarget) -> BdlResult<()> {
        let DownloadExportTarget::DocumentTree {
            tree_uri,
            relative_path,
            document_uri,
            ..
        } = target;
        self.handle.run_mobile_plugin::<serde_json::Value>(
            "confirmMuxDocument",
            serde_json::json!({
                "key": key, "treeUri": tree_uri, "relativePath": relative_path, "documentUri": document_uri
            }),
        ).map(|_| ()).map_err(|error| platform_error("核对媒体文档", error))
    }

    fn document_sha256(&self, tree_uri: &str, uri: &str) -> BdlResult<Option<String>> {
        #[derive(Deserialize)]
        struct Response {
            sha256: Option<String>,
        }
        self.handle
            .run_mobile_plugin::<Response>(
                "hashExportDocument",
                DocumentPayload {
                    tree_uri,
                    document_uri: Some(uri),
                    relative_path: None,
                    expected: None,
                },
            )
            .map(|response| response.sha256)
            .map_err(|e| platform_error("核对导出副本", e))
    }
    fn inspect_document(
        &self,
        tree_uri: &str,
        document_uri: &str,
    ) -> BdlResult<Option<DocumentSnapshot>> {
        self.handle
            .run_mobile_plugin::<DocumentResponse>(
                "inspectDocument",
                DocumentPayload {
                    tree_uri,
                    document_uri: Some(document_uri),
                    relative_path: None,
                    expected: None,
                },
            )
            .map(|r| r.document)
            .map_err(|e| platform_error("检查导出文件", e))
    }
    fn delete_document(&self, tree_uri: &str, expected: &DocumentSnapshot) -> BdlResult<()> {
        self.handle
            .run_mobile_plugin::<serde_json::Value>(
                "deleteExportDocument",
                DocumentPayload {
                    tree_uri,
                    document_uri: Some(&expected.document_uri),
                    relative_path: None,
                    expected: Some(expected),
                },
            )
            .map(|_| ())
            .map_err(|e| platform_error("删除导出文件", e))
    }
    fn resolve_document(
        &self,
        tree_uri: &str,
        relative_path: &str,
    ) -> BdlResult<Option<DocumentSnapshot>> {
        self.handle
            .run_mobile_plugin::<DocumentResponse>(
                "inspectDocument",
                DocumentPayload {
                    tree_uri,
                    document_uri: None,
                    relative_path: Some(relative_path),
                    expected: None,
                },
            )
            .map(|r| r.document)
            .map_err(|e| platform_error("检查导出文件路径", e))
    }
    fn pick_document_tree(&self, persist: bool) -> BdlResult<Option<DocumentTreeDirectory>> {
        self.handle
            .run_mobile_plugin::<PickDirectoryResponse>(
                "pickDirectory",
                HashMap::from([("persist", persist)]),
            )
            .map(|response| response.directory)
            .map_err(|error| platform_error("选择保存目录", error))
    }

    fn read_clipboard_text(&self) -> BdlResult<String> {
        self.handle
            .run_mobile_plugin::<ClipboardTextResponse>("readClipboardText", ())
            .map(|response| response.text)
            .map_err(|error| platform_error("读取剪贴板", error))
    }

    fn write_clipboard_text(&self, text: &str) -> BdlResult<()> {
        self.handle
            .run_mobile_plugin::<serde_json::Value>(
                "writeClipboardText",
                serde_json::json!({"text":text}),
            )
            .map(|_| ())
            .map_err(|error| platform_error("写入剪贴板", error))
    }

    fn save_diagnostic_file(&self, path: &Path) -> BdlResult<bool> {
        self.handle
            .run_mobile_plugin::<DiagnosticSaveResponse>(
                "saveDiagnosticFile",
                serde_json::json!({"sourcePath":path}),
            )
            .map(|response| response.saved)
            .map_err(|error| platform_error("保存诊断文件", error))
    }

    fn save_image_to_gallery(
        &self,
        file_name: &str,
        mime_type: &str,
        base64_data: &str,
    ) -> BdlResult<String> {
        let legacy_permission = self
            .handle
            .run_mobile_plugin::<LegacyGalleryPermissionResponse>(
                "legacyGalleryPermissionRequired",
                (),
            )
            .map_err(|error| platform_error("检查相册权限", error))?;
        if legacy_permission.required {
            let states = self
                .handle
                .run_mobile_plugin::<HashMap<String, TauriPermissionState>>(
                    "requestPermissions",
                    PermissionRequestPayload {
                        permissions: [LEGACY_GALLERY_PERMISSION_ALIAS],
                    },
                )
                .map_err(|error| platform_error("请求相册权限", error))?;
            if states.get(LEGACY_GALLERY_PERMISSION_ALIAS) != Some(&TauriPermissionState::Granted) {
                return Err(BdlError::Platform {
                    message: "保存二维码需要照片和媒体写入权限。".to_owned(),
                });
            }
        }

        self.handle
            .run_mobile_plugin::<GallerySaveResponse>(
                "saveImageToGallery",
                SaveImagePayload {
                    file_name,
                    mime_type,
                    base64_data,
                },
            )
            .map(|response| response.uri)
            .map_err(|error| platform_error("保存图片到相册", error))
    }

    fn export_file(
        &self,
        source_path: &Path,
        target: &DownloadExportTarget,
    ) -> BdlResult<ExportResult> {
        let DownloadExportTarget::DocumentTree {
            tree_uri,
            relative_path,
            duplicate_naming_strategy,
            ..
        } = target;
        let source_path = source_path.to_str().ok_or_else(|| BdlError::Platform {
            message: "Android 导出源文件路径不是有效 UTF-8。".to_owned(),
        })?;
        self.handle
            .run_mobile_plugin::<ExportResult>(
                "exportFile",
                ExportFilePayload {
                    source_path,
                    tree_uri,
                    relative_path,
                    duplicate_naming_strategy: *duplicate_naming_strategy,
                },
            )
            .map_err(|error| platform_error("导出文件", error))
    }

    fn open_exported_file(&self, target: &DownloadExportTarget) -> BdlResult<()> {
        let DownloadExportTarget::DocumentTree {
            tree_uri,
            relative_path,
            document_uri,
            ..
        } = target;
        self.handle
            .run_mobile_plugin::<serde_json::Value>(
                "openExportFile",
                OpenExportPayload {
                    tree_uri,
                    relative_path,
                    document_uri: document_uri.as_deref(),
                },
            )
            .map(|_| ())
            .map_err(|error| platform_error("打开导出文件", error))
    }

    fn open_export_directory(&self, target: &DownloadExportTarget) -> BdlResult<()> {
        let DownloadExportTarget::DocumentTree {
            tree_uri,
            relative_path,
            document_uri,
            ..
        } = target;
        self.handle
            .run_mobile_plugin::<serde_json::Value>(
                "openExportDirectory",
                OpenExportPayload {
                    tree_uri,
                    relative_path,
                    document_uri: document_uri.as_deref(),
                },
            )
            .map(|_| ())
            .map_err(|error| platform_error("打开导出目录", error))
    }
}

fn platform_error(action: &str, error: impl std::fmt::Display) -> BdlError {
    BdlError::Platform {
        message: format!("{action}失败，请查看错误详情。"),
    }
    .with_context(format!("[stage=android_storage] action={action} {error}"))
}
