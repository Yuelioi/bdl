use super::BpiClient;
#[cfg(feature = "activity")]
use crate::activity::ActivityClient;
#[cfg(feature = "article")]
use crate::article::ArticleClient;
#[cfg(feature = "audio")]
use crate::audio::AudioClient;
#[cfg(feature = "bangumi")]
use crate::bangumi::BangumiClient;
#[cfg(feature = "cheese")]
use crate::cheese::CheeseClient;
#[cfg(feature = "clientinfo")]
use crate::clientinfo::ClientInfoClient;
#[cfg(feature = "comment")]
use crate::comment::CommentClient;
#[cfg(feature = "creativecenter")]
use crate::creativecenter::CreativeCenterClient;
#[cfg(feature = "danmaku")]
use crate::danmaku::DanmakuClient;
#[cfg(feature = "dynamic")]
use crate::dynamic::DynamicClient;
#[cfg(feature = "electric")]
use crate::electric::ElectricClient;
#[cfg(feature = "fav")]
use crate::fav::FavClient;
#[cfg(feature = "historytoview")]
use crate::historytoview::HistoryToViewClient;
#[cfg(feature = "live")]
use crate::live::LiveClient;
#[cfg(feature = "login")]
use crate::login::LoginClient;
#[cfg(feature = "manga")]
use crate::manga::MangaClient;
#[cfg(feature = "message")]
use crate::message::MessageClient;
#[cfg(feature = "misc")]
use crate::misc::MiscClient;
#[cfg(feature = "note")]
use crate::note::NoteClient;
#[cfg(feature = "opus")]
use crate::opus::OpusClient;
#[cfg(feature = "search")]
use crate::search::SearchClient;

#[cfg(feature = "user")]
use crate::user::UserClient;
#[cfg(feature = "video")]
use crate::video::VideoClient;
#[cfg(feature = "video_ranking")]
use crate::video_ranking::VideoRankingClient;
#[cfg(feature = "vip")]
use crate::vip::VipClient;
#[cfg(feature = "wallet")]
use crate::wallet::WalletClient;
#[cfg(feature = "web_widget")]
use crate::web_widget::WebWidgetClient;

impl BpiClient {
    /// 创建 activity 领域客户端。
    #[cfg(feature = "activity")]
    pub fn activity(&self) -> ActivityClient<'_> {
        ActivityClient::new(self)
    }

    /// 创建 article 领域客户端。
    #[cfg(feature = "article")]
    pub fn article(&self) -> ArticleClient<'_> {
        ArticleClient::new(self)
    }

    /// 创建 audio 领域客户端。
    #[cfg(feature = "audio")]
    pub fn audio(&self) -> AudioClient<'_> {
        AudioClient::new(self)
    }

    /// 创建 bangumi 领域客户端。
    #[cfg(feature = "bangumi")]
    pub fn bangumi(&self) -> BangumiClient<'_> {
        BangumiClient::new(self)
    }

    /// 创建 cheese 课程领域客户端。
    #[cfg(feature = "cheese")]
    pub fn cheese(&self) -> CheeseClient<'_> {
        CheeseClient::new(self)
    }

    /// 创建 client info 领域客户端。
    #[cfg(feature = "clientinfo")]
    pub fn clientinfo(&self) -> ClientInfoClient<'_> {
        ClientInfoClient::new(self)
    }

    /// 创建 comment 领域客户端。
    #[cfg(feature = "comment")]
    pub fn comment(&self) -> CommentClient<'_> {
        CommentClient::new(self)
    }

    /// 创建 creative center 领域客户端。
    #[cfg(feature = "creativecenter")]
    pub fn creativecenter(&self) -> CreativeCenterClient<'_> {
        CreativeCenterClient::new(self)
    }

    /// 创建 danmaku 领域客户端。
    #[cfg(feature = "danmaku")]
    pub fn danmaku(&self) -> DanmakuClient<'_> {
        DanmakuClient::new(self)
    }

    /// 创建 dynamic 领域客户端。
    #[cfg(feature = "dynamic")]
    pub fn dynamic(&self) -> DynamicClient<'_> {
        DynamicClient::new(self)
    }

    /// 创建 electric charging 领域客户端。
    #[cfg(feature = "electric")]
    pub fn electric(&self) -> ElectricClient<'_> {
        ElectricClient::new(self)
    }

    /// 创建 favorite 领域客户端。
    #[cfg(feature = "fav")]
    pub fn fav(&self) -> FavClient<'_> {
        FavClient::new(self)
    }

    /// 创建 history and to-view 领域客户端。
    #[cfg(feature = "historytoview")]
    pub fn historytoview(&self) -> HistoryToViewClient<'_> {
        HistoryToViewClient::new(self)
    }

    /// 创建 login 领域客户端。
    #[cfg(feature = "login")]
    pub fn login(&self) -> LoginClient<'_> {
        LoginClient::new(self)
    }

    /// 创建 live 领域客户端。
    #[cfg(feature = "live")]
    pub fn live(&self) -> LiveClient<'_> {
        LiveClient::new(self)
    }

    /// 创建 manga 领域客户端。
    #[cfg(feature = "manga")]
    pub fn manga(&self) -> MangaClient<'_> {
        MangaClient::new(self)
    }

    /// 创建 misc 领域客户端。
    #[cfg(feature = "misc")]
    pub fn misc(&self) -> MiscClient<'_> {
        MiscClient::new(self)
    }

    /// 创建 message 领域客户端。
    #[cfg(feature = "message")]
    pub fn message(&self) -> MessageClient<'_> {
        MessageClient::new(self)
    }

    /// 创建 note 领域客户端。
    #[cfg(feature = "note")]
    pub fn note(&self) -> NoteClient<'_> {
        NoteClient::new(self)
    }

    /// 创建 opus 领域客户端。
    #[cfg(feature = "opus")]
    pub fn opus(&self) -> OpusClient<'_> {
        OpusClient::new(self)
    }

    /// 创建 search 领域客户端。
    #[cfg(feature = "search")]
    pub fn search(&self) -> SearchClient<'_> {
        SearchClient::new(self)
    }

    /// 创建 video 领域客户端。
    #[cfg(feature = "video")]
    pub fn video(&self) -> VideoClient<'_> {
        VideoClient::new(self)
    }

    /// 创建 video ranking 领域客户端。
    #[cfg(feature = "video_ranking")]
    pub fn video_ranking(&self) -> VideoRankingClient<'_> {
        VideoRankingClient::new(self)
    }

    /// 创建 VIP 领域客户端。
    #[cfg(feature = "vip")]
    pub fn vip(&self) -> VipClient<'_> {
        VipClient::new(self)
    }

    /// 创建 wallet 领域客户端。
    #[cfg(feature = "wallet")]
    pub fn wallet(&self) -> WalletClient<'_> {
        WalletClient::new(self)
    }

    /// 创建 user 领域客户端。
    #[cfg(feature = "user")]
    pub fn user(&self) -> UserClient<'_> {
        UserClient::new(self)
    }

    /// 创建 web widget 领域客户端。
    #[cfg(feature = "web_widget")]
    pub fn web_widget(&self) -> WebWidgetClient<'_> {
        WebWidgetClient::new(self)
    }
}
