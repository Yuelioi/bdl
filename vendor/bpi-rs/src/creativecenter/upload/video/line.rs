//! 只允许使用预上传服务分配的 UPOS 线路参数。实际接收文件的节点仍需独立验证。

use super::{BpiError, BpiResult, CreativeCenterClient, PREUPLOAD, wire};
use serde::{Deserialize, Serialize};

/// 本次申请上传所用的 UPOS 线路，从 [CreativeCenterClient::upload_lines] 选择。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadLine {
    upcdn: String,
    zone: String,
    probe_version: String,
}

impl UploadLine {
    /// CDN 标识，适合展示给用户选择。
    pub fn cdn(&self) -> &str {
        &self.upcdn
    }

    /// 存储区域。
    pub fn zone(&self) -> &str {
        &self.zone
    }

    fn valid(&self) -> bool {
        [&self.upcdn, &self.zone, &self.probe_version]
            .iter()
            .all(|s| {
                (1..=64).contains(&s.len())
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            })
    }

    fn parse(query: &str) -> BpiResult<Self> {
        let mut upcdn = None;
        let mut zone = None;
        let mut probe_version = None;
        for pair in query.split('&') {
            let (key, value) = pair.split_once('=').ok_or_else(invalid_line)?;
            let target = match key {
                "upcdn" => &mut upcdn,
                "zone" => &mut zone,
                "probe_version" => &mut probe_version,
                _ => return Err(invalid_line()),
            };
            if target.replace(value.to_owned()).is_some() {
                return Err(invalid_line());
            }
        }
        let line = Self {
            upcdn: upcdn.ok_or_else(invalid_line)?,
            zone: zone.ok_or_else(invalid_line)?,
            probe_version: probe_version.ok_or_else(invalid_line)?,
        };
        if !line.valid() {
            return Err(invalid_line());
        }
        Ok(line)
    }

    pub(super) fn apply(
        &self,
        request: reqwest::RequestBuilder,
    ) -> BpiResult<reqwest::RequestBuilder> {
        if !self.valid() {
            return Err(invalid_line());
        }
        Ok(request.query(self))
    }
}

fn invalid_line() -> BpiError {
    BpiError::unsupported_response("UPOS 线路参数无效，请重新获取上传线路")
}

pub(super) fn parse_lines(bytes: &bytes::Bytes) -> BpiResult<Vec<UploadLine>> {
    #[derive(Deserialize)]
    struct Probe {
        #[serde(rename = "OK")]
        ok: i32,
        lines: Vec<Line>,
    }
    #[derive(Deserialize)]
    struct Line {
        os: String,
        query: String,
    }

    wire::check_upload(bytes)?;
    let response: Probe = wire::decode(bytes)?;
    if response.ok != 1 {
        return Err(invalid_line());
    }
    let lines: Vec<_> = response
        .lines
        .into_iter()
        .filter(|l| l.os == "upos")
        .map(|l| UploadLine::parse(&l.query))
        .collect::<BpiResult<_>>()?;
    if lines.is_empty() {
        return Err(BpiError::unsupported_response(
            "平台没有返回可用的 UPOS 上传线路",
        ));
    }
    Ok(lines)
}

impl CreativeCenterClient<'_> {
    /// 读取预上传服务提供的 UPOS 线路，不申请上传授权、不发送测试数据或文件内容。
    pub async fn upload_lines(&self) -> BpiResult<Vec<UploadLine>> {
        let req = self.client.get(PREUPLOAD).query(&[("r", "probe")]);
        parse_lines(&wire::send(req).await?)
    }
}
