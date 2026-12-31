//! 分块解压，预算在每个外层 WebSocket 消息的所有内层数据包之间共享。
use crate::{BpiError, BpiResult};
use brotli::{BrotliDecompressStream, BrotliResult, BrotliState, HeapAlloc};
use flate2::{Decompress, FlushDecompress, Status};

fn invalid() -> BpiError {
    BpiError::parse("直播压缩包损坏、不完整或解压超限")
}

pub(super) fn expand(version: u16, input: &[u8], limit: usize) -> BpiResult<Vec<u8>> {
    let mut output = Vec::new();
    let mut block = [0; 8192];
    let mut extend = |bytes: &[u8]| -> BpiResult<()> {
        if bytes.len() > limit - output.len() {
            return Err(invalid());
        }
        output.extend_from_slice(bytes);
        Ok(())
    };

    match version {
        2 => {
            let mut decoder = Decompress::new(true);
            let mut pos = 0;
            loop {
                let before = decoder.total_out();
                let status = decoder
                    .decompress(&input[pos..], &mut block, FlushDecompress::None)
                    .map_err(|_| invalid())?;
                let size = usize::try_from(decoder.total_out() - before).map_err(|_| invalid())?;
                let next = usize::try_from(decoder.total_in()).map_err(|_| invalid())?;
                extend(&block[..size])?;
                if status == Status::StreamEnd && next == input.len() {
                    break;
                }
                if status != Status::Ok || (next == pos && size == 0) {
                    return Err(invalid());
                }
                pos = next;
            }
        }
        3 => {
            // 禁用 Brotli 扩展大窗口，避免在检查输出大小前先分配超大滑动窗口。
            let mut state = BrotliState::new_strict(
                HeapAlloc::default(),
                HeapAlloc::default(),
                HeapAlloc::default(),
            );
            let (mut remaining, mut pos, mut total) = (input.len(), 0, 0);
            loop {
                let mut capacity = block.len();
                let mut size = 0;
                let status = BrotliDecompressStream(
                    &mut remaining,
                    &mut pos,
                    input,
                    &mut capacity,
                    &mut size,
                    &mut block,
                    &mut total,
                    &mut state,
                );
                extend(&block[..size])?;
                match status {
                    BrotliResult::ResultSuccess if remaining == 0 => break,
                    BrotliResult::NeedsMoreOutput if size > 0 => {}
                    _ => return Err(invalid()),
                }
            }
        }
        _ => return Err(invalid()),
    }
    Ok(output)
}
