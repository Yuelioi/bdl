//! 话题搜索、详情及话题页动态卡片。

use serde::Deserialize;

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct TopicSearch {
    pub topic_items: Option<Vec<Topic>>,
    pub page_info: Page,
    pub has_create_jurisdiction: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Page {
    pub has_more: bool,
    pub offset: u64,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Topic {
    pub id: u64,
    pub name: String,
    pub description: Option<String>,
    pub discuss: Option<u64>,
    pub view: Option<u64>,
    pub dynamics: Option<u64>,
    pub fav: Option<u64>,
    pub ctime: Option<i64>,
    pub share_url: Option<String>,
    pub jump_url: Option<String>,
    pub share_pic: Option<String>,
    pub stat_desc: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct TopicDetail {
    pub top_details: TopDetails,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct TopDetails {
    pub topic_item: Topic,
    pub topic_creator: Option<Creator>,
    pub has_create_jurisdiction: Option<bool>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Creator {
    pub uid: u64,
    pub name: String,
    pub face: String,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Cards {
    pub topic_card_list: CardList,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct CardList {
    pub has_more: bool,
    pub offset: String,
    pub items: Option<Vec<Card>>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Card {
    pub topic_type: String,
    pub dynamic_card_item: Option<DynamicCard>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct DynamicCard {
    pub id_str: String,
    pub r#type: String,
    pub visible: Option<bool>,
    pub topic_id: Option<u64>,
    pub modules: Option<Modules>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Modules {
    pub module_author: Option<Author>,
    pub module_dynamic: Option<Body>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Author {
    pub mid: Option<u64>,
    pub name: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Body {
    pub major: Option<Major>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Major {
    pub draw: Option<Drawing>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Drawing {
    pub id: u64,
    pub items: Vec<Picture>,
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Picture {
    pub src: String,
    pub width: u64,
    pub height: u64,
}

/// 当前页可见的图片动态及其作者，不包括视频封面、转发或隐藏卡片。
pub struct GalleryEntry<'a> {
    pub dynamic_id: &'a str,
    pub mid: u64,
    pub name: &'a str,
    pub draw: &'a Drawing,
}

impl CardList {
    /// 保留平台的返回顺序，游标仍然属于原话题页。没有图片时也可能还有下一页。
    pub fn gallery(&self) -> impl Iterator<Item = GalleryEntry<'_>> {
        self.items.iter().flatten().filter_map(|row| {
            let c = row.dynamic_card_item.as_ref()?;
            if c.r#type != "DYNAMIC_TYPE_DRAW" || c.visible != Some(true) || c.id_str.is_empty() {
                return None;
            }
            let m = c.modules.as_ref()?;
            let author = m.module_author.as_ref()?;
            let draw = m.module_dynamic.as_ref()?.major.as_ref()?.draw.as_ref()?;
            if draw.id == 0 || draw.items.is_empty() {
                return None;
            }
            Some(GalleryEntry {
                dynamic_id: &c.id_str,
                mid: author.mid.filter(|m| *m != 0)?,
                name: author.name.as_deref()?,
                draw,
            })
        })
    }
}

#[derive(Deserialize, Debug, Clone)]
#[non_exhaustive]
pub struct Recommendations {
    pub topic_items: Vec<Topic>,
}
