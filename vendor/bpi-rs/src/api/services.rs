//! 领域封装。调用前校验 ID、页码、投票选项和状态，写入不会自动重试。
use super::{
    BpiClient, BpiResult, Risk, Value, invalid, models,
    typed::{
        Acknowledged, Operation, Read, TypedCall, TypedEndpoint, black_room, game, show, vote,
        watchroom,
    },
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroU64};

mod experience;
mod topic;
pub use experience::{ExperienceCoverage, ExperienceReason, ExperienceSummary, ExperienceTotals};
pub use topic::{Topic, TopicOrder};

#[derive(Clone, Copy, Debug)]
pub struct Page {
    number: NonZeroU32,
    size: NonZeroU32,
}
impl Page {
    pub fn new(number: u32, size: u32) -> BpiResult<Self> {
        Ok(Self {
            number: NonZeroU32::new(number).ok_or_else(|| invalid("页码从 1 开始"))?,
            size: NonZeroU32::new(size).ok_or_else(|| invalid("每页数量必须大于零"))?,
        })
    }
}
#[derive(Clone, Copy, Debug)]
pub enum GameRank {
    Popular = 1,
    Rating = 2,
    Upcoming = 5,
    New = 6,
    Platform = 7,
    Desktop = 11,
}
pub struct Game<'a> {
    client: &'a BpiClient,
    id: NonZeroU64,
}
impl BpiClient {
    pub fn game(&self, id: u64) -> BpiResult<Game<'_>> {
        Ok(Game {
            client: self,
            id: positive(id)?,
        })
    }
    pub async fn game_rank(&self, rank: GameRank, page: Page) -> BpiResult<models::game::Ranking> {
        self.typed(game::RANK)
            .query(
                &json!({"ranking_type":rank as u8,"page_num":page.number,"page_size":page.size}),
            )?
            .read()
            .await
    }
    pub async fn game_tests(&self, page: Page) -> BpiResult<Vec<models::game::RankedGame>> {
        self.typed(game::START_TEST)
            .query(&json!({"x-fix-page-num":1,"page_num":page.number,"page_size":page.size}))?
            .read()
            .await
    }
    pub fn jury(&self) -> Jury<'_> {
        Jury(self)
    }
    pub fn votes(&self) -> Votes<'_> {
        Votes(self)
    }
    pub fn watch_room(&self, id: u64) -> BpiResult<WatchRoom<'_>> {
        Ok(WatchRoom {
            client: self,
            id: positive(id)?,
        })
    }
    /// 主动匹配一起看房间，会改变本账号所在房间。
    pub async fn match_watch_room(
        &self,
        season: u64,
        season_type: NonZeroU32,
    ) -> BpiResult<RoomReceipt> {
        self.typed(watchroom::MATCH)
            .body(&json!({
                "season_id": positive(season)?,
                "season_type": season_type,
                "platform":"web"
            }))?
            .execute(Risk::Action)
            .await
    }
    /// 创建房间。公开房间可能被其他用户发现。
    pub async fn create_watch_room(
        &self,
        season: u64,
        episode: u64,
        public: bool,
    ) -> BpiResult<RoomReceipt> {
        self.typed(watchroom::CREATE)
            .body(&json!({
                "season_id": positive(season)?,
                "episode_id":positive(episode)?,
                "is_open":u8::from(public),
                "platform":"web"
            }))?
            .execute(Risk::Action)
            .await
    }
    /// 展出资料，含场次与票档。访问不创建订单。
    pub async fn show_project(&self, project_id: u64) -> BpiResult<models::show::Project> {
        self.typed(show::GET)
            .query(&json!({"id":positive(project_id)?,"project_id":project_id,"version":134}))?
            .read()
            .await
    }
}
fn positive(id: u64) -> BpiResult<NonZeroU64> {
    NonZeroU64::new(id).ok_or_else(|| invalid("编号必须大于零"))
}
fn text(s: &str) -> BpiResult<&str> {
    if s.trim().is_empty() {
        return Err(invalid("内容不能为空"));
    }
    Ok(s)
}
impl Game<'_> {
    async fn fetch<T>(&self, ep: TypedEndpoint<T, Read>) -> BpiResult<T> {
        self.client
            .typed(ep)
            .query(&[("game_base_id", self.id)])?
            .read()
            .await
    }
    pub async fn info(&self) -> BpiResult<models::game::GameInfo> {
        self.fetch(game::INFO).await
    }
    pub async fn account(&self) -> BpiResult<models::game::OfficialAccount> {
        self.fetch(game::UP).await
    }
    pub async fn detail(&self) -> BpiResult<models::game::GameDetail> {
        self.fetch(game::DETAIL).await
    }
    pub async fn wiki(&self) -> BpiResult<models::game::Wiki> {
        self.fetch(game::WIKI).await
    }
    pub async fn videos(&self) -> BpiResult<models::game::GameVideos> {
        self.fetch(game::VIDEOS).await
    }
    /// 直接从游戏详情读取评分和评论数。已取得详情时可调用 GameInfo::score。
    pub async fn score(&self) -> BpiResult<models::game::Score> {
        Ok(self.info().await?.score())
    }
    pub async fn comments(&self) -> BpiResult<Vec<models::game::GameComment>> {
        self.fetch(game::COMMENT).await
    }
}

#[cfg(feature = "user")]
fn album_query(mid: crate::ids::Mid, page: Page) -> Value {
    json!({"uid":mid,"page_num":page.number.get()-1,"page_size":page.size,"biz":"all"})
}

#[cfg(feature = "user")]
impl crate::user::UserClient<'_> {
    /// 查看公开相簿，页码从 1 开始。底层 doc_list 使用从 0 开始的页码。
    /// 条目包含原图地址及像素尺寸。
    pub async fn album(&self, mid: crate::ids::Mid, page: Page) -> BpiResult<models::album::Album> {
        self.client
            .typed(super::typed::user::ALBUM)
            .params(&album_query(mid, page))?
            .read()
            .await
    }

    /// 按发布时间读取指定用户的专栏。请求由当前会话自动完成 WBI 签名。
    pub async fn articles(
        &self,
        mid: crate::ids::Mid,
        page: Page,
    ) -> BpiResult<models::user::Articles> {
        self.client.typed(super::typed::user::ARTICLE)
            .params(&json!({"mid":mid,"pn":page.number,"ps":page.size,"sort":"publish_time","web_location":"444.8"}))?.read().await
    }
}

#[cfg(feature = "dynamic")]
impl crate::dynamic::DynamicClient<'_> {
    /// 查看公开空间动态。首页用 None，后续页传上次的 offset。
    pub async fn space_feed(
        &self,
        mid: crate::ids::Mid,
        offset: Option<&str>,
    ) -> BpiResult<crate::dynamic::all::DynamicAllData> {
        self.client.typed(super::typed::user::DYNAMIC_NEW)
            .params(&json!({"host_mid":mid,"offset":offset.unwrap_or_default(),"timezone_offset":-480,"features":"itemOpusStyle"}))?.read().await
    }
}

pub struct Jury<'a>(&'a BpiClient);
#[derive(Clone, Copy, Debug)]
pub enum Decision {
    Suitable = 1,
    Average = 2,
    Unsuitable = 3,
    Unsure = 4,
    Positive = 11,
    Neutral = 12,
    Negative = 13,
    Undecided = 14,
}
impl Jury<'_> {
    pub async fn blocked(
        &self,
        source: u32,
        reason: u32,
        page: NonZeroU32,
    ) -> BpiResult<Vec<models::black_room::BlockRecord>> {
        self.0
            .typed(black_room::INFO)
            .query(&json!({"btype":source,"otype":reason,"pn":page}))?
            .read()
            .await
    }
    pub async fn blocked_detail(&self, id: u64) -> BpiResult<models::black_room::BlockRecord> {
        self.0
            .typed(black_room::DETAIL)
            .query(&[("id", positive(id)?)])?
            .read()
            .await
    }
    pub async fn cases(&self, page: Page) -> BpiResult<models::black_room::CaseList> {
        self.0
            .typed(black_room::JURY_CASE_LIST)
            .query(&[("pn", page.number), ("ps", page.size)])?
            .read()
            .await
    }
    pub async fn detail(&self, id: &str) -> BpiResult<models::black_room::Case> {
        self.0
            .typed(black_room::JURY_DETAIL)
            .query(&[("case_id", text(id)?)])?
            .read()
            .await
    }
    pub async fn opinions(
        &self,
        id: &str,
        page: Page,
    ) -> BpiResult<models::black_room::OpinionPage> {
        self.0
            .typed(black_room::JURY_OPINION)
            .query(&json!({"case_id":text(id)?,"pn":page.number,"ps":page.size}))?
            .read()
            .await
    }
    /// 领取下一个案件会改变任务分配。
    pub async fn claim_case(&self) -> BpiResult<Option<models::black_room::CaseAssignment>> {
        self.0
            .typed(black_room::JURY_NEXT_CASE)
            .execute(Risk::Action)
            .await
    }
    pub async fn submit(
        &self,
        id: &str,
        decision: Decision,
        reason: &str,
        insider: bool,
        anonymous: bool,
    ) -> BpiResult<Acknowledged> {
        self.0
            .typed(black_room::JURY_VOTE)
            .body(&json!({
                "case_id":text(id)?,
                "vote":decision as u8,
                "content":reason,
                "insiders":u8::from(insider),
                "anonymous":u8::from(anonymous)
            }))?
            .execute(Risk::Action)
            .await
    }
}

pub struct Votes<'a>(&'a BpiClient);
#[derive(Debug, Deserialize)]
pub struct VoteReceipt {
    pub vote_id: NonZeroU64,
}
#[derive(Debug, Clone)]
pub struct Choice<'a> {
    pub label: &'a str,
    pub image: Option<&'a str>,
}
#[derive(Debug, Clone)]
pub struct Poll<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub duration_seconds: NonZeroU32,
    pub choices: &'a [Choice<'a>],
    pub max_choices: NonZeroU32,
}
impl Poll<'_> {
    fn fields(&self) -> BpiResult<BTreeMap<String, String>> {
        if self.choices.len() < 2
            || usize::try_from(self.max_choices.get()).map_err(|_| invalid("选择项数越界"))?
                > self.choices.len()
        {
            return Err(invalid("至少两个选项，最多可选数不能超过总数"));
        }
        let images = self.choices[0].image.is_some();
        let mut fields = BTreeMap::from([
            ("info[title]".to_owned(), text(self.title)?.to_owned()),
            ("info[desc]".to_owned(), self.description.to_owned()),
            ("info[type]".to_owned(), u8::from(images).to_string()),
            (
                "info[duration]".to_owned(),
                self.duration_seconds.to_string(),
            ),
            ("info[choice_cnt]".to_owned(), self.max_choices.to_string()),
        ]);
        for (i, c) in self.choices.iter().enumerate() {
            if c.image.is_some() != images {
                return Err(invalid("图片投票的每个选项都需要图片"));
            }
            fields.insert(
                format!("info[options][{i}][desc]"),
                text(c.label)?.to_owned(),
            );
            if let Some(img) = c.image {
                fields.insert(
                    format!("info[options][{i}][img_url]"),
                    text(img)?.to_owned(),
                );
            }
        }
        Ok(fields)
    }
}
impl Votes<'_> {
    pub async fn info(&self, id: u64) -> BpiResult<models::vote::Vote> {
        self.0
            .typed(vote::VOTE_INFO)
            .query(&[("vote_id", positive(id)?)])?
            .read()
            .await
    }
    pub async fn create(&self, poll: &Poll<'_>) -> BpiResult<VoteReceipt> {
        self.0
            .typed(vote::CREATE)
            .body(&poll.fields()?)?
            .execute(Risk::Action)
            .await
    }
    pub async fn update(&self, id: u64, poll: &Poll<'_>) -> BpiResult<Acknowledged> {
        let mut fields = poll.fields()?;
        fields.insert("info[vote_id]".to_owned(), positive(id)?.to_string());
        self.0
            .typed(vote::UPDATE)
            .body(&fields)?
            .execute(Risk::Action)
            .await
    }
}

#[derive(Debug, Deserialize)]
pub struct RoomReceipt {
    pub room_id: NonZeroU64,
}
#[derive(Debug, Clone, Copy)]
pub enum Playback {
    Paused = 0,
    Playing = 1,
    Ended = 2,
}
pub struct WatchRoom<'a> {
    client: &'a BpiClient,
    id: NonZeroU64,
}
impl WatchRoom<'_> {
    pub async fn info(&self) -> BpiResult<models::watchroom::RoomInfo> {
        self.client
            .typed(watchroom::INFO)
            .query(&json!({"room_id":self.id,"platform":"web"}))?
            .read()
            .await
    }
    pub async fn season(&self, season: u64, episode: u64) -> BpiResult<models::watchroom::Season> {
        self.client
            .typed(watchroom::SEASON)
            .query(&json!({
                "room_id":self.id,
                "platform":"web",
                "season_id":positive(season)?,
                "ep_id":positive(episode)?
            }))?
            .read()
            .await
    }
    fn action<T>(
        &self,
        ep: TypedEndpoint<T, Operation>,
        mut data: Value,
    ) -> BpiResult<TypedCall<'_, T, Operation>> {
        data["room_id"] = json!(self.id);
        data["platform"] = json!("web");
        self.client.typed(ep).body(&data)
    }
    pub async fn join(&self, token: &str) -> BpiResult<Acknowledged> {
        self.action(watchroom::JOIN, json!({"token":token}))?
            .execute(Risk::Action)
            .await
    }
    pub async fn set_public(&self, public: bool) -> BpiResult<Acknowledged> {
        self.action(watchroom::OPEN, json!({"is_open":u8::from(public)}))?
            .execute(Risk::Action)
            .await
    }
    pub async fn progress(&self, state: Playback, seconds: u64) -> BpiResult<Acknowledged> {
        self.action(
            watchroom::PROGRESS,
            json!({"status":state as u8,"progress":seconds}),
        )?
        .execute(Risk::Action)
        .await
    }
    pub async fn remove_member(&self, mid: u64) -> BpiResult<Acknowledged> {
        self.action(watchroom::KICKOUT, json!({"mid":positive(mid)?}))?
            .execute(Risk::Action)
            .await
    }
    pub async fn set_episode(&self, season: u64, episode: u64) -> BpiResult<Acknowledged> {
        self.action(
            watchroom::SET_SEASON,
            json!({"season_id":positive(season)?,"episode_id":positive(episode)?}),
        )?
        .execute(Risk::Action)
        .await
    }
    /// 发送文本，传入本次请求独有的毫秒时间戳。不会自动重试。
    pub async fn send_text(
        &self,
        timestamp_ms: NonZeroU64,
        message: &str,
    ) -> BpiResult<Acknowledged> {
        self.send(
            &timestamp_ms.to_string(),
            0,
            &json!({"text":text(message)?}).to_string(),
        )
        .await
    }
    /// 自定义消息需按内容类型传入序列化后的 content。
    pub async fn send(
        &self,
        request_id: &str,
        content_type: u32,
        content: &str,
    ) -> BpiResult<Acknowledged> {
        self.action(
            watchroom::SEND,
            json!({
                "req_id":text(request_id)?,
                "content_type":content_type,
                "content":text(content)?
            }),
        )?
        .execute(Risk::Action)
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "user")]
    #[test]
    fn public_album_converts_only_its_own_page_index() -> BpiResult<()> {
        let mid = crate::ids::Mid::new(7)?;
        assert_eq!(
            album_query(mid, Page::new(1, 5)?),
            json!({"uid":7,"page_num":0,"page_size":5,"biz":"all"})
        );
        assert_eq!(album_query(mid, Page::new(3, 5)?)["page_num"], 2);
        Ok(())
    }

    #[test]
    fn invalid_service_arguments_fail_before_building_requests() -> BpiResult<()> {
        let cli = BpiClient::new()?;
        assert!(cli.game(0).is_err());
        assert!(cli.watch_room(0).is_err());
        assert!(Page::new(0, 10).is_err());
        assert!(Page::new(1, 0).is_err());
        let room = cli.watch_room(u64::MAX)?;
        let action = room.action(
            watchroom::PROGRESS,
            json!({"status": Playback::Paused as u8,"progress":0}),
        )?;
        assert_eq!(action.request.body["room_id"], u64::MAX);
        assert_eq!(action.request.body["status"], 0);
        assert_eq!(action.request.body["platform"], "web");
        assert!(action.request.guard(Risk::Action).is_err());
        Ok(())
    }

    #[test]
    fn poll_validates_options_and_encodes_indexed_fields() -> BpiResult<()> {
        let left = Choice {
            label: "左",
            image: None,
        };
        let right = Choice {
            label: "右",
            image: None,
        };
        let pic = Choice {
            label: "上",
            image: Some("https://example.com/1.png"),
        };
        let choices = [left.clone(), right];
        let mut poll = Poll {
            title: "方向",
            description: "",
            duration_seconds: NonZeroU32::MIN,
            choices: &choices,
            max_choices: NonZeroU32::MIN,
        };
        let fields = poll.fields()?;
        assert_eq!(fields["info[type]"], "0");
        assert_eq!(fields["info[options][1][desc]"], "右");
        let mixed = [left, pic.clone()];
        poll.choices = &mixed;
        assert!(poll.fields().is_err());
        let images = [
            pic,
            Choice {
                label: "下",
                image: Some("https://example.com/2.png"),
            },
        ];
        poll.choices = &images;
        let fields = poll.fields()?;
        assert_eq!(fields["info[type]"], "1");
        assert_eq!(
            fields["info[options][1][img_url]"],
            "https://example.com/2.png"
        );
        poll.max_choices = NonZeroU32::new(3).unwrap();
        assert!(poll.fields().is_err());
        poll.max_choices = NonZeroU32::MIN;
        poll.choices = &[];
        assert!(poll.fields().is_err());
        Ok(())
    }
}
