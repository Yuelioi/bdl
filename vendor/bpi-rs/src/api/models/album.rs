//! 相簿照片、作品和作者。返回 404 的旧地址保留为历史协议，当前空间相册见 user::ALBUM。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Album {
    pub items: Vec<Post>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Post {
    pub doc_id: u64,
    pub poster_uid: u64,
    pub dyn_id: Option<String>,
    pub title: String,
    pub description: String,
    pub ctime: i64,
    pub count: u64,
    pub like: u64,
    pub view: u64,
    pub pictures: Vec<Picture>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Picture {
    pub img_src: String,
    pub img_height: u64,
    pub img_width: u64,
    pub img_size: Option<f64>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Detail {
    pub item: Post,
    pub user: Creator,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Creator {
    pub uid: u64,
    pub name: Option<String>,
    pub head_url: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Feed {
    pub items: Vec<Detail>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Suggestions {
    pub items: Vec<Creator>,
}
