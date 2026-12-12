use std::fs::File;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use bdl_core::muxer::MuxRequest;
use bdl_core::{BdlError, BdlResult};
use bdl_tauri::media_mux::{MediaMuxBackend, MediaMuxBackendImpl};
use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

use crate::native;

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::<R>::new("bdl-mobile-media")
        .setup(|app, _| {
            app.manage(MediaMuxBackend::from_impl(AndroidMediaMuxBackend));
            Ok(())
        })
        .build()
}

struct AndroidMediaMuxBackend;

fn failure(detail: impl std::fmt::Display) -> BdlError {
    BdlError::Platform {
        message: "Android 媒体处理失败，请查看错误详情。".into(),
    }
    .with_context(format!("[stage=android_media code=mux_failed] {detail}"))
}

fn write_media(request: &MuxRequest, file: &File) -> BdlResult<u64> {
    let ext = request
        .output_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let format = match ext.as_str() {
        "mp4" | "m4v" | "mov" => c"mp4",
        "mkv" => c"matroska",
        "mp3" if request.video_path.is_none() && request.audio_path.is_some() => c"mp3",
        _ => return Err(failure("无效的媒体输出格式或轨道组合")),
    };
    if !request.subtitle_paths.is_empty() || (request.cover_path.is_some() && ext != "mp3") {
        return Err(BdlError::Platform {
            message: "Android 仅支持在 MP3 中嵌入封面，视频附件请保存独立文件。".into(),
        });
    }
    native::write(request, format, file).map_err(failure)?;
    let size = file.metadata().map_err(failure)?.len();
    if size == 0 {
        return Err(failure("媒体输出为空"));
    }
    Ok(size)
}

#[async_trait]
impl MediaMuxBackendImpl for AndroidMediaMuxBackend {
    async fn mux(&self, request: &MuxRequest, _ffmpeg_path: Option<PathBuf>) -> BdlResult<()> {
        let request = request.clone();
        tokio::task::spawn_blocking(move || {
            let target = &request.output_path;
            let parent = target
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."));
            let temp = tempfile::Builder::new()
                .prefix(".bdl-mux-")
                .tempfile_in(parent)
                .map_err(failure)?;
            write_media(&request, temp.as_file())?;
            temp.persist(target).map_err(failure)?;
            Ok(())
        })
        .await
        .map_err(failure)?
    }

    fn mux_to_file(&self, request: &MuxRequest, file: File) -> BdlResult<u64> {
        write_media(request, &file)
    }
}
