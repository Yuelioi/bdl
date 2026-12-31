//! 同一处声明常量、权限及运行时解码器。保留按功能裁剪的领域类型。
use super::{
    Acknowledged, Endpoint, Operation, PhantomData, Read, ResponseModel, TypedEndpoint,
    acknowledge, optional, required,
};

// 通用 JSON 解码器使用入口自己的业务码规则。完整路径指定的专用解码器直接处理原始字节。
macro_rules! decoder {
    ($ep:path, $json:ident) => {
        |bytes| $json($ep.receipt(), bytes)
    };
    ($ep:path, $specific:path) => {
        $specific
    };
}

macro_rules! bindings {
    ($($group:ident { $($(#[$attr:meta])* $name:ident : $access:ident $ty:ty => $decoder:ident $(::$part:ident)*;)* })*) => {
        $(pub mod $group {
            #[allow(unused_imports)]
            use super::*;

            $($(#[$attr])*
            #[doc = concat!("对应 [crate::api::", stringify!($group), "::", stringify!($name), "]。")]
            pub const $name: TypedEndpoint<$ty, $access> = TypedEndpoint {
                endpoint: crate::api::$group::$name,
                decode: decoder!(crate::api::$group::$name, $decoder $(::$part)*),
                access: PhantomData,
            };)*
        })*

        impl Endpoint {
            /// 获取本构建启用的响应模型。关闭对应领域功能时返回 None。
            pub fn response_model(self) -> Option<ResponseModel> {
                match self.name() {
                    $($($(#[$attr])*
                    concat!(stringify!($group), ".", stringify!($name)) => Some(ResponseModel {
                        name: stringify!($ty),
                        validate: |bytes| $group::$name.decode(bytes).map(drop),
                    }),)*)*
                    _ => None,
                }
            }
        }
    };
}

bindings! {
    activity {
        #[cfg(feature = "activity")]
        LIST: Read crate::activity::list::ActivityListData => required;
    }
    album {
        DETAIL: Read crate::api::models::album::Detail => required;
        HOMEPAGE_PAINTER_ALBUMS_LIST: Read crate::api::models::album::Feed => required;
        HOMEPAGE_PHOTOS_ALBUMS_LIST: Read crate::api::models::album::Feed => required;
        HOMEPAGE_RECOMMENDED_PAINTERS: Read crate::api::models::album::Suggestions => required;
        HOMEPAGE_RECOMMENDED_PHOTOS_UPPERS: Read crate::api::models::album::Suggestions => required;
        USER_ALBUMS: Read crate::api::models::album::Album => required;
    }
    app {
        SPLASH_BRAND: Read crate::api::models::app::BrandList => required;
        SPLASH_LIST: Read crate::api::models::app::SplashConfig => required;
    }
    article {
        ADD_FAVORITE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "article")]
        COIN: Operation crate::article::action::CoinResponseData => required;
        DEL_FAVORITE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "article")]
        DETAIL: Read crate::article::view::ArticleViewData => required;
        LIKE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "article")]
        LIST: Read crate::article::articles::ArticlesData => required;
        RANK: Read Vec<crate::api::models::article::Article> => required;
        #[cfg(feature = "article")]
        VIEW: Read crate::article::info::ArticleInfoData => required;
    }
    article_category {
        RECOMMENDS: Read Vec<crate::api::models::article::Article> => required;
    }
    audio {
        AUDIO_INFO_AUDIO_LIST: Read crate::api::models::audio::MusicVideos => required;
        #[cfg(feature = "audio")]
        AUDIO_INFO_DOWNLOAD_URL: Read crate::audio::musicstream_url::AudioStreamUrlWebData => required;
        AUDIO_INFO_HOMEPAGE_RECOMMEND: Read std::collections::BTreeMap<String,Option<Vec<crate::api::models::audio::Banner>>> => required;
        #[cfg(feature = "audio")]
        AUDIO_INFO_INFO: Read crate::audio::info::AudioInfoData => required;
        #[cfg(feature = "audio")]
        AUDIO_INFO_TAG: Read Vec<crate::audio::info::AudioTag> => required;
        AUDIO_INFO_USER: Read crate::api::models::audio::ArtistStats => required;
        AUDIO_OPERATE_COIN: Operation String => required;
        #[cfg(feature = "audio")]
        LIST_INFO_HOT: Read crate::audio::music_list::AudioHotMenuData => required;
        LIST_INFO_INFO: Read crate::api::models::audio::Playlist => required;
        LIST_INFO_SONG_LIST: Read crate::api::models::audio::Songs => required;
        LIST_INFO_TAG: Read Vec<crate::api::models::audio::MenuTag> => required;
        LIST_OPERATE_DEL_FAVORITE: Operation Acknowledged => acknowledge;
        LIST_OPERATE_SET_FAVORITE: Operation Acknowledged => acknowledge;
    }
    audio_uploader {
        COMPILATION_CATEGORIES: Read std::collections::BTreeMap<String,Vec<crate::api::models::audio_uploader::Category>> => required;
        GET_UPINFO: Read Vec<crate::api::models::audio_uploader::Creator> => required;
        GET_VIDEO_BY_TITLE: Read Option<Vec<crate::api::models::audio_uploader::Video>> => optional;
        IMAGE: Operation crate::api::models::audio_uploader::Image => required;
        LRC: Operation crate::api::models::audio_uploader::Lyric => required;
        PREUPLOAD: Operation crate::api::models::audio_uploader::Preupload => crate::api::models::audio_uploader::decode_preupload;
        SUBMIT_COMPILATION: Operation crate::api::models::audio_uploader::AlbumReceipt => required;
        SUBMIT_SINGLE_SONG: Operation crate::api::models::audio_uploader::SongReceipt => required;
        SUBMIT_SONGS: Operation Acknowledged => acknowledge;
    }
    bangumi {
        COLLECTIVE_INFO: Read crate::api::models::bangumi::Season => required;
        COLLECTIVE_INFO_OVERSEA: Read crate::api::models::bangumi::OverseasSeason => required;
        #[cfg(feature = "bangumi")]
        EPISODES_LIST: Read crate::bangumi::info::BangumiSectionResult => required;
        #[cfg(feature = "bangumi")]
        FOLLOW_ADD: Operation crate::bangumi::follow::BangumiFollowResult => required;
        #[cfg(feature = "bangumi")]
        FOLLOW_DEL: Operation crate::bangumi::follow::BangumiFollowResult => required;
        FOLLOW_STATUS: Operation Acknowledged => acknowledge;
        INDEX: Read crate::api::models::bangumi::Index => required;
        LONG_COMMENT: Read crate::api::models::bangumi::Reviews => required;
        #[cfg(feature = "bangumi")]
        META: Read crate::bangumi::info::BangumiInfoResult => required;
        #[cfg(feature = "bangumi")]
        PLAYURL: Read crate::api::models::bangumi::Playback => required;
        RELATE_VIDEO: Read Vec<crate::api::models::bangumi::RelatedVideo> => required;
        SEASON_STATUS: Read crate::api::models::bangumi::SeasonStatus => required;
        SHORT_COMMENT: Read crate::api::models::bangumi::Reviews => required;
        #[cfg(feature = "bangumi")]
        TIMELINE: Read Vec<crate::bangumi::timeline::BangumiTimelineDay> => required;
    }
    black_room {
        DETAIL: Read crate::api::models::black_room::BlockRecord => required;
        INFO: Read Vec<crate::api::models::black_room::BlockRecord> => required;
        JURY_CASE_LIST: Read crate::api::models::black_room::CaseList => required;
        JURY_DETAIL: Read crate::api::models::black_room::Case => required;
        JURY_NEXT_CASE: Operation Option<crate::api::models::black_room::CaseAssignment> => optional;
        JURY_OPINION: Read crate::api::models::black_room::OpinionPage => required;
        JURY_VOTE: Operation Acknowledged => acknowledge;
    }
    channel_series {
        FAV: Operation Acknowledged => acknowledge;
        UNFAV: Operation Acknowledged => acknowledge;
    }
    cheese {
        #[cfg(feature = "cheese")]
        LIST: Read crate::cheese::info::CourseEpList => required;
        #[cfg(feature = "cheese")]
        META: Read crate::cheese::info::CourseInfo => required;
        #[cfg(feature = "cheese")]
        PLAYURL: Read crate::cheese::videostream_url::CourseVideoStreamData => required;
    }
    client {
        LIVE_ZONE: Read crate::api::models::client::LiveZone => required;
        ZONE: Read crate::api::models::client::Zone => required;
    }
    common {
        COMMENT_DEL: Operation Acknowledged => acknowledge;
        #[cfg(feature = "comment")]
        COMMENT_GET: Read crate::comment::list::CommentListData => required;
        COMMENT_HATE: Operation Acknowledged => acknowledge;
        COMMENT_LIKE: Operation Acknowledged => acknowledge;
        COMMENT_PIN: Operation Acknowledged => acknowledge;
        #[cfg(feature = "comment")]
        COMMENT_REPLY_BY_SESSION_ID: Read crate::comment::list::CommentListData => required;
        #[cfg(feature = "comment")]
        COMMENT_REPLY_LAZY_LOADING: Read crate::comment::list::CommentListData => required;
        COMMENT_REPORT: Operation Acknowledged => acknowledge;
        #[cfg(feature = "comment")]
        COMMENT_SEND: Operation crate::comment::action::CommentData => required;
        #[cfg(feature = "comment")]
        COMMENT_SUB_REPLY: Read crate::comment::list::CommentListData => required;
        #[cfg(feature = "dynamic")]
        DYNAMIC_SHARE: Operation Option<crate::dynamic::publish::CreateDynamicData> => optional;
        #[cfg(feature = "fav")]
        FAVORITE_GET_FAVORITE_LIST: Read crate::fav::info::CreatedFolderListData => required;
        #[cfg(feature = "fav")]
        FAVORITE_GET_FAVORITE_LIST_CONTENT: Read crate::fav::list::FavListDetailData => required;
        #[cfg(feature = "fav")]
        FAVORITE_GET_FAVORITE_LIST_OLD: Read crate::fav::info::CreatedFolderListData => required;
        #[cfg(feature = "audio")]
        FAVORITE_OPERATE_FAVORITE: Operation crate::audio::action::PromptData => required;
        NICKNAME_CHECK_NICKNAME: Read Acknowledged => acknowledge;
        #[cfg(feature = "web_widget")]
        ONLINE: Read crate::web_widget::zone_upload::OnlineData => required;
    }
    creative_center {
        ARCHIVE_EDITS: Read Vec<crate::api::models::creative_center::Revision> => required;
        ARCHIVE_PAGES: Read crate::api::models::creative_center::Pages => required;
        COMMENT_MANAGER_FULLLIST: Read crate::api::models::creative_center::Comments => required;
        DANMAKU_MANAGER_POOL: Operation Acknowledged => acknowledge;
        DANMAKU_MANAGER_RECENT: Read crate::api::models::creative_center::DanmakuPage => required;
        DANMAKU_MANAGER_SEARCH: Read crate::api::models::creative_center::DanmakuPage => required;
        DANMAKU_MANAGER_STATE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "creativecenter")]
        DATA_UP_ARTICLE_GRAPH: Read Option<Vec<crate::creativecenter::statistics_data::ArticleTrendItem>> => optional;
        #[cfg(feature = "creativecenter")]
        DATA_UP_ARTICLE_OVERVIEW: Read crate::creativecenter::statistics_data::UpArticleStatData => required;
        DATA_UP_ARTICLE_RANK: Read Option<Vec<crate::api::models::creative_center::ArticleRank>> => optional;
        DATA_UP_ARTICLE_SOURCE: Read crate::api::models::creative_center::ArticleSources => required;
        DATA_UP_FAN_GRAPH: Read crate::api::models::creative_center::Trend => required;
        DATA_UP_FAN_OVERVIEW: Read crate::api::models::creative_center::Fans => required;
        DATA_UP_VIDEO_PLAYANALYSIS: Read crate::api::models::creative_center::Playback => required;
        DATA_UP_VIDEO_SOURCE: Read crate::api::models::creative_center::VideoSources => required;
        DATA_UP_VIDEO_SURVEY: Read std::collections::BTreeMap<String,crate::api::models::creative_center::Survey> => required;
        OVERVIEW_COMPARE: Read crate::api::models::creative_center::Comparison => required;
        OVERVIEW_GRAPH: Read crate::api::models::creative_center::Trend => required;
        OVERVIEW_NUM: Read crate::api::models::creative_center::Overview => required;
        UPLOAD_MANAGER_ARTICLE: Read Option<crate::api::models::creative_center::ArticlePage> => optional;
        UPLOAD_MANAGER_VIDEO: Read crate::api::models::creative_center::ManagedVideos => required;
        #[cfg(feature = "creativecenter")]
        UPLOAD_MANAGER_VIDEO_DRAFT: Read Vec<crate::creativecenter::DraftSummary> => required;
    }
    credential {
        ACTIVE: Operation Acknowledged => acknowledge;
        CHECK_COOKIES: Operation crate::api::models::credential::CookieState => required;
        CONFIRM_REFRESH: Operation Acknowledged => acknowledge;
        GET_REFRESH_CSRF: Operation crate::api::models::credential::RefreshPage => crate::api::models::credential::decode_page;
        REFRESH_COOKIES: Operation crate::api::models::credential::RefreshReceipt => required;
        #[cfg(feature = "misc")]
        SPI: Operation crate::misc::buvid::BuvidData => required;
        #[cfg(feature = "misc")]
        TICKET: Operation crate::misc::sign::bili_ticket::TicketData => required;
        #[cfg(feature = "login")]
        VALID: Operation crate::login::model::LoginNav => required;
    }
    dynamic {
        #[cfg(feature = "dynamic")]
        ATTENTION_LIVE: Read crate::dynamic::content::LiveUsersData => required;
        #[cfg(feature = "dynamic")]
        ATTENTION_NEW_DYNAMIC: Read crate::dynamic::content::DynUpUsersData => required;
        DELETE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "dynamic")]
        DETAIL: Read crate::dynamic::detail::DynamicDetailData => required;
        #[cfg(feature = "dynamic")]
        DYNAMIC_PAGE_INFO: Read crate::dynamic::all::DynamicAllData => required;
        #[cfg(feature = "dynamic")]
        DYNAMIC_PAGE_UPS_INFO: Read crate::dynamic::get_dynamic_detail::RecentUpData => required;
        #[cfg(feature = "dynamic")]
        GET_REPOST: Read crate::dynamic::basic_info::RepostDetailResponseData => required;
        #[cfg(feature = "dynamic")]
        HOT_DYNAMICS: Read crate::dynamic::all::DynamicAllData => required;
        LIKE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "dynamic")]
        LIKES: Read crate::dynamic::basic_info::SpecItemLikesResponseData => required;
        #[cfg(feature = "dynamic")]
        LOTTERY: Read crate::dynamic::detail::DynamicLotteryData => required;
        #[cfg(feature = "dynamic")]
        REACTION: Read crate::dynamic::detail::DynamicReactionData => required;
        #[cfg(feature = "dynamic")]
        REPOST: Operation crate::dynamic::publish::CreateDynamicData => required;
        RM_TOP: Operation Acknowledged => acknowledge;
        SCHEDULE_DELETE: Operation Acknowledged => acknowledge;
        SCHEDULE_LIST: Read crate::api::models::dynamic::Drafts => required;
        SCHEDULE_MODIFY: Operation Acknowledged => acknowledge;
        SCHEDULE_PUBLISH_NOW: Operation Acknowledged => acknowledge;
        #[cfg(feature = "dynamic")]
        SEND_INSTANT: Operation crate::dynamic::publish::CreateComplexDynamicData => required;
        #[cfg(feature = "dynamic")]
        SEND_INSTANT_DRAW: Operation crate::dynamic::publish::CreateDynamicData => required;
        #[cfg(feature = "dynamic")]
        SEND_INSTANT_TEXT: Operation crate::dynamic::publish::CreateDynamicData => required;
        SEND_SCHEDULE: Operation crate::api::models::dynamic::DraftReceipt => required;
        SEND_SUB_CHECK: Operation crate::api::models::dynamic::SubmitCheck => required;
        #[cfg(feature = "dynamic")]
        SEND_UPLOAD_IMG: Operation crate::dynamic::publish::UploadPicData => required;
        SET_TOP: Operation Acknowledged => acknowledge;
    }
    emoji {
        ADD: Operation Acknowledged => acknowledge;
        ALL: Read crate::api::models::emoji::Catalog => required;
        DETAIL: Read crate::api::models::emoji::Panel => required;
        LIST: Read crate::api::models::emoji::Panel => required;
    }
    favorite_list {
        #[cfg(feature = "fav")]
        COLLECTED: Read crate::fav::info::CollectedFolderListData => required;
        CONTENT_CLEAN: Operation i32 => required;
        CONTENT_COPY: Operation i32 => required;
        CONTENT_MOVE: Operation i32 => required;
        CONTENT_RM: Operation i32 => required;
        DELETE: Operation i32 => required;
        #[cfg(feature = "fav")]
        INFO: Read crate::fav::info::FavFolderInfo => required;
        LIST_ARTICLES: Read crate::api::models::favorite_list::Articles => required;
        #[cfg(feature = "fav")]
        LIST_CONTENT_ID_LIST: Read Vec<crate::fav::list::FavResourceIdItem> => required;
        LIST_COURSES: Read crate::api::models::favorite_list::Courses => required;
        #[cfg(feature = "note")]
        LIST_NOTES: Read crate::note::list::PrivateNoteListData => required;
        LIST_TOPICS: Read crate::api::models::favorite_list::Topics => required;
        #[cfg(feature = "fav")]
        MODIFY: Operation crate::fav::info::FavFolderInfo => required;
        #[cfg(feature = "fav")]
        NEW: Operation crate::fav::info::FavFolderInfo => required;
    }
    game {
        COMMENT: Read Vec<crate::api::models::game::GameComment> => required;
        DETAIL: Read crate::api::models::game::GameDetail => required;
        INFO: Read crate::api::models::game::GameInfo => required;
        RANK: Read crate::api::models::game::Ranking => required;
        SCORE: Read crate::api::models::game::Score => required;
        START_TEST: Read Vec<crate::api::models::game::RankedGame> => required;
        UP: Read crate::api::models::game::OfficialAccount => required;
        VIDEOS: Read crate::api::models::game::GameVideos => required;
        WIKI: Read crate::api::models::game::Wiki => required;
    }
    garb {
        COMMON_LIST: Read crate::api::models::garb::Shelf => required;
        COMMON_SEARCH: Read crate::api::models::garb::Search => required;
        DLC_BASIC: Read crate::api::models::garb::Collection => required;
        DLC_DETAIL: Read crate::api::models::garb::LotteryDetail => required;
        DLC_LIST: Read crate::api::models::garb::Collections => required;
        GARB_DETAIL: Read crate::api::models::garb::Garb => required;
    }
    homepage {
        LINKS: Read std::collections::BTreeMap<String,Option<Vec<crate::api::models::audio::Banner>>> => required;
        LIST_FOLDER: Read Vec<crate::api::models::homepage::FolderGroup> => required;
        LIST_RESOURCE: Read Vec<crate::api::models::homepage::Resource> => required;
        #[cfg(feature = "web_widget")]
        TOP_PHOTO: Read crate::web_widget::header::HeaderData => required;
        #[cfg(feature = "video")]
        VIDEOS: Read crate::video::recommend::RcmdFeedResponseData => required;
    }
    hot {
        BUZZWORDS: Read crate::api::models::hot::Buzzwords => required;
    }
    interactive_video {
        #[cfg(feature = "video")]
        EDGE_INFO: Read crate::video::interact_video::InteractiveVideoInfoResponseData => required;
        MARK_SCORE: Operation Acknowledged => acknowledge;
        SAVESTORY: Operation Acknowledged => acknowledge;
        #[cfg(feature = "creativecenter")]
        VIDEOLIST: Read crate::creativecenter::EditableArchive => required;
    }
    live {
        ADD_BLOCK: Operation Acknowledged => acknowledge;
        #[cfg(feature = "live")]
        AREA_INFO: Read Vec<crate::live::live_area::LiveParentArea> => required;
        BAG_LIST: Read crate::api::models::live::Bag => required;
        #[cfg(feature = "live")]
        BLACK_LIST: Read crate::live::silent_user_manage::SilentUserListData => required;
        CREATE_RESERVE: Operation crate::api::models::live::Reserve => required;
        DAHANGHAI: Read crate::api::models::live::GuardRanking => required;
        #[cfg(feature = "live")]
        DANMU_INFO: Read crate::live::danmaku::LiveDanmuInfoData => required;
        DEL_BLOCK: Operation Acknowledged => acknowledge;
        #[cfg(feature = "live")]
        EMOTICONS: Read crate::live::emoticons::EmoticonData => required;
        FANS_MEDAL_RANK: Read crate::api::models::live::MedalRanking => required;
        FAN_MODEL: Read crate::api::models::live::Medals => required;
        FOLLOWERS_LIVE_INFO: Read crate::api::models::live::LiveFollows => required;
        FOLLOWERS_UNLIVE_INFO: Read crate::api::models::live::OfflineFollows => required;
        GAONENGBANG: Read crate::api::models::live::OnlineRanking => required;
        GENERAL_INFO: Read crate::api::models::live::Event => required;
        GIFT_COMMON: Read crate::api::models::live::GiftPanel => required;
        #[cfg(feature = "live")]
        GIFT_CONFIG: Read crate::live::gift::GiftConfig => required;
        GIFT_SPECIAL: Read crate::api::models::live::SpecialGifts => required;
        #[cfg(feature = "live")]
        HEARTBEAT_WEB: Operation crate::live::report::HeartBeatData => required;
        LIVE_HISTORY: Read crate::api::models::live::History => required;
        LIVE_INFO: Read crate::api::models::live::CreatorStats => required;
        POPULAR_TICKET: Read crate::api::models::live::Tickets => required;
        RECEIVE_REWARD: Operation Acknowledged => acknowledge;
        ROOM_INFO: Read crate::api::models::live::Room => required;
        ROOM_PLAY_INFO: Read crate::api::models::live::Player => required;
        ROOM_PLAY_INFO_V2: Read crate::api::models::live::PlayerV2 => required;
        ROOM_PLAY_URL: Read crate::api::models::live::Streams => required;
        #[cfg(feature = "live")]
        SEND_DANMAKU: Operation crate::live::danmaku::SendDanmuData => required;
        SEND_GIFT_FROM_BAG: Operation crate::api::models::live::SendGift => required;
        SEND_GIFT_GOLD: Operation crate::api::models::live::SendGift => required;
        SEND_GIFT_SILVER: Operation crate::api::models::live::SendGift => required;
        SEND_POPULAR_TICKET: Operation Acknowledged => acknowledge;
        SEVEN_RANK: Read crate::api::models::live::Weekly => required;
        SIGN_UP_DAHANGHAI: Operation Acknowledged => acknowledge;
        #[cfg(feature = "live")]
        START: Operation crate::live::manage::StartLiveData => required;
        #[cfg(feature = "live")]
        STOP: Operation crate::live::manage::StopLiveData => required;
        UPDATE_NEWS: Operation Acknowledged => acknowledge;
        USER_GUARDS: Read crate::api::models::live::Guards => required;
        USER_INFO: Read crate::api::models::live::Account => required;
        USER_INFO_IN_ROOM: Read crate::api::models::live::Viewer => required;
    }
    live_area {
        LIST: Read crate::api::models::live_area::Rooms => required;
    }
    login {
        #[cfg(feature = "login")]
        PASSWORD_CAPTCHA: Operation crate::login::login_action::captcha::GeetestData => required;
        PASSWORD_GET_TOKEN: Operation crate::api::models::login::PasswordKey => required;
        PASSWORD_LOGIN: Operation crate::api::models::login::LoginReceipt => required;
        QRCODE_OLD_GET_EVENTS: Operation crate::api::models::login::QrState => crate::api::models::login::decode_qr;
        QRCODE_OLD_GET_QRCODE_AND_TOKEN: Operation crate::api::models::login::QrCode => required;
        QRCODE_TV_GET_EVENTS: Operation crate::api::models::login::TvReceipt => required;
        QRCODE_TV_GET_QRCODE_AND_AUTH_CODE: Operation crate::api::models::login::TvCode => required;
        #[cfg(feature = "login")]
        QRCODE_WEB_GET_EVENTS: Operation crate::login::login_action::qr::CheckQrCodeStatusData => required;
        #[cfg(feature = "login")]
        QRCODE_WEB_GET_QRCODE_AND_TOKEN: Operation crate::login::login_action::qr::GenerateQrCodeData => required;
        SAFECENTER_CAPTCHA: Operation crate::api::models::login::Captcha => required;
        SAFECENTER_CHECK_INFO: Operation crate::api::models::login::VerificationInfo => required;
        SAFECENTER_GET_COOKIES: Operation crate::api::models::login::SessionReceipt => required;
        SAFECENTER_GET_EXCHANGE: Operation crate::api::models::login::Exchange => required;
        SAFECENTER_GET_EXCHANGE_NO_REQUEST_ID: Operation crate::api::models::login::Exchange => required;
        SAFECENTER_SEND: Operation crate::api::models::login::SmsReceipt => required;
        SMS_LOGIN: Operation crate::api::models::login::LoginReceipt => required;
        #[cfg(feature = "login")]
        SMS_SEND: Operation crate::login::login_action::sms::SMSSendData => required;
    }
    manga {
        ADD_FAVORITE: Operation Acknowledged => acknowledge;
        DEL_FAVORITE: Operation Acknowledged => acknowledge;
        DETAIL: Read crate::api::models::manga::Comic => required;
        #[cfg(feature = "manga")]
        EPISODE_IMAGES: Read crate::manga::download::ImageIndexData => required;
        EPISODE_INFO: Read crate::api::models::manga::Episode => required;
        FOLLOWED_MANGA: Read Vec<crate::api::models::manga::Subscription> => required;
        HOME_RECOMMEND: Read crate::api::models::manga::Recommendations => required;
        #[cfg(feature = "manga")]
        IMAGE_TOKEN: Operation Vec<crate::manga::download::ImageToken> => required;
        INDEX: Read Vec<crate::api::models::manga::ComicSummary> => required;
        INDEX_PARAMS: Read crate::api::models::manga::Filters => required;
        UPDATE: Read crate::api::models::manga::Updates => required;
    }
    music {
        DETAIL: Read crate::api::models::music::Track => required;
        VIDEO_RECOMMEND_LIST: Read crate::api::models::music::Recommendations => required;
    }
    note {
        #[cfg(feature = "note")]
        PRIVATE_DETAIL: Read crate::note::info::PrivateNoteInfoData => required;
        #[cfg(feature = "note")]
        PUBLIC_DETAIL: Read crate::note::info::PublicNoteInfoData => required;
        UPLOAD_IMG: Operation crate::api::models::note::Image => required;
    }
    opus {
        DETAIL: Read crate::api::models::opus::OpusResponse => required;
        SIMPLE_ACTION: Operation Acknowledged => acknowledge;
    }
    rank {
        #[cfg(feature = "video_ranking")]
        HISTORY_POPULAR: Read crate::video_ranking::precious_videos::PreciousVideoData => required;
        #[cfg(feature = "video_ranking")]
        HOT: Read crate::video_ranking::popular::PopularListData => required;
        LIVE_ENERGY_USER_RANK: Read crate::api::models::rank::LiveRank => required;
        LIVE_HOT_RANK: Read crate::api::models::rank::LiveHot => required;
        LIVE_MEDAL_LEVEL_RANK: Read crate::api::models::rank::MedalRank => required;
        LIVE_SAILING_RANK: Read Vec<crate::api::models::rank::SailingRoom> => required;
        LIVE_WEB_TOP: Read crate::api::models::rank::LiveRank => required;
        MANGA_RANK: Read crate::api::models::rank::ComicRank => required;
        MANGA_RANK_TYPE: Read crate::api::models::rank::ComicCategories => required;
        #[cfg(feature = "audio")]
        MUSIC_WEEKLY_CONTENT: Read crate::audio::rank::AudioRankMusicListData => required;
        #[cfg(feature = "audio")]
        MUSIC_WEEKLY_DETAILS: Read crate::audio::rank::AudioRankDetailData => required;
        #[cfg(feature = "audio")]
        MUSIC_WEEKLY_SERIES: Read crate::audio::rank::AudioRankPeriodData => required;
        PGC_RANKING: Read crate::api::models::rank::PgcRank => required;
        PLAYLET_RANK_INFO: Read crate::api::models::rank::PlayletRank => required;
        PLAYLET_RANK_PHASE: Read crate::api::models::rank::PlayletPhases => required;
        SUBSCRIBE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video_ranking")]
        V2_RANKING: Read crate::video_ranking::ranking::RankingListData => required;
        VIP_RANK: Read crate::api::models::rank::Premium => required;
        #[cfg(feature = "video_ranking")]
        WEEKLY_DETAILS: Read crate::video_ranking::popular::PopularSeriesOneData => required;
        #[cfg(feature = "video_ranking")]
        WEEKLY_SERIES: Read crate::video_ranking::popular::PopularSeriesListData => required;
    }
    search {
        APP_HOT_SEARCH_KEYWORDS: Read crate::api::models::search::Trending => required;
        CHANNEL: Read crate::api::models::search::Channels => required;
        CHEESE: Read crate::api::models::search::Courses => required;
        #[cfg(feature = "search")]
        DEFAULT_SEARCH_KEYWORD: Read crate::search::hot::DefaultSearchData => required;
        GAME: Read Vec<crate::api::models::search::Game> => required;
        #[cfg(feature = "search")]
        HOT_SEARCH_KEYWORDS: Read crate::search::hot::HotWordDataResponse => crate::search::hot::HotWordDataResponse::from_slice;
        MANGA: Read crate::api::models::search::MangaSearch => required;
        #[cfg(feature = "search")]
        SUGGEST: Read crate::search::suggest::SearchSuggest => required;
        WEB_SEARCH: Read crate::api::models::search::UniversalSearch => required;
        #[cfg(feature = "search")]
        WEB_SEARCH_BY_TYPE: Read crate::search::SearchData<crate::api::models::search::TypeResults> => required;
    }
    session {
        AT: Operation crate::api::models::session::Mentions => required;
        #[cfg(feature = "message")]
        FETCH: Read crate::message::session::MessageSessionMessagesData => required;
        #[cfg(feature = "message")]
        GET: Read crate::message::session::MessageSessionsData => required;
        #[cfg(feature = "message")]
        GET_SESSION_DETAIL: Read crate::message::session::MessageSession => required;
        LIKES: Operation crate::api::models::session::Likes => required;
        #[cfg(feature = "message")]
        NEW: Read crate::message::session::MessageSessionsData => required;
        #[cfg(feature = "message")]
        REPLIES: Operation crate::message::msg::ReplyFeedData => required;
        #[cfg(feature = "message")]
        SEND_MSG: Operation crate::message::private_msg::SendMsgData => required;
        SESSION_SETTINGS: Read crate::api::models::session::Preferences => required;
        SYSTEM_MSG: Operation Vec<crate::api::models::session::Notice> => required;
        #[cfg(feature = "message")]
        UNREAD: Read crate::message::msg::UnreadCountData => required;
    }
    show {
        BUYER_INFO: Read crate::api::models::show::BuyerList => required;
        GET: Read crate::api::models::show::Project => required;
        ORDER: Operation crate::api::models::show::Order => required;
        TOKEN: Operation crate::api::models::show::OrderToken => required;
    }
    topic {
        ADD_FAVORITE: Operation Acknowledged => acknowledge;
        CANCEL_FAVORITE: Operation Acknowledged => acknowledge;
        CARDS: Read crate::api::models::topic::Cards => required;
        DYNAMIC_PAGE_TOPICS: Read Option<crate::api::models::topic::Recommendations> => optional;
        INFO: Read crate::api::models::topic::TopicDetail => required;
        LIKE: Operation Acknowledged => acknowledge;
        SEARCH: Read crate::api::models::topic::TopicSearch => required;
    }
    toview {
        ADD: Operation Acknowledged => acknowledge;
        CLEAR: Operation Acknowledged => acknowledge;
        DEL: Operation Acknowledged => acknowledge;
        #[cfg(feature = "historytoview")]
        LIST: Read crate::historytoview::toview::ToViewListData => required;
    }
    user {
        ALBUM: Read crate::api::models::album::Album => required;
        ALL_FOLLOWINGS: Read Vec<u64> => required;
        ARTICLE: Read crate::api::models::user::Articles => required;
        ARTICLE_LISTS: Read crate::api::models::user::ArticleCollections => required;
        AUDIO: Read crate::api::models::user::Audio => required;
        #[cfg(feature = "user")]
        BANGUMI: Read crate::user::model::UserBangumiFollowList => required;
        #[cfg(feature = "video")]
        CHANNEL_LIST: Read crate::video::collection::GetSeasonsSeriesData => required;
        CHANNEL_SERIES_ADD_CHANNEL_AIDS_SERIES: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        CHANNEL_SERIES_CREATE: Operation crate::video::collection::action::CreateSeriesResponseData => required;
        CHANNEL_SERIES_DEL_CHANNEL_AIDS_SERIES: Operation Acknowledged => acknowledge;
        CHANNEL_SERIES_DEL_CHANNEL_SERIES: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        CHANNEL_SERIES_INFO: Read crate::video::collection::GetSeriesData => required;
        CHANNEL_SERIES_SEASON_INFO: Read crate::api::models::user::Season => required;
        #[cfg(feature = "video")]
        CHANNEL_VIDEO_SEASON: Read crate::video::collection::GetSeasonsArchivesData => required;
        #[cfg(feature = "video")]
        CHANNEL_VIDEO_SERIES: Read crate::video::collection::GetSeriesArchivesData => required;
        #[cfg(feature = "user")]
        CREATE_SUBSCRIBE_GROUP: Operation crate::user::relation::CreateTagResponseData => required;
        DEL_SUBSCRIBE_GROUP: Operation Acknowledged => acknowledge;
        DYNAMIC: Read crate::api::models::user::LegacyFeed => required;
        #[cfg(feature = "dynamic")]
        DYNAMIC_NEW: Read crate::dynamic::all::DynamicAllData => required;
        EDIT_MY_INFO: Operation Acknowledged => acknowledge;
        #[cfg(feature = "electric")]
        ELEC_USER_MONTHLY: Read crate::electric::charge_list::ChargeMonthUpData => required;
        EVENTS: Read crate::api::models::user::Events => required;
        EXP_LOG: Read crate::api::models::user::ExperienceLog => required;
        #[cfg(feature = "user")]
        FOLLOWERS: Read crate::user::model::UserFollowers => required;
        #[cfg(feature = "user")]
        FOLLOWINGS: Read crate::user::model::UserFollowings => required;
        GET_BLACK_LIST: Read crate::api::models::user::Relationships => required;
        #[cfg(feature = "login")]
        GET_COINS: Read crate::login::model::LoginCoinBalance => required;
        GET_FRIENDS: Read crate::api::models::user::Relationships => required;
        GET_SAME_FOLLOWINGS: Read crate::api::models::user::MutualRelationships => required;
        GET_SPECIAL_FOLLOWINGS: Read Vec<u64> => required;
        GET_USER_IN_WHICH_SUBSCRIBE_GROUPS: Read std::collections::BTreeMap<String,String> => required;
        GET_WHISPER_FOLLOWINGS: Read crate::api::models::user::Relationships => required;
        HISTORY: Read Vec<crate::api::models::user::HistoryEntry> => required;
        #[cfg(feature = "historytoview")]
        HISTORY_NEW: Read crate::historytoview::history::HistoryListData => required;
        #[cfg(feature = "user")]
        INFO: Read crate::user::model::UserSpaceProfile => required;
        JURY: Read crate::api::models::user::JuryMember => required;
        #[cfg(feature = "login")]
        LOGIN_LOG: Read crate::login::login_notice::LoginLogData => required;
        MASTERPIECE: Read Vec<crate::api::models::user::FeaturedVideo> => required;
        MEDIA_LIST: Read crate::api::models::user::MediaList => required;
        MODIFY: Operation Acknowledged => acknowledge;
        MORAL_LOG: Read crate::api::models::user::MoralLog => required;
        MY_INFO: Read crate::api::models::user::Profile => required;
        #[cfg(feature = "user")]
        NAME_TO_UID: Read crate::user::model::UserNameToUid => required;
        #[cfg(feature = "opus")]
        OPUS: Read crate::opus::space::SpaceData => required;
        #[cfg(feature = "user")]
        OVERVIEW: Read crate::user::model::UserNavStat => required;
        #[cfg(feature = "note")]
        PUBLIC_NOTES: Read crate::note::list::PublicNoteListUserData => required;
        PUGV: Read crate::api::models::user::Courses => required;
        RELATION: Read crate::api::models::user::Relation => required;
        #[cfg(feature = "user")]
        RELATION_STAT: Read crate::user::model::UserRelationStat => required;
        RENAME_SUBSCRIBE_GROUP: Operation Acknowledged => acknowledge;
        RESERVATION: Read Option<Vec<crate::api::models::user::Reservation>> => optional;
        #[cfg(feature = "user")]
        SELF_SUBSCRIBE_GROUP: Read Vec<crate::user::model::UserFollowTag> => required;
        SET_SPACE_NOTICE: Operation Acknowledged => acknowledge;
        SET_USER_SUBSCRIBE_GROUP: Operation Acknowledged => acknowledge;
        #[cfg(feature = "user")]
        SPACE_NOTICE: Read crate::user::model::UserSpaceNotice => required;
        TOP_FOLLOWERS: Read crate::api::models::user::FanRanking => required;
        UPLIKEIMG: Read crate::api::models::user::LikeImage => required;
        UPOWER_QA_DETAIL: Read crate::api::models::user::Question => required;
        UPOWER_QA_LIST: Read crate::api::models::user::Questions => required;
        #[cfg(feature = "user")]
        UPSTAT: Read crate::user::model::UserUpStat => required;
        #[cfg(feature = "user")]
        USER_MEDAL: Read crate::user::model::UserMedalWall => required;
        USER_TAG: Read crate::api::models::user::Tags => required;
        USER_TOP_VIDEOS: Read crate::api::models::user::FeaturedVideo => required;
        #[cfg(feature = "user")]
        VIDEO: Read crate::user::model::UserUploadedVideos => required;
    }
    video {
        ADD_TAG: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        AI_CONCLUSION: Read crate::video::summary::AiSummaryResponseData => required;
        APPEAL: Operation Acknowledged => acknowledge;
        #[cfg(feature = "electric")]
        CHARGERS: Read crate::electric::charge_list::VideoElecShowData => required;
        CID_INFO: Read crate::api::models::video::CidInfo => required;
        #[cfg(feature = "danmaku")]
        DANMAKU_GET_DANMAKU: Read crate::danmaku::DanmakuSegment => crate::danmaku::DanmakuSegment::from_slice;
        #[cfg(feature = "danmaku")]
        DANMAKU_GET_HISTORY_DANMAKU: Read crate::danmaku::DanmakuSegment => crate::danmaku::DanmakuSegment::from_slice;
        DANMAKU_GET_HISTORY_DANMAKU_INDEX: Read Option<Vec<String>> => optional;
        #[cfg(feature = "danmaku")]
        DANMAKU_HAS_LIKED_DANMAKU: Read crate::danmaku::thumbup::ThumbupStatsMap => required;
        DANMAKU_LIKE_DANMAKU: Operation Acknowledged => acknowledge;
        DANMAKU_RECALL: Operation Acknowledged => acknowledge;
        #[cfg(feature = "danmaku")]
        DANMAKU_SEND_DANMAKU: Operation crate::danmaku::action::DanmakuPostData => required;
        DANMAKU_SNAPSHOT: Read Vec<String> => required;
        #[cfg(feature = "danmaku")]
        DANMAKU_VIEW: Read crate::danmaku::DanmakuView => crate::danmaku::DanmakuView::from_slice;
        DEL_TAG: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        DETAIL: Read crate::video::info::detail::VideoDetailData => required;
        #[cfg(feature = "video")]
        FAVORITE: Operation crate::video::action::FavoriteData => required;
        #[cfg(feature = "video")]
        GET_PAY_COINS: Read crate::video::action::VideoCoinStatusData => required;
        #[cfg(feature = "video")]
        GET_PLAYER_INFO: Read crate::video::player::PlayerInfoResponseData => required;
        HAS_FAVOURED: Read crate::api::models::video::Favorite => required;
        HAS_LIKED: Read i64 => required;
        #[cfg(feature = "video")]
        INFO: Read crate::video::model::VideoView => required;
        #[cfg(feature = "note")]
        IS_FORBID: Read crate::note::info::NoteIsForbidData => required;
        LIKE: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        ONLINE: Read crate::video::online::OnlineTotalResponseData => required;
        #[cfg(feature = "video")]
        PAGES: Read Vec<crate::video::model::VideoPage> => required;
        PBP: Read crate::api::models::video::Highlights => crate::api::models::video::decode_highlights;
        #[cfg(feature = "video")]
        PLAYURL: Read crate::video::videostream_url::PlayUrlResponseData => required;
        #[cfg(feature = "note")]
        PRIVATE_NOTES: Read crate::note::list::NoteListArchiveData => required;
        #[cfg(feature = "note")]
        PUBLIC_NOTES: Read crate::note::list::PublicNoteListArchiveData => required;
        #[cfg(feature = "video")]
        RELATED: Read Vec<crate::video::recommend::RelatedVideo> => required;
        RELATION: Read crate::api::models::video::Interaction => required;
        REPORT_HISTORY: Operation Acknowledged => acknowledge;
        REPORT_START_WATCHING: Operation Acknowledged => acknowledge;
        SHARE: Operation u64 => required;
        #[cfg(feature = "video")]
        STAT: Read crate::video::model::VideoStat => required;
        SUBMIT_SUBTITLE: Operation crate::api::models::video::Subtitle => required;
        SUBSCRIBE_TAG: Operation Acknowledged => acknowledge;
        #[cfg(feature = "video")]
        TAGS: Read Vec<crate::video::tags::VideoTag> => required;
        UNSUBSCRIBE_TAG: Operation Acknowledged => acknowledge;
        VIDEO_ONLINE_BROADCAST_SERVERS: Read crate::api::models::video::Broadcast => required;
        #[cfg(feature = "video")]
        VIDEO_SNAPSHOT: Read crate::video::VideoSnapshot => required;
        #[cfg(feature = "video")]
        VIDEO_SNAPSHOT_PVIDEO: Read crate::video::VideoSnapshot => required;
        YJSL: Operation crate::api::models::video::Triple => required;
    }
    video_tag {
        GET_HISTORY_LIST: Read crate::api::models::video_tag::Feed => required;
        GET_LIST: Read crate::api::models::video_tag::Feed => required;
        GET_SIMILAR: Read Vec<crate::api::models::video_tag::Similar> => required;
        TAG_INFO: Read crate::api::models::video_tag::Tag => required;
    }
    video_uploader {
        AVAILABLE_TOPICS: Read crate::api::models::video_uploader::Topics => required;
        #[cfg(feature = "creativecenter")]
        CHECK_TAG_NAME: Read crate::creativecenter::TagCheck => required;
        #[cfg(feature = "creativecenter")]
        COVER_UP: Operation crate::creativecenter::upload::UploadCoverData => required;
        #[cfg(feature = "creativecenter")]
        EDIT: Operation Option<crate::creativecenter::ArchiveReceipt> => optional;
        MISSIONS: Read crate::api::models::video_uploader::Missions => required;
        #[cfg(feature = "creativecenter")]
        PRE: Read crate::creativecenter::SubmissionOptions => required;
        #[cfg(feature = "creativecenter")]
        SUBMIT: Operation Option<crate::creativecenter::ArchiveReceipt> => optional;
        #[cfg(feature = "creativecenter")]
        UPLOAD_ARGS: Read crate::creativecenter::EditableArchive => required;
    }
    video_zone {
        GET_HOT_TAGS: Read Vec<crate::api::models::video_zone::Tags> => required;
        #[cfg(feature = "video_ranking")]
        NEW: Read crate::video_ranking::dynamic::RegionArchivesData => required;
        RANKING_GET_TOP10: Read Vec<crate::api::models::video_zone::RankEntry> => required;
    }
    vote {
        CREATE: Operation crate::api::services::VoteReceipt => required;
        UPDATE: Operation Acknowledged => acknowledge;
        VOTE_INFO: Read crate::api::models::vote::Vote => required;
    }
    watchroom {
        CREATE: Operation crate::api::services::RoomReceipt => required;
        INFO: Read crate::api::models::watchroom::RoomInfo => required;
        JOIN: Operation Acknowledged => acknowledge;
        KICKOUT: Operation Acknowledged => acknowledge;
        MATCH: Operation crate::api::services::RoomReceipt => required;
        OPEN: Operation Acknowledged => acknowledge;
        PROGRESS: Operation Acknowledged => acknowledge;
        SEASON: Read crate::api::models::watchroom::Season => required;
        SEND: Operation Acknowledged => acknowledge;
        SET_SEASON: Operation Acknowledged => acknowledge;
    }
}
