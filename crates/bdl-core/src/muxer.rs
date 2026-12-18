use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::process::hidden_command;

#[derive(Debug, thiserror::Error)]
pub enum MuxError {
    #[error("ffmpeg not found: {path}")]
    FfmpegNotFound { path: String },

    #[error("missing media input")]
    MissingMediaInput,

    #[error("ffmpeg failed with code {code:?}: {stderr}")]
    CommandFailed { code: Option<i32>, stderr: String },

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuxRequest {
    pub video_path: Option<PathBuf>,
    pub audio_path: Option<PathBuf>,
    pub output_path: PathBuf,
    pub cover_path: Option<PathBuf>,
    pub subtitle_paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MediaMuxerConfig {
    pub ffmpeg_path: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct MediaMuxer {
    ffmpeg_path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FfmpegProbe {
    pub path: PathBuf,
    pub version: String,
}

impl MediaMuxer {
    pub fn new(config: MediaMuxerConfig) -> Result<Self, MuxError> {
        let ffmpeg_path = match config.ffmpeg_path {
            Some(path) => ensure_executable(path)?,
            None => find_in_path("ffmpeg")?,
        };

        Ok(Self { ffmpeg_path })
    }

    pub fn with_ffmpeg_path(path: PathBuf) -> Self {
        Self { ffmpeg_path: path }
    }

    pub fn ffmpeg_path(&self) -> &Path {
        &self.ffmpeg_path
    }

    pub async fn probe(&self) -> Result<FfmpegProbe, MuxError> {
        let ffmpeg_path = ensure_executable(self.ffmpeg_path.clone())?;
        let output = hidden_command(&ffmpeg_path)
            .arg("-version")
            .output()
            .await?;
        if !output.status.success() {
            return Err(MuxError::CommandFailed {
                code: output.status.code(),
                stderr: stderr_summary(&output.stderr),
            });
        }

        let version = String::from_utf8_lossy(&output.stdout)
            .lines()
            .next()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .ok_or_else(|| MuxError::CommandFailed {
                code: output.status.code(),
                stderr: "ffmpeg returned no version information".to_owned(),
            })?
            .to_owned();

        if !version.to_ascii_lowercase().starts_with("ffmpeg version") {
            return Err(MuxError::CommandFailed {
                code: output.status.code(),
                stderr: format!("unexpected FFmpeg version banner: {version}"),
            });
        }

        Ok(FfmpegProbe {
            path: ffmpeg_path,
            version,
        })
    }

    pub async fn mux(&self, request: &MuxRequest) -> Result<(), MuxError> {
        let ffmpeg_path = ensure_executable(self.ffmpeg_path.clone())?;
        // Keep the original untouched until the encoder has produced a complete file.
        let destination = &request.output_path;
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let existed = destination.try_exists()?;
        let mut suffix = OsString::from(".");
        suffix.push(destination.extension().unwrap_or_default());
        let temporary = tempfile::Builder::new()
            .prefix(".bdl-mux-")
            .suffix(&suffix)
            .tempfile_in(parent)?
            .into_temp_path();
        let staged = MuxRequest {
            output_path: temporary.to_path_buf(),
            ..request.clone()
        };
        let request = &staged;
        let mut command = hidden_command(ffmpeg_path);
        command.kill_on_drop(true);
        for arg in ffmpeg_args(request)? {
            command.arg(arg);
        }
        let output = command.output().await?;

        #[cfg(windows)]
        let output = if !output.status.success()
            && lower_extension(&request.output_path).as_deref() == Some("mp3")
            && String::from_utf8_lossy(&output.stderr).contains("Unknown encoder 'libmp3lame'")
        {
            // Some Windows FFmpeg builds ship the native Media Foundation encoder only.
            let mut args = ffmpeg_args(request)?;
            for arg in &mut args {
                if arg == "libmp3lame" {
                    *arg = os("mp3_mf");
                }
            }
            if let Some(index) = args.iter().position(|arg| arg == "-q:a") {
                args[index] = os("-b:a");
                args[index + 1] = os("192k");
            }
            let output_path = args.pop().unwrap();
            args.extend([os("-ar"), os("44100"), output_path]);
            hidden_command(&self.ffmpeg_path)
                .kill_on_drop(true)
                .args(args)
                .output()
                .await?
        } else {
            output
        };

        if output.status.success() {
            let metadata = tokio::fs::metadata(&temporary).await?;
            if !metadata.is_file() || metadata.len() == 0 {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "FFmpeg 没有生成有效文件",
                )
                .into());
            }
            if existed {
                temporary.persist(destination)
            } else {
                temporary.persist_noclobber(destination)
            }
            .map_err(|err| err.error)?;
            return Ok(());
        }

        Err(MuxError::CommandFailed {
            code: output.status.code(),
            stderr: stderr_summary(&output.stderr),
        })
    }
}

fn ffmpeg_args(request: &MuxRequest) -> Result<Vec<OsString>, MuxError> {
    if request.video_path.is_none() && request.audio_path.is_none() {
        return Err(MuxError::MissingMediaInput);
    }

    if lower_extension(&request.output_path).as_deref() == Some("mp3") {
        return basic_mux_args(request);
    }

    let cover_path = request
        .cover_path
        .as_deref()
        .filter(|path| supports_cover_embedding(&request.output_path, path));
    let subtitle_paths = request
        .subtitle_paths
        .iter()
        .filter(|path| supports_subtitle_embedding(&request.output_path, path))
        .map(PathBuf::as_path)
        .collect::<Vec<_>>();

    if cover_path.is_none() && subtitle_paths.is_empty() {
        return basic_mux_args(request);
    }

    let mut args = vec![os("-y")];
    let mut next_input_index = 0usize;
    let video_input_index = push_optional_input(
        &mut args,
        request.video_path.as_ref(),
        &mut next_input_index,
    );
    let audio_input_index = push_optional_input(
        &mut args,
        request.audio_path.as_ref(),
        &mut next_input_index,
    );
    let cover_input_index = cover_path
        .filter(|_| !is_mkv(&request.output_path))
        .map(|path| {
            args.extend([os("-i"), path.as_os_str().to_owned()]);
            let index = next_input_index;
            next_input_index += 1;
            index
        });

    let mut subtitle_input_indices = Vec::with_capacity(subtitle_paths.len());
    for subtitle_path in subtitle_paths {
        args.extend([os("-i"), subtitle_path.as_os_str().to_owned()]);
        subtitle_input_indices.push(next_input_index);
        next_input_index += 1;
    }

    if let Some(index) = video_input_index {
        args.extend([os("-map"), os(format!("{index}:v:0"))]);
    }
    if let Some(index) = audio_input_index {
        args.extend([os("-map"), os(format!("{index}:a:0"))]);
    }
    if let Some(index) = cover_input_index {
        args.extend([os("-map"), os(format!("{index}:v:0"))]);
    }
    for index in &subtitle_input_indices {
        args.extend([os("-map"), os(format!("{index}:0"))]);
    }

    if subtitle_input_indices.is_empty() || !is_mp4_like(&request.output_path) {
        args.extend([os("-c"), os("copy")]);
    } else {
        if video_input_index.is_some() || cover_input_index.is_some() {
            args.extend([os("-c:v"), os("copy")]);
        }
        if audio_input_index.is_some() {
            args.extend([os("-c:a"), os("copy")]);
        }
        args.extend([os("-c:s"), os("mov_text")]);
    }

    if cover_input_index.is_some() {
        let cover_stream_index = if video_input_index.is_some() { 1 } else { 0 };
        args.extend([
            os(format!("-disposition:v:{cover_stream_index}")),
            os("attached_pic"),
        ]);
    }

    if let Some(path) = cover_path.filter(|_| is_mkv(&request.output_path)) {
        let (mime, filename) = if lower_extension(path).as_deref() == Some("png") {
            ("image/png", "cover.png")
        } else {
            ("image/jpeg", "cover.jpg")
        };
        args.extend([
            os("-attach"),
            path.as_os_str().to_owned(),
            os("-metadata:s:t:0"),
            os(format!("mimetype={mime}")),
            os("-metadata:s:t:0"),
            os(format!("filename={filename}")),
        ]);
    }

    push_output(&mut args, &request.output_path);
    Ok(args)
}

fn basic_mux_args(request: &MuxRequest) -> Result<Vec<OsString>, MuxError> {
    if lower_extension(&request.output_path).as_deref() == Some("mp3") {
        let audio = request
            .audio_path
            .as_ref()
            .filter(|_| request.video_path.is_none())
            .ok_or(MuxError::MissingMediaInput)?;
        let mut args = vec![os("-y"), os("-i"), audio.as_os_str().to_owned()];
        let cover = request
            .cover_path
            .as_deref()
            .filter(|path| supports_cover_embedding(&request.output_path, path));
        if let Some(path) = cover {
            args.extend([os("-i"), path.as_os_str().to_owned()]);
        }
        args.extend([
            os("-map"),
            os("0:a:0"),
            os("-c:a"),
            os("libmp3lame"),
            os("-q:a"),
            os("2"),
            os("-ac"),
            os("2"),
        ]);
        if cover.is_some() {
            args.extend([
                os("-map"),
                os("1:v:0"),
                os("-c:v"),
                os("copy"),
                os("-disposition:v:0"),
                os("attached_pic"),
                os("-metadata:s:v:0"),
                os("title=Cover"),
                os("-metadata:s:v:0"),
                os("comment=Cover (front)"),
                os("-id3v2_version"),
                os("3"),
            ]);
        } else {
            args.push(os("-vn"));
        }
        push_output(&mut args, &request.output_path);
        return Ok(args);
    }
    let mut args = vec![os("-y")];
    let mut next_input_index = 0usize;
    push_optional_input(
        &mut args,
        request.video_path.as_ref(),
        &mut next_input_index,
    );
    push_optional_input(
        &mut args,
        request.audio_path.as_ref(),
        &mut next_input_index,
    );
    args.extend([os("-c"), os("copy")]);
    push_output(&mut args, &request.output_path);
    Ok(args)
}

fn push_output(args: &mut Vec<OsString>, output_path: &Path) {
    if is_mp4_like(output_path) {
        // FFmpeg's MOV/MP4 writer requires unofficial compliance (-1) to preserve
        // AV_PKT_DATA_DOVI_CONF, and older FFmpeg builds (<= 5.0) require experimental
        // compliance (-2) to mux FLAC (Bilibili Hi-Res) into MP4. `-strict experimental`
        // satisfies both while MP4 output uses stream copy.
        args.extend([os("-strict"), os("experimental")]);
    }
    args.push(output_path.as_os_str().to_owned());
}

pub fn supports_cover_embedding(output_path: &Path, cover_path: &Path) -> bool {
    (is_mp4_like(output_path)
        || is_mkv(output_path)
        || lower_extension(output_path).as_deref() == Some("mp3"))
        && matches!(
            lower_extension(cover_path).as_deref(),
            Some("jpg" | "jpeg" | "png")
        )
}

pub fn supports_subtitle_embedding(output_path: &Path, subtitle_path: &Path) -> bool {
    let subtitle_extension = lower_extension(subtitle_path);
    if is_mp4_like(output_path) {
        return matches!(subtitle_extension.as_deref(), Some("srt" | "vtt"));
    }
    if is_mkv(output_path) {
        return matches!(
            subtitle_extension.as_deref(),
            Some("srt" | "ass" | "ssa" | "vtt")
        );
    }
    false
}

fn is_mp4_like(path: &Path) -> bool {
    matches!(
        lower_extension(path).as_deref(),
        Some("mp4" | "m4v" | "mov")
    )
}

fn is_mkv(path: &Path) -> bool {
    matches!(lower_extension(path).as_deref(), Some("mkv"))
}

fn lower_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
}

fn os(value: impl Into<OsString>) -> OsString {
    value.into()
}

fn push_optional_input(
    args: &mut Vec<OsString>,
    path: Option<&PathBuf>,
    next_input_index: &mut usize,
) -> Option<usize> {
    let path = path?;
    args.extend([os("-i"), path.as_os_str().to_owned()]);
    let index = *next_input_index;
    *next_input_index += 1;
    Some(index)
}

fn ensure_executable(path: PathBuf) -> Result<PathBuf, MuxError> {
    if path.is_file() {
        Ok(path)
    } else {
        Err(MuxError::FfmpegNotFound {
            path: path.display().to_string(),
        })
    }
}

fn find_in_path(name: &str) -> Result<PathBuf, MuxError> {
    if let Some(paths) = env::var_os("PATH") {
        for dir in env::split_paths(&paths) {
            for candidate in executable_candidates(&dir, name) {
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
    }

    for candidate in platform_executable_candidates(name) {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(MuxError::FfmpegNotFound {
        path: name.to_owned(),
    })
}

#[cfg(windows)]
fn executable_candidates(dir: &Path, name: &str) -> Vec<PathBuf> {
    vec![
        dir.join(format!("{name}.exe")),
        dir.join(format!("{name}.cmd")),
        dir.join(format!("{name}.bat")),
        dir.join(name),
    ]
}

#[cfg(not(windows))]
fn executable_candidates(dir: &Path, name: &str) -> Vec<PathBuf> {
    vec![dir.join(name)]
}

#[cfg(target_os = "macos")]
fn platform_executable_candidates(name: &str) -> Vec<PathBuf> {
    [
        "/opt/homebrew/bin",
        "/usr/local/bin",
        "/opt/local/bin",
        "/usr/local/opt/ffmpeg/bin",
    ]
    .into_iter()
    .map(|dir| Path::new(dir).join(name))
    .collect()
}

#[cfg(target_os = "linux")]
fn platform_executable_candidates(name: &str) -> Vec<PathBuf> {
    ["/usr/local/bin", "/usr/bin", "/bin"]
        .into_iter()
        .map(|dir| Path::new(dir).join(name))
        .collect()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn platform_executable_candidates(_name: &str) -> Vec<PathBuf> {
    Vec::new()
}

fn stderr_summary(stderr: &[u8]) -> String {
    let text = String::from_utf8_lossy(stderr);
    let trimmed = text.trim();
    if trimmed.chars().count() <= 500 {
        trimmed.to_owned()
    } else {
        // FFmpeg prints its banner first and actionable failures last. Keep Unicode intact.
        let tail = trimmed
            .chars()
            .rev()
            .take(500)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<String>();
        format!("...{tail}")
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_ffmpeg_fallbacks_cover_desktop_launcher_paths() {
        assert_eq!(
            super::platform_executable_candidates("ffmpeg"),
            vec![
                std::path::PathBuf::from("/usr/local/bin/ffmpeg"),
                std::path::PathBuf::from("/usr/bin/ffmpeg"),
                std::path::PathBuf::from("/bin/ffmpeg"),
            ]
        );
    }

    #[test]
    fn media_preferences_mp4_allows_dolby_and_flac_in_both_mux_paths() {
        use super::{MuxRequest, ffmpeg_args, os};
        for with_subtitles in [false, true] {
            for extension in ["mp4", "m4v", "mov", "mkv"] {
                let request = MuxRequest {
                    video_path: Some("video.m4s".into()),
                    audio_path: Some("audio.m4s".into()),
                    output_path: format!("output.{extension}").into(),
                    cover_path: None,
                    subtitle_paths: if with_subtitles {
                        vec!["subtitle.srt".into()]
                    } else {
                        vec![]
                    },
                };
                let args = ffmpeg_args(&request).unwrap();
                let has_experimental_compliance = args
                    .windows(2)
                    .any(|pair| pair == [os("-strict"), os("experimental")]);
                assert_eq!(has_experimental_compliance, extension != "mkv");
                assert_eq!(args.last().unwrap(), request.output_path.as_os_str());
                assert!(args.contains(&os("copy")));
            }
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_ffmpeg_fallbacks_cover_common_package_managers() {
        use std::path::PathBuf;

        assert_eq!(
            super::platform_executable_candidates("ffmpeg"),
            vec![
                PathBuf::from("/opt/homebrew/bin/ffmpeg"),
                PathBuf::from("/usr/local/bin/ffmpeg"),
                PathBuf::from("/opt/local/bin/ffmpeg"),
                PathBuf::from("/usr/local/opt/ffmpeg/bin/ffmpeg"),
            ]
        );
    }
}
