//! 调用方只拿到与登录态、素材绑定的密文。SDK 不写入 Cookie、存储授权或本地状态文件。
use super::{BpiError, BpiResult, Bucket, UploadLine, file_error};
use crate::session::RequestSession;
use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey},
    hkdf::{HKDF_SHA256, Salt},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};

const MAX_CHECKPOINT: usize = 128 * 1024;

/// 一个处于上传中的断点。可将 [UploadCheckpoint::as_bytes] 原样保存到私有存储。
/// 恢复时必须使用同一登录态和同名、相同内容的文件。不要在不同任务间复用断点。
#[derive(Clone)]
pub struct UploadCheckpoint(Vec<u8>);

impl UploadCheckpoint {
    /// 从调用方的存储读取密文，真正的完整性检查在恢复上传前完成。
    pub fn from_bytes(bytes: &[u8]) -> BpiResult<Self> {
        if !(NONCE_LEN + AES_256_GCM.tag_len()..=MAX_CHECKPOINT).contains(&bytes.len()) {
            return Err(invalid_checkpoint());
        }
        Ok(Self(bytes.to_vec()))
    }

    /// 供调用方保存的完整密文，不能写入日志。
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

fn invalid_checkpoint() -> BpiError {
    BpiError::invalid_parameter(
        "checkpoint",
        "断点无效或登录态、文件名、文件内容与原上传不一致",
    )
}

/// [0, next) 已连续完成。并发窗口中提前完成的分片单独记下，避免按总字节数跳过空洞。
#[derive(Serialize, Deserialize, Default)]
pub(super) struct Confirmed {
    pub next: u64,
    pending: BTreeSet<u64>,
}

impl Confirmed {
    pub fn contains(&self, chunk: u64) -> bool {
        chunk < self.next || self.pending.contains(&chunk)
    }

    pub fn acknowledge(&mut self, chunk: u64) {
        self.pending.insert(chunk);
        while self.pending.remove(&self.next) {
            self.next += 1;
        }
    }

    pub fn uploaded(&self, total: u64, chunk_size: u64) -> BpiResult<u64> {
        let chunks = total.div_ceil(chunk_size);
        if self.next > chunks || self.pending.iter().any(|&i| i <= self.next || i >= chunks) {
            return Err(invalid_checkpoint());
        }
        let prefix = (self.next * chunk_size).min(total);
        let extra: u64 = self
            .pending
            .iter()
            .map(|i| (total - i * chunk_size).min(chunk_size))
            .sum();
        Ok(prefix + extra)
    }
}

#[derive(Serialize, Deserialize)]
pub(super) struct State {
    pub bucket: Bucket,
    pub line: Option<UploadLine>,
    pub upload_id: String,
    pub confirmed: Confirmed,
    pub merging: bool,
}

pub(super) struct Binding {
    key: RandomizedNonceKey,
    pub digest: [u8; 32],
}

impl Binding {
    pub async fn new(
        session: &RequestSession<'_>,
        name: &str,
        reader: &mut (impl AsyncRead + AsyncSeek + Unpin),
    ) -> BpiResult<Self> {
        let account = session.get_account().ok_or_else(BpiError::auth_required)?;
        // 将用途和格式版本纳入 HKDF。只使用同一账号、同一登录态的本地秘密。
        let salt = Salt::new(HKDF_SHA256, b"bpi-rs/upos/checkpoint/v1");
        let prk = salt.extract(account.sessdata.as_bytes());
        let mut key = [0; 32];
        prk.expand(&[account.dede_user_id.as_bytes()], &AES_256_GCM)
            .and_then(|okm| okm.fill(&mut key))
            .map_err(|_| invalid_checkpoint())?;
        let key = RandomizedNonceKey::new(&AES_256_GCM, &key).map_err(|_| invalid_checkpoint())?;
        let mut hash = Self::hasher(name);
        let mut block = vec![0; 1024 * 1024];
        loop {
            let n = reader.read(&mut block).await.map_err(file_error)?;
            if n == 0 {
                break;
            }
            hash.update(&block[..n]);
        }
        reader.rewind().await.map_err(file_error)?;
        session.ensure_current()?;
        Ok(Self {
            key,
            digest: hash.finalize().into(),
        })
    }

    pub fn hasher(name: &str) -> Sha256 {
        let mut hash = Sha256::new();
        hash.update(name.as_bytes());
        hash.update([0]);
        hash
    }

    pub fn seal(&self, state: &State) -> BpiResult<UploadCheckpoint> {
        let mut bytes = serde_json::to_vec(state)?;
        let nonce = self
            .key
            .seal_in_place_append_tag(Aad::from(self.digest), &mut bytes)
            .map_err(|_| invalid_checkpoint())?;
        bytes.extend_from_slice(nonce.as_ref());
        if bytes.len() > MAX_CHECKPOINT {
            return Err(invalid_checkpoint());
        }
        Ok(UploadCheckpoint(bytes))
    }

    pub fn open(&self, checkpoint: &UploadCheckpoint) -> BpiResult<State> {
        let (bytes, nonce) = checkpoint.0.split_at(checkpoint.0.len() - NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| invalid_checkpoint())?;
        let mut bytes = bytes.to_vec();
        let plain = self
            .key
            .open_in_place(nonce, Aad::from(self.digest), &mut bytes)
            .map_err(|_| invalid_checkpoint())?;
        let state: State = serde_json::from_slice(plain).map_err(|_| invalid_checkpoint())?;
        if state.merging {
            return Err(BpiError::invalid_parameter(
                "checkpoint",
                "可能已发送合并请求，请先核实素材状态，不能重复合并",
            ));
        }
        Ok(state)
    }
}
