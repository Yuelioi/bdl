//! 笔记图片上传回执。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Image {
    pub location: String,
    pub image_url: Option<String>,
}
