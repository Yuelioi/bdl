//! 消息设置及消息流。查看提及、点赞和系统通知可能改变已读状态，须显式授权。

use serde::Deserialize;

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Preferences {
    pub set_at: i64,
    pub set_comment: i64,
    pub set_like: i64,
    pub set_new_follow: i64,
    pub recv_reply: i64,
    pub receive_unfollow_msg: i64,
    pub is_group_fold: Option<i64>,
    pub set_recv_like: Option<i64>,
    pub set_recv_reply: Option<i64>,
    pub ai_intercept: Option<i64>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Mentions {
    pub cursor: Cursor,
    pub items: Option<Vec<Mention>>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Cursor {
    pub id: u64,
    pub time: i64,
    pub is_end: bool,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Mention {
    pub id: u64,
    pub at_time: i64,
    pub user: Option<Sender>,
    pub item: Option<Subject>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Sender {
    pub mid: u64,
    pub nickname: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Subject {
    pub r#type: String,
    pub title: Option<String>,
    pub uri: Option<String>,
    pub content: Option<String>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Likes {
    pub latest: LikePage,
    pub total: Option<LikePage>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct LikePage {
    pub items: Option<Vec<Like>>,
    pub cursor: Option<Cursor>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Like {
    pub id: u64,
    pub like_time: i64,
    pub counts: Option<u64>,
    pub users: Option<Vec<Sender>>,
    pub item: Option<Subject>,
}

#[derive(Deserialize)]
#[non_exhaustive]
pub struct Notice {
    pub id: u64,
    pub title: String,
    pub content: String,
    pub time_at: Option<i64>,
}
