//! 图文详情和明确的内容跳转。平台返回跳转信息时不会代为请求其他接口。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[serde(try_from = "Body")]
pub enum OpusResponse {
    Article(Box<Article>),
    Redirect(Target),
}

#[derive(Deserialize)]
struct Body {
    item: Option<Box<Article>>,
    fallback: Option<Target>,
}

impl TryFrom<Body> for OpusResponse {
    type Error = &'static str;
    fn try_from(body: Body) -> Result<Self, Self::Error> {
        match (body.item, body.fallback) {
            (Some(v), _) => Ok(Self::Article(v)),
            (None, Some(to)) => Ok(Self::Redirect(to)),
            _ => Err("没有图文或跳转目标"),
        }
    }
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Target {
    pub id: String,
    pub r#type: i64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Article {
    pub id_str: String,
    pub r#type: i64,
    pub basic: Basic,
    pub modules: Vec<Module>,
}

impl Article {
    /// 按正文顺序遍历图文段落中的原图，不包含头像与链接预览。
    pub fn pictures(&self) -> impl Iterator<Item = &Picture> {
        self.modules
            .iter()
            .filter_map(|m| m.module_content.as_ref())
            .flat_map(|content| &content.paragraphs)
            .filter_map(|paragraph| paragraph.pic.as_ref())
            .flat_map(|picture| &picture.pics)
    }
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Basic {
    pub rid_str: String,
    pub comment_type: i64,
    pub comment_id_str: String,
    pub title: Option<String>,
    pub uid: Option<String>,
    pub collection_id: Option<String>,
    pub article_type: Option<i64>,
    pub editable: Option<bool>,
    pub is_only_fans: Option<bool>,
    pub aigc: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Module {
    pub module_type: String,
    pub module_title: Option<Title>,
    pub module_content: Option<Content>,
    pub module_author: Option<Author>,
    pub module_stat: Option<Statistics>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Title {
    pub text: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Content {
    pub paragraphs: Vec<Paragraph>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Paragraph {
    pub para_type: i64,
    pub text: Option<Text>,
    pub pic: Option<Pictures>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Text {
    pub nodes: Vec<Node>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Node {
    pub r#type: String,
    pub word: Option<Word>,
    pub rich: Option<RichText>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Word {
    pub words: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Pictures {
    pub pics: Vec<Picture>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Picture {
    pub url: String,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub size: Option<f64>,
    pub live_url: Option<String>,
    pub comment: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Author {
    pub mid: u64,
    pub name: Option<String>,
    pub face: Option<String>,
    pub following: Option<bool>,
    pub pub_time: Option<String>,
    pub pub_ts: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct RichText {
    pub text: String,
    pub jump_url: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Statistics {
    pub coin: Option<Counter>,
    pub comment: Option<Counter>,
    pub favorite: Option<Counter>,
    pub forward: Option<Counter>,
    pub like: Option<Counter>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Counter {
    pub count: u64,
    pub status: Option<bool>,
    pub disabled: Option<bool>,
    pub hidden: Option<bool>,
}
