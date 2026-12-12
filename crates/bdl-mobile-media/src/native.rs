//! One blocking worker owns the session. FFmpeg structures stay behind the C
//! ABI so a library update cannot silently change their layout in Rust.
use bdl_core::muxer::MuxRequest;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::fs::File;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::ptr::NonNull;

type Handle = *mut c_void;
const VIDEO: c_int = 0;
const AUDIO: c_int = 1;

unsafe extern "C" {
    fn bdl_create() -> Handle;
    fn bdl_free(job: Handle);
    fn bdl_error(code: c_int, message: *mut c_char, len: usize);
    fn bdl_output(job: Handle, format: *const c_char, fd: c_int) -> c_int;
    fn bdl_input(job: Handle, kind: c_int, path: *const c_char) -> c_int;
    fn bdl_header(job: Handle) -> c_int;
    fn bdl_next(job: Handle, kind: c_int) -> c_int;
    fn bdl_video_first(job: Handle) -> c_int;
    fn bdl_copy_packet(job: Handle, kind: c_int) -> c_int;
    fn bdl_mp3(job: Handle, cover: *const c_char) -> c_int;
    fn bdl_finish(job: Handle) -> c_int;
}

struct Session(NonNull<c_void>);

impl Drop for Session {
    fn drop(&mut self) {
        // SAFETY: the session is created once and never shared or transferred.
        unsafe { bdl_free(self.0.as_ptr()) }
    }
}

fn check(code: c_int, stage: &str) -> Result<c_int, String> {
    if code >= 0 {
        return Ok(code);
    }
    let mut buf = [0; 256];
    // SAFETY: bdl_error writes a bounded, NUL-terminated error description.
    let reason = unsafe {
        bdl_error(code, buf.as_mut_ptr(), buf.len());
        CStr::from_ptr(buf.as_ptr())
    };
    Err(format!("{stage}: {} ({code})", reason.to_string_lossy()))
}

fn filename(path: &Path) -> Result<CString, String> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| "文件路径包含空字符".into())
}

pub(super) fn write(request: &MuxRequest, format: &CStr, file: &File) -> Result<(), String> {
    if request.video_path.is_none() && request.audio_path.is_none() {
        return Err("缺少音视频输入".into());
    }
    // SAFETY: every call below is synchronous. Strings live through the call,
    // FFmpeg duplicates the fd, and the guard frees partially opened streams.
    let session = Session(NonNull::new(unsafe { bdl_create() }).ok_or("内存不足")?);
    let job = session.0.as_ptr();
    let mp3 = format == c"mp3";
    unsafe {
        check(
            bdl_output(job, format.as_ptr(), file.as_raw_fd()),
            "打开成品",
        )?;
        for (kind, path, label) in [
            (VIDEO, request.video_path.as_deref(), "打开视频"),
            (AUDIO, request.audio_path.as_deref(), "打开音频"),
        ] {
            if let Some(path) = path {
                check(bdl_input(job, kind, filename(path)?.as_ptr()), label)?;
            }
        }
        if mp3 {
            let cover = request.cover_path.as_deref().map(filename).transpose()?;
            check(
                bdl_mp3(job, cover.as_ref().map_or(std::ptr::null(), |p| p.as_ptr())),
                "转换 MP3",
            )?;
        } else {
            check(bdl_header(job), "写入媒体头")?;
            let mut video = request.video_path.is_some() && next(job, VIDEO)?;
            let mut audio = request.audio_path.is_some() && next(job, AUDIO)?;
            if video != request.video_path.is_some() || audio != request.audio_path.is_some() {
                return Err("输入轨道没有有效数据包".into());
            }
            // Hold at most one input packet per track, ordered by the source
            // time bases, including B-frames and unequal track durations.
            while video || audio {
                if video && (!audio || bdl_video_first(job) != 0) {
                    check(bdl_copy_packet(job, VIDEO), "封装视频")?;
                    video = next(job, VIDEO)?;
                } else {
                    check(bdl_copy_packet(job, AUDIO), "封装音频")?;
                    audio = next(job, AUDIO)?;
                }
            }
        }
        check(bdl_finish(job), "完成媒体文件")?;
    }
    Ok(())
}

unsafe fn next(job: Handle, kind: c_int) -> Result<bool, String> {
    // SAFETY: the caller passes an open session and a selected input track.
    Ok(check(unsafe { bdl_next(job, kind) }, "读取媒体包")? != 0)
}
