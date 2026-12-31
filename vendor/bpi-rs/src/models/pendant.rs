use serde::{Deserialize, Serialize};

/// 头像框信息
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Pendant {
    /// 头像框id
    pub pid: i64,
    /// 头像框名称
    pub name: String,
    /// 头像框图片url
    pub image: String,
    /// 过期时间。动态转发有时将非负整数编码为十进制字符串。
    #[serde(deserialize_with = "super::serde_utils::deserialize_u64_from_string_or_number")]
    pub expire: u64,
    /// 头像框图片url
    pub image_enhance: Option<String>,
    /// 头像框图片逐帧序列url
    pub image_enhance_frame: Option<String>,
    /// 新版头像框id
    #[serde(
        default,
        deserialize_with = "super::serde_utils::optional_u64_from_string_or_number"
    )]
    pub n_pid: Option<u64>,
}
