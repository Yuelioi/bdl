//! 上传会话和分片发送。队列归当前 Future 持有，出错或取消后不留下后台上传任务。
use super::*;
use bytes::Bytes;

impl UploadPlan<'_> {
    fn check_target(&self, bucket: &Bucket) -> BpiResult<Target> {
        let target = Target::from_bucket(bucket, self.profile)?;
        if !(1..=MAX_PARTS).contains(&self.total.div_ceil(target.chunk_size)) {
            return Err(BpiError::unsupported_response("上传分片数量超出允许范围"));
        }
        Ok(target)
    }

    async fn start(
        &self,
        session: &RequestSession<'_>,
        storage: &Client,
        send: &impl AsyncFn(RequestBuilder) -> BpiResult<Bytes>,
    ) -> BpiResult<(State, Target)> {
        let body = send(self.preupload(session)?).await?;
        wire::check_upload(&body)?;
        let bucket: Bucket = wire::decode(&body)?;
        let target = self.check_target(&bucket)?;
        let mut url = target.url.clone();
        url.set_query(Some("uploads&output=json"));
        session.ensure_current()?;
        let request = storage.post(url).header("X-Upos-Auth", target.auth.clone());
        let request = if self.profile == Profile::Song {
            request.query(&[
                ("profile", self.profile.name()),
                ("filesize", &self.total.to_string()),
                ("partsize", &bucket.chunk_size.to_string()),
                ("biz_id", &bucket.biz_id.to_string()),
            ])
        } else {
            request
        };
        let body = send(request).await?;
        wire::check_upload(&body)?;
        let Started { upload_id } = wire::decode(&body)?;
        if upload_id.trim().is_empty() {
            return Err(BpiError::MissingData);
        }
        Ok((
            State {
                bucket,
                line: self.options.line.clone(),
                upload_id,
                confirmed: Default::default(),
                merging: false,
            },
            target,
        ))
    }

    pub(super) async fn transfer(
        &self,
        session: &RequestSession<'_>,
        mut reader: impl AsyncRead + Unpin,
        previous: Option<State>,
        expected: Option<[u8; 32]>,
        mut notify: impl FnMut(UploadProgress, &State) -> BpiResult<()>,
        send: impl AsyncFn(RequestBuilder) -> BpiResult<Bytes>,
    ) -> BpiResult<UploadedMaterial> {
        session.ensure_current()?;
        let storage = session
            .client
            .storage_client_builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(300))
            .build()?;
        let (mut state, target) = match previous {
            Some(state) => {
                if self.options.line.is_some() && self.options.line != state.line {
                    return Err(BpiError::invalid_parameter("line", "请使用原上传线路续传"));
                }
                let target = self.check_target(&state.bucket)?;
                (state, target)
            }
            None => self.start(session, &storage, &send).await?,
        };
        session.ensure_current()?;
        let total = self.total;
        let chunks = total.div_ceil(target.chunk_size);
        let mut progress = UploadProgress {
            uploaded: state.confirmed.uploaded(total, target.chunk_size)?,
            total,
        };
        notify(progress, &state)?;
        let mut hash = expected.map(|_| Binding::hasher(self.name));
        let mut pending = FuturesUnordered::new();
        let window = u64::from(self.options.parallelism);
        let mut chunk = 0;
        while chunk < chunks || !pending.is_empty() {
            // 顺序读取但允许窗口内乱序完成。未确认的最早分片限制窗口，断点保持有界。
            while chunk < chunks && chunk < state.confirmed.next + window {
                let start = chunk * target.chunk_size;
                let length = (total - start).min(target.chunk_size);
                let size = usize::try_from(length)
                    .map_err(|_| BpiError::unsupported_response("分片长度超出本机可用范围"))?;
                let mut data = vec![0; size];
                reader.read_exact(&mut data).await.map_err(file_error)?;
                if let Some(hash) = hash.as_mut() {
                    hash.update(&data);
                }
                if !state.confirmed.contains(chunk) {
                    let range = Range {
                        upload_id: &state.upload_id,
                        chunks,
                        total,
                        chunk,
                        size,
                        part_number: chunk + 1,
                        start,
                        end: start + length,
                    };
                    let put = storage
                        .put(target.url.clone())
                        .header("X-Upos-Auth", target.auth.clone())
                        .header(reqwest::header::CONTENT_TYPE, "application/octet-stream")
                        .query(&range)
                        .body(data);
                    pending.push(put_part(session, &send, put, chunk, length));
                }
                chunk += 1;
            }
            if let Some(result) = pending.next().await {
                let (part, size) = result?;
                state.confirmed.acknowledge(part);
                progress.uploaded += size;
                if expected.is_none() || progress.uploaded < total {
                    notify(progress, &state)?;
                }
            }
        }
        if state.confirmed.next != chunks || progress.uploaded != total {
            return Err(BpiError::unsupported_response(
                "分片尚未全部确认，已停止合并",
            ));
        }
        if reader.read(&mut [0; 1]).await.map_err(file_error)? != 0
            || hash.map(|h| <[u8; 32]>::from(h.finalize())) != expected
        {
            return Err(BpiError::invalid_parameter(
                "video",
                "上传期间文件内容或长度改变，已停止合并",
            ));
        }
        if expected.is_some() {
            // 先持久化不可重发状态。网络断开时无法判断服务端是否已完成合并。
            state.merging = true;
            notify(progress, &state)?;
        }
        let parts: Vec<_> = (1..=chunks)
            .map(|part_number| Part {
                part_number,
                e_tag: "etag",
            })
            .collect();
        let request = storage
            .post(target.url)
            .header("X-Upos-Auth", target.auth)
            .query(&[
                ("name", self.name),
                ("uploadId", state.upload_id.as_str()),
                ("biz_id", &target.material.biz_id.to_string()),
                ("output", "json"),
                ("profile", self.profile.name()),
            ])
            .json(&serde_json::json!({"parts":parts}));
        session.ensure_current()?;
        let body = send(request).await?;
        wire::check_upload(&body)?;
        let result: Completed = wire::decode(&body)?;
        if result.ok != 1 {
            return Err(BpiError::unsupported_response("素材分片合并未成功"));
        }
        session.ensure_current()?;
        Ok(target.material)
    }
}

async fn put_part(
    session: &RequestSession<'_>,
    send: &impl AsyncFn(RequestBuilder) -> BpiResult<Bytes>,
    request: RequestBuilder,
    index: u64,
    length: u64,
) -> BpiResult<(u64, u64)> {
    session.ensure_current()?;
    check_part(&send(request).await?)?;
    session.ensure_current()?;
    Ok((index, length))
}
