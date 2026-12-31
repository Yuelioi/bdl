//! 请求地址与字段来自 17.4.2 的公开协议定义，调用方式、权限与编码由本 SDK 独立维护。
//! 一行一组方法与完整 URL。字段列中 | 左侧是查询字段，右侧是请求体字段。
use super::{Csrf, Encoding, Endpoint, Reply, Risk, Signing};

macro_rules! endpoints {
    ($($group:ident { $($name:ident : $method:ident $url:literal, $risk:ident $enc:ident $csrf:ident $sign:ident $reply:ident $auth:literal $fields:literal => $($origin:literal),+;)* })*) => {
        $(pub mod $group {
            use super::*;
            $(#[doc = concat!(stringify!($method), " `", $url, "` · ", stringify!($risk))]
            pub const $name: Endpoint = Endpoint {
                name: concat!(stringify!($group), ".", stringify!($name)),
                method: stringify!($method),
                url: $url, risk:Risk::$risk, encoding:Encoding::$enc, csrf:Csrf::$csrf,
                signing:Signing::$sign, reply:Reply::$reply, login:$auth, fields:$fields, origins:&[$($origin),+],
            };)*
        })*
        /// 全部协议入口。相同方法与地址合并成一条，参数可按场景选择。
        pub const ALL: &[Endpoint] = &[$($($group::$name,)*)*];
    };
}

endpoints! {
    activity {
        LIST: GET "https://api.bilibili.com/x/activity/page/list", Public Query None Plain Envelope false "plat,mold,http,pn,ps|" => "activity.info.list";
    }
    album {
        DETAIL: GET "https://api.vc.bilibili.com/link_draw/v1/doc/detail", Public Query None Plain Envelope false "doc_id|" => "album.info.detail";
        HOMEPAGE_PAINTER_ALBUMS_LIST: GET "https://api.vc.bilibili.com/link_draw/v2/Doc/index", Public Query None Plain Envelope false "type,page_num,page_size|" => "album.info.homepage_painter_albums_list", "album.info.painter_list";
        HOMEPAGE_PHOTOS_ALBUMS_LIST: GET "https://api.vc.bilibili.com/link_draw/v2/Photo/index", Public Query None Plain Envelope false "type,page_num,page_size|" => "album.info.homepage_photos_albums_list", "album.info.photos_list";
        HOMEPAGE_RECOMMENDED_PAINTERS: GET "https://api.vc.bilibili.com/link_draw/v2/Doc/drawer", Public Query None Plain Envelope false "num|" => "album.info.homepage_recommended_painters";
        HOMEPAGE_RECOMMENDED_PHOTOS_UPPERS: GET "https://api.vc.bilibili.com/link_draw/v2/Photo/uper", Public Query None Plain Envelope false "num|" => "album.info.homepage_recommended_photos_uppers";
        USER_ALBUMS: GET "https://api.vc.bilibili.com/link_draw/v1/doc/others", Public Query None Plain Envelope false "biz,poster_uid,page_num,page_size|" => "album.info.user_albums";
    }
    app {
        SPLASH_BRAND: GET "https://app.bilibili.com/x/v2/splash/brand/list", Public Query None App Envelope false "mobi_app,platform,screen_height,screen_width|" => "app.splash.brand";
        SPLASH_LIST: GET "https://app.bilibili.com/x/v2/splash/list", Public Query None Plain Envelope false "mobi_app,platform,height,width,birth|" => "app.splash.list";
    }
    article {
        ADD_FAVORITE: POST "https://api.bilibili.com/x/article/favorites/add", Action Form Body Plain Envelope true "|id" => "article.operate.add_favorite";
        COIN: POST "https://api.bilibili.com/x/web-interface/coin/add", Spending Form Body Plain Envelope true "|aid,bvid,multiply,select_like,upid,avtype" => "article.operate.coin", "video.operate.coin";
        DEL_FAVORITE: POST "https://api.bilibili.com/x/article/favorites/del", Action Form Body Plain Envelope true "|id" => "article.operate.del_favorite";
        DETAIL: GET "https://api.bilibili.com/x/article/view", Public Query None Plain Envelope false "id|" => "article.info.detail";
        LIKE: POST "https://api.bilibili.com/x/article/like", Action Form Body Plain Envelope true "|id,type" => "article.operate.like";
        LIST: GET "https://api.bilibili.com/x/article/list/web/articles", Public Query None Plain Envelope false "id|" => "article.info.list";
        RANK: GET "https://api.bilibili.com/x/article/rank/list", Public Query None Plain Envelope false "cid|" => "article.info.rank";
        VIEW: GET "https://api.bilibili.com/x/article/viewinfo", Public Query None Plain Envelope false "id|" => "article.info.view";
    }
    article_category {
        RECOMMENDS: GET "https://api.bilibili.com/x/article/recommends", Public Query None Plain Envelope false "cid,sort,pn,ps|" => "article-category.info.recommends";
    }
    audio {
        AUDIO_INFO_AUDIO_LIST: GET "https://api.bilibili.com/x/mv/list?type=1&genre=&lang=&keyword=2&pn=1&ps=30", Public Query None Plain Envelope false "type,genre,lang,keyword,pn,ps|" => "audio.audio_info.audio_list";
        AUDIO_INFO_DOWNLOAD_URL: GET "https://www.bilibili.com/audio/music-service-c/web/url", Public Query None Plain Envelope false "sid,privilege,quality|" => "audio.audio_info.download_url";
        AUDIO_INFO_HOMEPAGE_RECOMMEND: GET "https://api.bilibili.com/x/web-show/res/locs?pf=0&ids=3715,3721,3727,3729,3737,3739,3745,3747,3749,3751,3756", Public Query None Plain Envelope false "|" => "audio.audio_info.homepage_recommend";
        AUDIO_INFO_INFO: GET "https://www.bilibili.com/audio/music-service-c/web/song/info", Public Query None Plain Envelope false "sid|" => "audio.audio_info.info";
        AUDIO_INFO_TAG: GET "https://www.bilibili.com/audio/music-service-c/web/tag/song", Public Query None Plain Envelope false "sid|" => "audio.audio_info.tag";
        AUDIO_INFO_USER: GET "https://www.bilibili.com/audio/music-service-c/web/stat/user", Public Query None Plain Envelope false "uid|" => "audio.audio_info.user";
        AUDIO_OPERATE_COIN: POST "https://www.bilibili.com/audio/music-service-c/web/coin/add", Spending Form Body Plain Envelope true "|sid,multiply" => "audio.audio_operate.coin";
        LIST_INFO_HOT: GET "https://www.bilibili.com/audio/music-service-c/web/menu/hit", Public Query None Plain Envelope false "pn,ps|" => "audio.list_info.hot";
        LIST_INFO_INFO: GET "https://www.bilibili.com/audio/music-service-c/web/menu/info", Public Query None Plain Envelope false "sid|" => "audio.list_info.info";
        LIST_INFO_SONG_LIST: GET "https://www.bilibili.com/audio/music-service-c/web/song/of-menu", Public Query None Plain Envelope false "sid,pn,ps|" => "audio.list_info.song_list";
        LIST_INFO_TAG: GET "https://www.bilibili.com/audio/music-service-c/web/tag/menu", Public Query None Plain Envelope false "sid|" => "audio.list_info.tag";
        LIST_OPERATE_DEL_FAVORITE: DELETE "https://www.bilibili.com/audio/music-service-c/web/collect/menu", Action Form Body Plain Envelope true "sid|csrf" => "audio.list_operate.del_favorite";
        LIST_OPERATE_SET_FAVORITE: POST "https://www.bilibili.com/audio/music-service-c/web/collect/menu", Action Form Body Plain Envelope true "|sid" => "audio.list_operate.set_favorite";
    }
    audio_uploader {
        COMPILATION_CATEGORIES: GET "https://www.bilibili.com/audio/music-service/compilation/compilation_categories", Public Query None Plain Envelope false "|" => "audio_uploader.compilation_categories";
        GET_UPINFO: GET "https://www.bilibili.com/audio/music-service/users/get_upinfo", Public Query None Plain Envelope false "param|" => "audio_uploader.get_upinfo";
        GET_VIDEO_BY_TITLE: GET "https://www.bilibili.com/audio/music-service/users/getvideoinfo/bytitle", Private Query None Plain Envelope true "title,pagesize|" => "audio_uploader.get_video_by_title";
        IMAGE: POST "https://www.bilibili.com/audio/music-service/songs/image", Action Multipart None Plain Envelope true "|file" => "audio_uploader.image";
        LRC: POST "https://www.bilibili.com/audio/music-service/songs/lrc", Action Form Body Plain Envelope true "|song_id,lrc" => "audio_uploader.lrc";
        PREUPLOAD: GET "https://member.bilibili.com/preupload", Action Query None Plain Document true "profile,name,size,r,ssl,version,build,upcdn,probe_version|" => "audio_uploader.preupload", "video_uploader.preupload", "video_uploader.probe";
        SUBMIT_COMPILATION: POST "https://www.bilibili.com/audio/music-service/compilation/commit_compilation", Action Json Body Plain Envelope true "|cover_url,intro,is_synch,song_counts,song_ids,dict_items,title" => "audio_uploader.submit_compilation";
        SUBMIT_SINGLE_SONG: POST "https://www.bilibili.com/audio/music-service/songs", Action Json Body Plain Envelope true "|lyric_url,cover_url,song_id,mid,cr_type,music_type_id,avid,tid,cid,title,intro,member_with_type,song_tags,create_time,activity_id,is_bgm,source" => "audio_uploader.submit_single_song";
        SUBMIT_SONGS: POST "https://www.bilibili.com/audio/music-service/compilation/commit_songs", Action Json Body Plain Envelope true "|lyric_url,song_id,avid,tid,cid,title,member_with_type,song_tags,mid" => "audio_uploader.submit_songs";
    }
    bangumi {
        COLLECTIVE_INFO: GET "https://api.bilibili.com/pgc/view/web/simple/season", Public Query None Plain Envelope false "season_id|" => "bangumi.info.collective_info";
        COLLECTIVE_INFO_OVERSEA: GET "https://bangumi.bilibili.com/view/web_api/season", Public Query None Plain Envelope false "season_id|" => "bangumi.info.collective_info_oversea";
        EPISODES_LIST: GET "https://api.bilibili.com/pgc/web/season/section", Public Query None Plain Envelope false "season_id|" => "bangumi.info.episodes_list";
        FOLLOW_ADD: POST "https://api.bilibili.com/pgc/web/follow/add", Action Form Body Plain Envelope true "|season_id" => "bangumi.operate.follow_add";
        FOLLOW_DEL: POST "https://api.bilibili.com/pgc/web/follow/del", Action Form Body Plain Envelope true "|season_id" => "bangumi.operate.follow_del";
        FOLLOW_STATUS: POST "https://api.bilibili.com/pgc/web/follow/status/update", Action Form Body Plain Envelope true "|season_id,status" => "bangumi.operate.follow_status";
        INDEX: GET "https://api.bilibili.com/pgc/season/index/result", Public Query None Plain Envelope false "order,sort,page,season_type,pagesize,type|" => "bangumi.info.index";
        LONG_COMMENT: GET "https://api.bilibili.com/pgc/review/long/list", Public Query None Plain Envelope false "media_id,ps,sort,cursor|" => "bangumi.info.long_comment";
        META: GET "https://api.bilibili.com/pgc/review/user", Public Query None Plain Envelope false "media_id|" => "bangumi.info.meta";
        PLAYURL: GET "https://api.bilibili.com/pgc/player/web/v2/playurl", Public Query None Plain Envelope false "avid,cid,ep_id,season_id,qn,otype,fnver,fnval,platform|" => "bangumi.info.playurl";
        RELATE_VIDEO: GET "https://api.bilibili.com/x/web-interface/tag/top?pn=10&ps=24&tid=8583026", Public Query None Plain Envelope false "tid,ps,sort,cursor|" => "bangumi.info.relate_video";
        SEASON_STATUS: GET "https://api.bilibili.com/pgc/web/season/stat", Public Query None Plain Envelope false "season_id|" => "bangumi.info.season_status";
        SHORT_COMMENT: GET "https://api.bilibili.com/pgc/review/short/list", Public Query None Plain Envelope false "media_id,ps,sort,cursor|" => "bangumi.info.short_comment";
        TIMELINE: GET "https://api.bilibili.com/pgc/web/timeline", Public Query None Plain Envelope false "types,before,after|" => "bangumi.info.timeline";
    }
    black_room {
        DETAIL: GET "https://api.bilibili.com/x/credit/blocked/info", Public Query None Plain Envelope false "id|" => "black-room.black_room.detail";
        INFO: GET "https://api.bilibili.com/x/credit/blocked/list", Public Query None Plain Envelope false "btype,otype,pn|" => "black-room.black_room.info";
        JURY_CASE_LIST: GET "https://api.bilibili.com/x/credit/v2/jury/case/list", Private Query None Plain Envelope true "pn,ps|" => "black-room.jury.case_list";
        JURY_DETAIL: GET "https://api.bilibili.com/x/credit/v2/jury/case/info", Private Query None Plain Envelope true "case_id|" => "black-room.jury.detail";
        JURY_NEXT_CASE: GET "https://api.bilibili.com/x/credit/v2/jury/case/next", Action Query None Plain Envelope true "|" => "black-room.jury.next_case";
        JURY_OPINION: GET "https://api.bilibili.com/x/credit/v2/jury/case/opinion", Private Query None Plain Envelope true "case_id,pn,ps|" => "black-room.jury.opinion";
        JURY_VOTE: POST "https://api.bilibili.com/x/credit/v2/jury/vote", Action Form Body Plain Envelope true "|case_id,vote,content,insiders,anonymous,csrf" => "black-room.jury.vote";
    }
    channel_series {
        FAV: POST "https://api.bilibili.com/x/v3/fav/season/fav", Action Form Body Plain Envelope true "|season" => "channel-series.operate.fav";
        UNFAV: POST "https://api.bilibili.com/x/v3/fav/season/unfav", Action Form Body Plain Envelope true "|season" => "channel-series.operate.unfav";
    }
    cheese {
        LIST: GET "https://api.bilibili.com/pugv/view/web/ep/list", Public Query None Plain Envelope false "season_id,pn,ps|" => "cheese.info.list";
        META: GET "https://api.bilibili.com/pugv/view/web/season", Public Query None Plain Envelope false "season_id,ep_id|" => "cheese.info.meta";
        PLAYURL: GET "https://api.bilibili.com/pugv/player/web/playurl", Public Query None Plain Envelope false "avid,ep_id,cid,qn,fnval,fourk|" => "cheese.info.playurl";
    }
    client {
        LIVE_ZONE: GET "https://api.live.bilibili.com/xlive/web-room/v1/index/getIpInfo", Public Query None Plain Envelope false "|" => "client.live_zone";
        ZONE: GET "https://api.bilibili.com/x/web-interface/zone", Public Query None Plain Envelope false "|" => "client.zone";
    }
    common {
        COMMENT_DEL: POST "https://api.bilibili.com/x/v2/reply/del", Action Form Body Plain Envelope true "|oid,type,rpid,csrf" => "common.comment.del", "creative_center.comment-manager.del";
        COMMENT_GET: GET "https://api.bilibili.com/x/v2/reply", Public Query None Plain Envelope false "pn,type,oid,sort|" => "common.comment.get";
        COMMENT_HATE: POST "https://api.bilibili.com/x/v2/reply/hate", Action Form Body Plain Envelope true "|oid,type,action,rpid" => "common.comment.hate";
        COMMENT_LIKE: POST "https://api.bilibili.com/x/v2/reply/action", Action Form Body Plain Envelope true "|oid,type,action,rpid" => "common.comment.like";
        COMMENT_PIN: POST "https://api.bilibili.com/x/v2/reply/top", Action Form Body Plain Envelope true "|oid,type,action,rpid" => "common.comment.pin";
        COMMENT_REPLY_BY_SESSION_ID: GET "https://api.bilibili.com/x/v2/reply/wbi/main", Public Query None Wbi Envelope false "oid,type,mode,pagination_str,next,ps|" => "common.comment.reply_by_session_id";
        COMMENT_REPLY_LAZY_LOADING: GET "https://api.bilibili.com/x/v2/reply/main", Public Query None Plain Envelope false "next,ps,type,oid,mode|" => "common.comment.reply_lazy_loading";
        COMMENT_REPORT: POST "https://api.bilibili.com/x/v2/reply/report", Action Form Body Plain Envelope true "|type,oid,rpid,reason,content,csrf" => "common.comment.report";
        COMMENT_SEND: POST "https://api.bilibili.com/x/v2/reply/add", Action Form Body Wbi Envelope true "|oid,type,message,plat,statistics,root,parent,pictures" => "common.comment.send";
        COMMENT_SUB_REPLY: GET "https://api.bilibili.com/x/v2/reply/reply", Public Query None Plain Envelope false "pn,ps,type,oid,root|" => "common.comment.sub_reply";
        DYNAMIC_SHARE: POST "https://api.vc.bilibili.com/dynamic_repost/v1/dynamic_repost/share", Action Form Body Plain Envelope true "|uid,type,share_uid,content,rid" => "common.dynamic_share";
        FAVORITE_GET_FAVORITE_LIST: GET "https://api.bilibili.com/x/v3/fav/folder/created/list-all", Private Query None Plain Envelope true "up_mid,type,rid,web_location|" => "common.favorite.get_favorite_list", "favorite-list.info.list_list", "video.info.media_list";
        FAVORITE_GET_FAVORITE_LIST_CONTENT: GET "https://api.bilibili.com/x/v3/fav/resource/list", Private Query None Plain Envelope true "media_id,ps,pn,keyword,order,type,tid,platform,web_location|" => "common.favorite.get_favorite_list_content", "favorite-list.info.list_content";
        FAVORITE_GET_FAVORITE_LIST_OLD: GET "https://api.bilibili.com/medialist/gateway/base/created", Private Query None Plain Envelope true "up_mid,type,pn,ps,rid|" => "common.favorite.get_favorite_list_old";
        FAVORITE_OPERATE_FAVORITE: POST "https://api.bilibili.com/medialist/gateway/coll/resource/deal", Action Form Body Plain Envelope true "|rid,type,add_media_ids,del_media_ids" => "common.favorite.operate_favorite";
        NICKNAME_CHECK_NICKNAME: GET "https://passport.bilibili.com/web/generic/check/nickname", Public Query None Plain Envelope false "nickName|" => "common.nickname.check_nickname";
        ONLINE: GET "https://api.bilibili.com/x/web-interface/online", Public Query None Plain Envelope false "|" => "common.online", "video_zone.count";
    }
    creative_center {
        ARCHIVE_EDITS: GET "https://member.bilibili.com/x/web/archive/history/list", Private Query None Plain Envelope true "bvid|" => "creative_center.archive.edits";
        ARCHIVE_PAGES: GET "https://member.bilibili.com/x/web/archive/parts", Private Query None Plain Envelope true "aid|" => "creative_center.archive.pages";
        COMMENT_MANAGER_FULLLIST: GET "https://api.bilibili.com/x/v2/reply/up/fulllist", Private Query None Plain Envelope true "oid,order,pn,ps,type,filter,charge_plus_filter,keyword|" => "creative_center.comment-manager.fulllist";
        DANMAKU_MANAGER_POOL: POST "https://api.bilibili.com/x/v2/dm/edit/pool", Action Form Body Plain Envelope true "|oid,type,dmids,pool" => "creative_center.danmaku-manager.pool";
        DANMAKU_MANAGER_RECENT: GET "https://api.bilibili.com/x/v2/dm/recent", Private Query None Plain Envelope true "pn,ps|" => "creative_center.danmaku-manager.recent";
        DANMAKU_MANAGER_SEARCH: GET "https://api.bilibili.com/x/v2/dm/search", Private Query None Plain Envelope true "oid,type,select_type,mids,keyword,progress_from,progress_to,ctime_from,ctime_to,modes,pool,attrs,order,sort,pn,ps,cp_filter|" => "creative_center.danmaku-manager.search";
        DANMAKU_MANAGER_STATE: POST "https://api.bilibili.com/x/v2/dm/edit/state", Action Form Body Plain Envelope true "|oid,type,dmids,state" => "creative_center.danmaku-manager.state", "video.danmaku.edit_danmaku";
        DATA_UP_ARTICLE_GRAPH: GET "https://member.bilibili.com/x/web/data/article/thirty", Private Query None Plain Envelope true "type|" => "creative_center.data-up.article.graph";
        DATA_UP_ARTICLE_OVERVIEW: GET "https://member.bilibili.com/x/web/data/article", Private Query None Plain Envelope true "|" => "creative_center.data-up.article.overview";
        DATA_UP_ARTICLE_RANK: GET "https://member.bilibili.com/x/web/data/article/rank", Private Query None Plain Envelope true "type|" => "creative_center.data-up.article.rank";
        DATA_UP_ARTICLE_SOURCE: GET "https://member.bilibili.com/x/web/data/article/source", Private Query None Plain Envelope true "|" => "creative_center.data-up.article.source";
        DATA_UP_FAN_GRAPH: GET "https://member.bilibili.com/x/web/data/v2/fans/stat/graph?type=all_fans&period=2", Private Query None Plain Envelope true "period,type|" => "creative_center.data-up.fan.graph";
        DATA_UP_FAN_OVERVIEW: GET "https://member.bilibili.com/x/web/data/v2/fans/stat/num", Private Query None Plain Envelope true "period|" => "creative_center.data-up.fan.overview";
        DATA_UP_VIDEO_PLAYANALYSIS: GET "https://member.bilibili.com/x/web/data/playanalysis?copyright=0&t=1676161628464", Private Query None Plain Envelope true "copyright|" => "creative_center.data-up.video.playanalysis";
        DATA_UP_VIDEO_SOURCE: GET "https://member.bilibili.com/x/web/data/v2/overview/source", Private Query None Plain Envelope true "s_locale|" => "creative_center.data-up.video.source";
        DATA_UP_VIDEO_SURVEY: GET "https://member.bilibili.com/x/web/data/survey", Private Query None Plain Envelope true "type|" => "creative_center.data-up.video.survey";
        OVERVIEW_COMPARE: GET "https://member.bilibili.com/x/web/data/v2/overview/compare", Private Query None Plain Envelope true "|" => "creative_center.overview.compare";
        OVERVIEW_GRAPH: GET "https://member.bilibili.com/x/web/data/v2/overview/stat/graph", Private Query None Plain Envelope true "period,s_locale,type|" => "creative_center.overview.graph";
        OVERVIEW_NUM: GET "https://member.bilibili.com/x/web/data/v2/overview/stat/num", Private Query None Plain Envelope true "period,s_locale,tab|" => "creative_center.overview.num";
        UPLOAD_MANAGER_ARTICLE: GET "https://api.bilibili.com/x/article/creative/article/list?", Private Query None Plain Envelope true "group,sort,pn,mobi_app|" => "creative_center.upload-manager.article", "creative_center.upload-manager.article_list";
        UPLOAD_MANAGER_VIDEO: GET "https://member.bilibili.com/x/web/archives", Private Query None Plain Envelope true "pn,ps,coop,status,order,interactive,tid|" => "creative_center.upload-manager.video";
        UPLOAD_MANAGER_VIDEO_DRAFT: GET "https://member.bilibili.com/x/vupre/web/draft/list", Private Query None Plain Envelope true "|" => "creative_center.upload-manager.video_draft";
    }
    credential {
        ACTIVE: POST "https://api.bilibili.com/x/internal/gaia-gateway/ExClimbWuzhi", Session Json None Plain Envelope false "|" => "credential.operate.active";
        CHECK_COOKIES: GET "https://passport.bilibili.com/x/passport-login/web/cookie/info", Session Query None Plain Envelope true "|" => "credential.info.check_cookies";
        CONFIRM_REFRESH: POST "https://passport.bilibili.com/x/passport-login/web/confirm/refresh", Session Form Body Plain Envelope true "|csrf,refresh_token" => "credential.operate.confirm_refresh";
        GET_REFRESH_CSRF: GET "https://www.bilibili.com/correspond/1/{correspondPath}", Session Path None Plain Bytes true "correspondPath|" => "credential.operate.get_refresh_csrf";
        REFRESH_COOKIES: POST "https://passport.bilibili.com/x/passport-login/web/cookie/refresh", Session Form Body Plain Envelope true "|refresh_csrf,csrf,source,refresh_token" => "credential.operate.refresh_cookies";
        SPI: GET "https://api.bilibili.com/x/frontend/finger/spi", Session Query None Plain Envelope false "|" => "credential.info.spi";
        TICKET: POST "https://api.bilibili.com/bapis/bilibili.api.ticket.v1.Ticket/GenWebTicket", Session Form Body Plain Envelope false "|key_id,hexsign,content[ts],csrf" => "credential.info.ticket";
        VALID: GET "https://api.bilibili.com/x/web-interface/nav", Session Query None Plain Envelope false "|" => "credential.info.valid";
    }
    dynamic {
        ATTENTION_LIVE: GET "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/w_live_users", Private Query None Plain Envelope true "size|" => "dynamic.info.attention_live";
        ATTENTION_NEW_DYNAMIC: GET "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/w_dyn_uplist", Private Query None Plain Envelope true "|" => "dynamic.info.attention_new_dynamic";
        DELETE: POST "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/rm_dynamic", Action Form Body Plain Envelope true "|dynamic_id" => "dynamic.operate.delete";
        DETAIL: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/detail", Public Query None Wbi Envelope false "timezone_offset,id,features,x-bili-device-req-json,x-bili-web-req-json|" => "dynamic.info.detail";
        DYNAMIC_PAGE_INFO: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/feed/all", Private Query None Plain Envelope true "timezone_offset,type,page,features,offset,host_mid|" => "dynamic.info.dynamic_page_info";
        DYNAMIC_PAGE_UPS_INFO: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/portal", Private Query None Plain Envelope true "|" => "dynamic.info.dynamic_page_UPs_info";
        GET_REPOST: GET "https://api.vc.bilibili.com/dynamic_repost/v1/dynamic_repost/repost_detail", Public Query None Plain Envelope false "dynamic_id,offset|" => "dynamic.info.repost";
        HOT_DYNAMICS: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/feed/hot", Public Query None Plain Envelope false "page|" => "dynamic.info.hot_dynamics";
        LIKE: POST "https://api.vc.bilibili.com/dynamic_like/v1/dynamic_like/thumb", Action Form Body Plain Envelope true "|dynamic_id,up,uid" => "dynamic.operate.like";
        LIKES: GET "https://api.vc.bilibili.com/dynamic_like/v1/dynamic_like/spec_item_likes", Public Query None Plain Envelope false "dynamic_id,pn,ps|" => "dynamic.info.likes";
        LOTTERY: GET "https://api.vc.bilibili.com/lottery_svr/v1/lottery_svr/lottery_notice", Private Query None Plain Envelope true "business_id,business_type,web_location|" => "dynamic.info.lottery";
        REACTION: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/detail/reaction", Public Query None Plain Envelope false "web_location,id,offset|" => "dynamic.info.reaction";
        REPOST: POST "https://api.vc.bilibili.com/dynamic_repost/v1/dynamic_repost/repost", Action Form Body Plain Envelope true "|dynamic_id,content,extension" => "dynamic.operate.repost";
        RM_TOP: POST "https://api.bilibili.com/x/dynamic/feed/space/rm_top", Action Json Query Plain Envelope true "csrf|dyn_str" => "dynamic.operate.rm_top";
        SCHEDULE_DELETE: POST "https://api.vc.bilibili.com/dynamic_draft/v1/dynamic_draft/rm_draft", Action Form Body Plain Envelope true "|draft_id" => "dynamic.schedule.delete";
        SCHEDULE_LIST: GET "https://api.vc.bilibili.com/dynamic_draft/v1/dynamic_draft/get_drafts", Private Query None Plain Envelope true "|" => "dynamic.schedule.list";
        SCHEDULE_MODIFY: POST "https://api.vc.bilibili.com/dynamic_draft/v1/dynamic_draft/modify_draft", Action Form Body Plain Envelope true "|draft_id" => "dynamic.schedule.modify";
        SCHEDULE_PUBLISH_NOW: POST "https://api.vc.bilibili.com/dynamic_draft/v1/dynamic_draft/publish_now", Action Form Body Plain Envelope true "|draft_id" => "dynamic.schedule.publish_now";
        SEND_INSTANT: POST "https://api.bilibili.com/x/dynamic/feed/create/dyn", Action Json Query Wbi Envelope true "|content,scene,pics,topic" => "dynamic.send.instant";
        SEND_INSTANT_DRAW: POST "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/create_draw", Action Form Body Plain Envelope true "|biz,category,type,pictures,title,tags,description,content,from,up_choose_comment,extension,at_uids,at_control,setting" => "dynamic.send.instant_draw";
        SEND_INSTANT_TEXT: POST "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/create", Action Form Body Plain Envelope true "|dynamic_id,type,rid,content,extension,at_uids,ctrl" => "dynamic.send.instant_text";
        SEND_SCHEDULE: POST "https://api.vc.bilibili.com/dynamic_draft/v1/dynamic_draft/add_draft", Action Form Body Plain Envelope true "|type,publish_time,request" => "dynamic.send.schedule";
        SEND_SUB_CHECK: POST "https://api.bilibili.com/x/dynamic/feed/create/submit_check", Action Form Body Plain Envelope true "|" => "dynamic.send.sub_check";
        SEND_UPLOAD_IMG: POST "https://api.bilibili.com/x/dynamic/feed/draw/upload_bfs", Action Multipart Body Plain Envelope true "|biz,category,file_up" => "dynamic.send.upload_img";
        SET_TOP: POST "https://api.bilibili.com/x/dynamic/feed/space/set_top", Action Json Query Plain Envelope true "csrf|dyn_str" => "dynamic.operate.set_top";
    }
    emoji {
        ADD: POST "https://api.bilibili.com/x/emote/package/add", Action Form Body Plain Envelope true "|package_id,business,csrf" => "emoji.add";
        ALL: GET "https://api.bilibili.com/x/emote/setting/panel", Private Query None Plain Envelope true "business|" => "emoji.all";
        DETAIL: GET "https://api.bilibili.com/x/emote/package", Public Query None Plain Envelope false "business,ids|" => "emoji.detail";
        LIST: GET "https://api.bilibili.com/x/emote/user/panel/web", Public Query None Plain Envelope false "business|" => "emoji.list";
    }
    favorite_list {
        COLLECTED: GET "https://api.bilibili.com/x/v3/fav/folder/collected/list", Private Query None Plain Envelope true "pn,ps,up_mid|" => "favorite-list.info.collected";
        CONTENT_CLEAN: POST "https://api.bilibili.com/x/v3/fav/resource/clean", Action Form Body Plain Envelope true "|media_id" => "favorite-list.operate.content_clean";
        CONTENT_COPY: POST "https://api.bilibili.com/x/v3/fav/resource/copy", Action Form Body Plain Envelope true "|src_media_id,tar_media_id,mid,resources" => "favorite-list.operate.content_copy";
        CONTENT_MOVE: POST "https://api.bilibili.com/x/v3/fav/resource/move", Action Form Body Plain Envelope true "|src_media_id,tar_media_id,resources" => "favorite-list.operate.content_move";
        CONTENT_RM: POST "https://api.bilibili.com/x/v3/fav/resource/batch-del", Action Form Body Plain Envelope true "|media_id,resources" => "favorite-list.operate.content_rm";
        DELETE: POST "https://api.bilibili.com/x/v3/fav/folder/del", Action Form Body Plain Envelope true "|media_ids" => "favorite-list.operate.delete";
        INFO: GET "https://api.bilibili.com/x/v3/fav/folder/info", Public Query None Plain Envelope false "media_id|" => "favorite-list.info.info";
        LIST_ARTICLES: GET "https://api.bilibili.com/x/article/favorites/list/all", Private Query None Plain Envelope true "pn,ps|" => "favorite-list.info.list_articles";
        LIST_CONTENT_ID_LIST: GET "https://api.bilibili.com/x/v3/fav/resource/ids", Public Query None Plain Envelope false "media_id,platform|" => "favorite-list.info.list_content_id_list";
        LIST_COURSES: GET "https://api.bilibili.com/pugv/app/web/favorite/page", Private Query None Plain Envelope true "pn,ps,mid|" => "favorite-list.info.list_courses";
        LIST_NOTES: GET "https://api.bilibili.com/x/note/list", Private Query None Plain Envelope true "pn,ps|" => "favorite-list.info.list_notes", "user.info.all_notes";
        LIST_TOPICS: GET "https://app.bilibili.com/x/topic/web/fav/list", Private Query None Plain Envelope true "page_num,page_size|" => "favorite-list.info.list_topics";
        MODIFY: POST "https://api.bilibili.com/x/v3/fav/folder/edit", Action Form Body Plain Envelope true "|title,intro,privacy,cover,media_id" => "favorite-list.operate.modify";
        NEW: POST "https://api.bilibili.com/x/v3/fav/folder/add", Action Form Body Plain Envelope true "|title,intro,privacy,cover" => "favorite-list.operate.new";
    }
    game {
        COMMENT: GET "https://line1-h5-pc-api.biligame.com/game/comment/recommend", Public Query None Plain Envelope false "game_base_id|" => "game.info.comment";
        DETAIL: GET "https://line1-h5-pc-api.biligame.com/game/detail/content", Public Query None Plain Envelope false "game_base_id|" => "game.info.detail";
        INFO: GET "https://line1-h5-pc-api.biligame.com/game/detail/gameinfo", Public Query None Plain Envelope false "game_base_id|" => "game.info.info";
        RANK: GET "https://le3-api.game.bilibili.com/pc/game/ranking/page_ranking_list", Public Query None Plain Envelope false "ranking_type,page_num,page_size|" => "game.info.rank";
        SCORE: GET "https://line1-h5-pc-api.biligame.com/game/comment/summary", Public Query None Plain Envelope false "game_base_id|" => "game.info.score";
        START_TEST: GET "https://le3-api.game.bilibili.com/pc/game/ranking/page_start_test_list", Public Query None Plain Envelope false "x-fix-page-num,page_num,page_size|" => "game.info.start_test";
        UP: GET "https://line1-h5-pc-api.biligame.com/game/detail/account", Public Query None Plain Envelope false "game_base_id|" => "game.info.UP";
        VIDEOS: GET "https://line1-h5-pc-api.biligame.com/game/detail/get_video_v2", Public Query None Plain Envelope false "game_base_id|" => "game.info.videos";
        WIKI: GET "https://line1-h5-pc-api.biligame.com/game/detail/wiki", Public Query None Plain Envelope false "game_base_id|" => "game.info.wiki";
    }
    garb {
        COMMON_LIST: GET "https://api.bilibili.com/x/garb/v2/mall/partition/item/list", Public Query Query Plain Envelope false "group_id,part_id,sort_type,pn,ps,csrf|" => "garb.common.list";
        COMMON_SEARCH: GET "https://api.bilibili.com/x/garb/v2/mall/home/search", Public Query Query Plain Envelope false "key_word,pn,ps,csrf|" => "garb.common.search";
        DLC_BASIC: GET "https://api.bilibili.com/x/vas/dlc_act/act/basic", Public Query Query Plain Envelope false "act_id,csrf|" => "garb.dlc.basic";
        DLC_DETAIL: GET "https://api.bilibili.com/x/vas/dlc_act/lottery_home_detail", Public Query Query Plain Envelope false "act_id,lottery_id,csrf|" => "garb.dlc.detail";
        DLC_LIST: GET "https://api.bilibili.com/x/vas/dlc_act/act/list", Public Query Query Plain Envelope false "scene,site,csrf|" => "garb.dlc.list";
        GARB_DETAIL: GET "https://api.bilibili.com/x/garb/v2/mall/suit/detail", Public Query Query Plain Envelope false "item_id,csrf|" => "garb.garb.detail";
    }
    homepage {
        LINKS: GET "https://api.bilibili.com/x/web-show/res/locs", Public Query None Plain Envelope false "pf,ids|" => "homepage.info.links", "homepage.info.popularize";
        LIST_FOLDER: GET "https://api.bilibili.com/x/v3/fav/folder/list4navigate", Private Query None Plain Envelope true "web_location|" => "homepage.list.folder";
        LIST_RESOURCE: GET "https://api.bilibili.com/x/v3/fav/resource/list4navigate", Private Query None Plain Envelope true "web_location,platform,media_id|" => "homepage.list.resource";
        TOP_PHOTO: GET "https://api.bilibili.com/x/web-show/page/header", Public Query None Plain Envelope false "resource_id|" => "homepage.info.top_photo";
        VIDEOS: GET "https://api.bilibili.com/x/web-interface/wbi/index/top/feed/rcmd", Public Query None Wbi Envelope false "|" => "homepage.info.videos";
    }
    hot {
        BUZZWORDS: GET "https://api.bilibili.com/x/v2/dm/buzzword/list", Public Query None Plain Envelope false "type_id,pn,ps|" => "hot.buzzwords";
    }
    interactive_video {
        EDGE_INFO: GET "https://api.bilibili.com/x/stein/edgeinfo_v2", Public Query None Plain Envelope false "bvid,graph_version,edge_id|" => "interactive_video.info.edge_info";
        MARK_SCORE: POST "https://api.bilibili.com/x/stein/mark", Action Form Body Plain Envelope true "|mark,bvid" => "interactive_video.operate.mark_score";
        SAVESTORY: POST "https://api.bilibili.com/x/stein/graph/save", Action Form Body Plain Envelope true "|preview,data" => "interactive_video.operate.savestory";
        VIDEOLIST: GET "https://member.bilibili.com/x/vupre/web/archive/view", Private Query None Plain Envelope true "bvid|" => "interactive_video.info.videolist";
    }
    live {
        ADD_BLOCK: POST "https://api.live.bilibili.com/xlive/web-ucenter/v1/banned/AddSilentUser", Action Form Body Plain Envelope true "|room_id,tuid,mobile_app,hour,visit_id" => "live.operate.add_block";
        AREA_INFO: GET "https://api.live.bilibili.com/room/v1/Area/getList", Public Query None Plain Envelope false "|" => "live.info.area_info";
        BAG_LIST: GET "https://api.live.bilibili.com/xlive/web-room/v1/gift/bag_list", Private Query None Plain Envelope true "|" => "live.info.bag_list";
        BLACK_LIST: POST "https://api.live.bilibili.com/xlive/web-ucenter/v1/banned/GetSilentUserList", Private Form Body Plain Envelope true "|room_id,ps" => "live.info.black_list";
        CREATE_RESERVE: POST "https://api.bilibili.com/x/activity/up/reserve/create", Action Form Body Plain Envelope true "|type,title,live_plan_start_time,stime,from" => "live.operate.create_reserve";
        DAHANGHAI: GET "https://api.live.bilibili.com/xlive/app-room/v1/guardTab/topList", Public Query None Plain Envelope false "roomid,page,ruid,page_size|" => "live.info.dahanghai";
        DANMU_INFO: GET "https://api.live.bilibili.com/xlive/web-room/v1/index/getDanmuInfo", Public Query None Wbi Envelope false "id,type,web_location|" => "live.info.danmu_info";
        DEL_BLOCK: POST "https://api.live.bilibili.com/xlive/web-ucenter/v1/banned/DelSilentUser", Action Form Body Plain Envelope true "|room_id,tuid" => "live.operate.del_block";
        EMOTICONS: GET "https://api.live.bilibili.com/xlive/web-ucenter/v2/emoticon/GetEmoticons", Private Query None Plain Envelope true "platform,room_id|" => "live.info.emoticons";
        FANS_MEDAL_RANK: GET "https://api.live.bilibili.com/rankdb/v1/RoomRank/webMedalRank", Public Query None Plain Envelope false "roomid,ruid|" => "live.info.fans_medal_rank";
        FAN_MODEL: GET "https://api.live.bilibili.com/xlive/app-ucenter/v1/fansMedal/panel", Private Query None Plain Envelope true "roomId,page,target_id,pageSize|" => "live.info.fan_model";
        FOLLOWERS_LIVE_INFO: GET "https://api.live.bilibili.com/xlive/app-interface/v1/relation/liveAnchor", Public Query None Plain Envelope false "filterRule,need_recommend|" => "live.info.followers_live_info";
        FOLLOWERS_UNLIVE_INFO: GET "https://api.live.bilibili.com/xlive/app-interface/v1/relation/unliveAnchor", Private Query None Plain Envelope true "page,pagesize|" => "live.info.followers_unlive_info";
        GAONENGBANG: GET "https://api.live.bilibili.com/xlive/general-interface/v1/rank/getOnlineGoldRank", Public Query None Plain Envelope false "roomId,page,ruid,pageSize|" => "live.info.gaonengbang";
        GENERAL_INFO: GET "https://api.live.bilibili.com/xlive/fuxi-interface/general/half/initial", Private Query Query Plain Envelope true "actId,roomId,uid,csrf,csrf_token|" => "live.info.general_info";
        GIFT_COMMON: GET "https://api.live.bilibili.com/xlive/web-room/v1/giftPanel/giftData", Public Query None Plain Envelope false "room_id,platform,source,area_id,area_parent_id|" => "live.info.gift_common";
        GIFT_CONFIG: GET "https://api.live.bilibili.com/xlive/web-room/v1/giftPanel/giftConfig", Public Query None Plain Envelope false "room_id,platform,source,area_id,area_parent_id|" => "live.info.gift_config";
        GIFT_SPECIAL: GET "https://api.live.bilibili.com//xlive/web-room/v1/giftPanel/tabRoomGiftList", Public Query None Plain Envelope false "room_id,platform,source,tab_id,build,area_id,area_parent_id|" => "live.info.gift_special";
        HEARTBEAT_WEB: GET "https://live-trace.bilibili.com/xlive/rdata-interface/v1/heartbeat/webHeartBeat", Action Query None Plain Envelope false "pf,hb|" => "live.operate.heartbeat_web";
        LIVE_HISTORY: GET "https://api.live.bilibili.com/xlive/web-ucenter/v1/history/get_history_by_uid", Private Query None Plain Envelope true "|" => "live.info.live_history";
        LIVE_INFO: GET "https://api.live.bilibili.com/xlive/web-ucenter/user/live_info", Private Query None Plain Envelope true "|" => "live.info.live_info";
        POPULAR_TICKET: GET "https://api.live.bilibili.com/xlive/general-interface/v1/rank/getUserPopularTicketsNum", Private Query None Plain Envelope true "ruid,source|" => "live.info.popular_ticket";
        RECEIVE_REWARD: POST "https://api.live.bilibili.com/xlive/activity-interface/v2/spec-act/sep-guard/receive/awards", Action Form Body Plain Envelope true "|ruid,receive_type" => "live.operate.receive_reward";
        ROOM_INFO: GET "https://api.live.bilibili.com/xlive/web-room/v1/index/getInfoByRoom", Public Query None Plain Envelope false "room_id|" => "live.info.room_info";
        ROOM_PLAY_INFO: GET "https://api.live.bilibili.com/xlive/web-room/v1/index/getRoomPlayInfo", Public Query None Plain Envelope false "room_id|" => "live.info.room_play_info";
        ROOM_PLAY_INFO_V2: GET "https://api.live.bilibili.com/xlive/web-room/v2/index/getRoomPlayInfo", Public Query None Plain Envelope false "room_id,protocol,format,codec,qn,platform,ptype|" => "live.info.room_play_info_v2";
        ROOM_PLAY_URL: GET "https://api.live.bilibili.com/xlive/web-room/v1/playUrl/playUrl", Public Query None Plain Envelope false "cid,platform,qn,https_url_req,ptype|" => "live.info.room_play_url";
        SEND_DANMAKU: POST "https://api.live.bilibili.com/msg/send", Action Form Body Plain Envelope true "|roomid,color,fontsize,mode,msg,rnd,bubble,reply_mid,dm_type,emoticonOptions" => "live.operate.send_danmaku", "live.operate.send_emoticon";
        SEND_GIFT_FROM_BAG: POST "https://api.live.bilibili.com/xlive/revenue/v1/gift/sendBag", Spending Form Body Plain Envelope true "|uid,bag_id,gift_id,gift_num,platform,send_ruid,storm_beat_id,price,biz_code,biz_id,ruid" => "live.operate.send_gift_from_bag";
        SEND_GIFT_GOLD: POST "https://api.live.bilibili.com/xlive/revenue/v1/gift/sendGold", Spending Form Body Plain Envelope true "|uid,gift_id,ruid,send_ruid,gift_num,coin_type,bag_id,platform,biz_code,biz_id,rnd,storm_beat_id,price,visit_id" => "live.operate.send_gift_gold";
        SEND_GIFT_SILVER: POST "https://api.live.bilibili.com/xlive/revenue/v1/gift/sendSilver", Spending Form Body Plain Envelope true "|uid,gift_id,ruid,send_ruid,gift_num,coin_type,bag_id,platform,biz_code,biz_id,rnd,storm_beat_id,price,visit_id" => "live.operate.send_gift_silver";
        SEND_POPULAR_TICKET: POST "https://api.live.bilibili.com/xlive/general-interface/v1/rank/popularRankFreeScoreIncr", Spending Form Body Plain Envelope true "|ruid,visit_id" => "live.operate.send_popular_ticket";
        SEVEN_RANK: GET "https://api.live.bilibili.com/rankdb/v1/RoomRank/webSevenRank", Public Query None Plain Envelope false "roomid,ruid|" => "live.info.seven_rank";
        SIGN_UP_DAHANGHAI: POST "https://api.live.bilibili.com/xlive/activity-interface/v2/userTask/UserTaskSignUp", Spending Form Body Plain Envelope true "|task_id,uid" => "live.operate.sign_up_dahanghai";
        START: POST "https://api.live.bilibili.com/room/v1/Room/startLive", Action Form Body App Envelope true "|room_id,platform,area_v2" => "live.info.start";
        STOP: POST "https://api.live.bilibili.com/room/v1/Room/stopLive", Action Form Body App Envelope true "|room_id,platform" => "live.info.stop";
        UPDATE_NEWS: POST "https://api.live.bilibili.com/xlive/app-blink/v1/index/updateRoomNews", Action Form Body Plain Envelope true "|roomId,uid,content,csrf,csrf_token" => "live.info.update_news";
        USER_GUARDS: GET "https://api.live.bilibili.com/xlive/web-ucenter/user/guards", Private Query None Plain Envelope true "page,page_size|" => "live.info.user_guards";
        USER_INFO: GET "https://api.live.bilibili.com/xlive/web-ucenter/user/get_user_info", Private Query None Plain Envelope true "|" => "live.info.user_info";
        USER_INFO_IN_ROOM: GET "https://api.live.bilibili.com/xlive/web-room/v1/index/getInfoByUser", Private Query None Plain Envelope true "room_id|" => "live.info.user_info_in_room";
    }
    live_area {
        LIST: GET "https://api.live.bilibili.com/xlive/web-interface/v1/second/getList", Public Query None Wbi Envelope false "platform,parent_area_id,area_id,page,sort_type|" => "live-area.info.list";
    }
    login {
        PASSWORD_CAPTCHA: GET "https://passport.bilibili.com/x/passport-login/captcha", Session Query None Plain Envelope false "|" => "login.password.captcha";
        PASSWORD_GET_TOKEN: GET "https://passport.bilibili.com/x/passport-login/web/key", Session Query None Plain Envelope false "|" => "login.password.get_token";
        PASSWORD_LOGIN: POST "https://passport.bilibili.com/x/passport-login/web/login", Session Form None Plain Envelope false "|username,password,keep,key,token,challenge,validate,seccode" => "login.password.login";
        QRCODE_OLD_GET_EVENTS: POST "https://passport.bilibili.com/qrcode/getLoginInfo", Session Form None Plain Envelope false "|oauthKey" => "login.qrcode.old.get_events";
        QRCODE_OLD_GET_QRCODE_AND_TOKEN: GET "https://passport.bilibili.com/qrcode/getLoginUrl", Session Query None Plain Envelope false "|" => "login.qrcode.old.get_qrcode_and_token";
        QRCODE_TV_GET_EVENTS: POST "https://passport.bilibili.com/x/passport-tv-login/qrcode/poll", Session Form None App Envelope false "|appkey,sign,ts,local_id,auth_code" => "login.qrcode.tv.get_events";
        QRCODE_TV_GET_QRCODE_AND_AUTH_CODE: POST "https://passport.bilibili.com/x/passport-tv-login/qrcode/auth_code", Session Form None App Envelope false "|ts,local_id" => "login.qrcode.tv.get_qrcode_and_auth_code";
        QRCODE_WEB_GET_EVENTS: GET "https://passport.bilibili.com/x/passport-login/web/qrcode/poll", Session Query None Plain Envelope false "qrcode_key,source|" => "login.qrcode.web.get_events";
        QRCODE_WEB_GET_QRCODE_AND_TOKEN: GET "https://passport.bilibili.com/x/passport-login/web/qrcode/generate?source=main-fe-header", Session Query None Plain Envelope false "|" => "login.qrcode.web.get_qrcode_and_token";
        SAFECENTER_CAPTCHA: POST "https://passport.bilibili.com/x/safecenter/captcha/pre", Session Form None Plain Envelope false "|" => "login.safecenter.captcha";
        SAFECENTER_CHECK_INFO: GET "https://api.bilibili.com/x/safecenter/user/info", Session Query None Plain Envelope false "tmp_code|" => "login.safecenter.check_info";
        SAFECENTER_GET_COOKIES: POST "https://passport.bilibili.com/x/passport-login/web/exchange_cookie", Session Form None Plain Envelope false "|code,go_url" => "login.safecenter.get_cookies";
        SAFECENTER_GET_EXCHANGE: POST "https://passport.bilibili.com/x/safecenter/login/tel/verify", Session Form None Plain Envelope false "|type,code,tmp_code,request_id,captcha_key" => "login.safecenter.get_exchange";
        SAFECENTER_GET_EXCHANGE_NO_REQUEST_ID: POST "https://passport.bilibili.com/x/safecenter/sec/verify", Session Form None Plain Envelope false "|verify_type,code,tmp_code,captcha_key" => "login.safecenter.get_exchange_no_request_id";
        SAFECENTER_SEND: POST "https://passport.bilibili.com/x/safecenter/common/sms/send", Session Form None Plain Envelope false "|sms_type,tmp_code,gee_challenge,gee_gt,gee_seccode,gee_validate,recaptcha_token" => "login.safecenter.send";
        SMS_LOGIN: POST "https://passport.bilibili.com/x/passport-login/web/login/sms", Session Form None Plain Envelope false "|tel,cid,code,source,captcha_key,keep,go_url" => "login.sms.login";
        SMS_SEND: POST "https://passport.bilibili.com/x/passport-login/web/sms/send", Session Form None Plain Envelope false "|tel,cid,source,token,challenge,validate,seccode" => "login.sms.send";
    }
    manga {
        ADD_FAVORITE: POST "https://manga.bilibili.com/twirp/bookshelf.v1.Bookshelf/AddFavorite", Action Json Body Plain Envelope true "device,platform,nov|comic_ids" => "manga.operate.add_favorite";
        DEL_FAVORITE: POST "https://manga.bilibili.com/twirp/bookshelf.v1.Bookshelf/DeleteFavorite", Action Json Body Plain Envelope true "device,platform,nov|comic_ids" => "manga.operate.del_favorite";
        DETAIL: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/ComicDetail", Public Json None Plain Envelope false "device,platform,nov|comic_id" => "manga.info.detail";
        EPISODE_IMAGES: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/GetImageIndex", Public Json None Plain Envelope false "device,platform,nov|ep_id" => "manga.info.episode_images";
        EPISODE_INFO: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/GetEpisode", Public Json None Plain Envelope false "device,platform,nov|id" => "manga.info.episode_info";
        FOLLOWED_MANGA: POST "https://manga.bilibili.com/twirp/bookshelf.v1.Bookshelf/ListFavorite", Private Json None Plain Envelope true "device,platform,nov|page_num,page_size,order,wait_free" => "manga.info.followed_manga";
        HOME_RECOMMEND: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/HomeRecommend", Public Json None Plain Envelope false "device,platform,nov|seed,page_num" => "manga.info.home_recommend";
        IMAGE_TOKEN: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/ImageToken", Action Json None Plain Envelope false "device,platform,nov|urls,m1" => "manga.info.image_token";
        INDEX: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/ClassPage", Public Json None Plain Envelope false "device,platform,nov|area_id,style_id,is_finish,order,page_num,page_size,is_free" => "manga.info.index";
        INDEX_PARAMS: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/AllLabel", Public Json None Plain Envelope false "|device,platform,nov" => "manga.info.index_params";
        UPDATE: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/GetDailyPush", Public Json None Plain Envelope false "device,platform,nov|date,page_num,page_size" => "manga.info.update";
    }
    music {
        DETAIL: GET "https://api.bilibili.com/x/copyright-music-publicity/bgm/detail", Public Query None Plain Envelope false "music_id|" => "music.info.detail";
        VIDEO_RECOMMEND_LIST: GET "https://api.bilibili.com/x/copyright-music-publicity/bgm/recommend_list", Public Query None Plain Envelope false "music_id|" => "music.info.video_recommend_list";
    }
    note {
        PRIVATE_DETAIL: GET "https://api.bilibili.com/x/note/info", Private Query None Plain Envelope true "oid,oid_type,note_id|" => "note.private.detail";
        PUBLIC_DETAIL: GET "https://api.bilibili.com/x/note/publish/info", Public Query None Plain Envelope false "cvid|" => "note.public.detail";
        UPLOAD_IMG: POST "https://api.bilibili.com/x/note/image/upload", Action Multipart Body Plain Envelope true "|file" => "note.operate.upload_img";
    }
    opus {
        DETAIL: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/opus/detail", Public Query None Plain Envelope false "timezone_offset,id|" => "opus.info.detail";
        SIMPLE_ACTION: POST "https://api.bilibili.com/x/community/cosmo/interface/simple_action", Action Json Query Plain Envelope true "|meta,entity,action" => "opus.operate.simple_action";
    }
    rank {
        HISTORY_POPULAR: GET "https://api.bilibili.com/x/web-interface/popular/precious", Public Query None Wbi Envelope false "page_size,page,web_location|" => "rank.info.history_popular";
        HOT: GET "https://api.bilibili.com/x/web-interface/popular", Public Query None Wbi Envelope false "ps,pn,web_location|" => "rank.info.hot";
        LIVE_ENERGY_USER_RANK: GET "https://api.live.bilibili.com/xlive/general-interface/v1/rank/getFeedingMonthlyRankEnergy", Public Query None Plain Envelope false "date,page,page_size|" => "rank.info.live_energy_user_rank";
        LIVE_HOT_RANK: GET "https://api.live.bilibili.com/xlive/web-interface/v1/index/getHotRankList", Public Query None Plain Envelope false "|" => "rank.info.live_hot_rank";
        LIVE_MEDAL_LEVEL_RANK: GET "https://api.live.bilibili.com/xlive/general-interface/v1/Rank/GetTotalMedalLevelRank", Public Query None Plain Envelope false "page,page_size|" => "rank.info.live_medal_level_rank";
        LIVE_SAILING_RANK: GET "https://api.live.bilibili.com/room/v2/Index/getNewRankTop?type=guard", Public Query None Plain Envelope false "type|" => "rank.info.live_sailing_rank";
        LIVE_WEB_TOP: GET "https://api.live.bilibili.com/rankdb/v1/Rank2018/getWebTop", Public Query None Plain Envelope false "type,page,page_size,is_trend|" => "rank.info.live_web_top";
        MANGA_RANK: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/GetRankInfo", Public Json None Plain Envelope false "device,platform|id" => "rank.info.manga_rank";
        MANGA_RANK_TYPE: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/ListRank", Public Json None Plain Envelope false "|device,platform" => "rank.info.manga_rank_type";
        MUSIC_WEEKLY_CONTENT: GET "https://api.bilibili.com/x/copyright-music-publicity/toplist/music_list", Public Query None Plain Envelope false "list_id|" => "rank.info.music_weekly_content";
        MUSIC_WEEKLY_DETAILS: GET "https://api.bilibili.com/x/copyright-music-publicity/toplist/detail", Public Query None Plain Envelope false "list_id|" => "rank.info.music_weekly_details";
        MUSIC_WEEKLY_SERIES: GET "https://api.bilibili.com/x/copyright-music-publicity/toplist/all_period", Public Query None Plain Envelope false "list_type|" => "rank.info.music_weekly_series";
        PGC_RANKING: GET "https://api.bilibili.com/pgc/web/rank/list", Public Query None Wbi Envelope false "day,season_type,web_location|" => "rank.info.pgc_ranking";
        PLAYLET_RANK_INFO: POST "https://api.bilibili.com/pgc/activity/rank/ugc/playlet/queryInfo", Public Json None Plain Envelope false "|phaseID" => "rank.info.playlet_rank_info";
        PLAYLET_RANK_PHASE: POST "https://api.bilibili.com/pgc/activity/rank/ugc/playlet/queryList", Public Json None Plain Envelope false "|" => "rank.info.playlet_rank_phase";
        SUBSCRIBE: POST "https://api.bilibili.com/x/copyright-music-publicity/toplist/subscribe/update", Action Form Body Plain Envelope true "|list_id,state" => "rank.operate.subscribe";
        V2_RANKING: GET "https://api.bilibili.com/x/web-interface/ranking/v2", Public Query None Wbi Envelope false "rid,type,web_location|" => "rank.info.v2_ranking";
        VIP_RANK: GET "https://api.bilibili.com/x/vip/vip_center/hotlist?=279", Public Query None Plain Envelope false "rank_id|" => "rank.info.VIP_rank";
        WEEKLY_DETAILS: GET "https://api.bilibili.com/x/web-interface/popular/series/one", Public Query None Wbi Envelope false "number,web_location|" => "rank.info.weekly_details";
        WEEKLY_SERIES: GET "https://api.bilibili.com/x/web-interface/popular/series/list", Public Query None Wbi Envelope false "web_location|" => "rank.info.weekly_series";
    }
    search {
        APP_HOT_SEARCH_KEYWORDS: GET "https://app.bilibili.com/x/v2/search/trending/ranking?limit=30", Public Query None Plain Envelope false "limit|" => "search.search.app_hot_search_keywords";
        CHANNEL: GET "https://api.bilibili.com/x/web-interface/web/channel/search", Public Query None Plain Envelope false "page,page_size,keyword|" => "search.search.channel";
        CHEESE: GET "https://api.bilibili.com/pugv/app/web/seasonSeek?classification_id=-1", Public Query None Plain Envelope false "page,page_size,word,sort_type|" => "search.search.cheese";
        DEFAULT_SEARCH_KEYWORD: GET "https://api.bilibili.com/x/web-interface/wbi/search/default", Public Query None Plain Envelope false "|" => "search.search.default_search_keyword";
        GAME: GET "https://line1-h5-pc-api.biligame.com/game/wiki/search", Public Query None Plain Envelope false "keyword|" => "search.search.game";
        HOT_SEARCH_KEYWORDS: GET "https://s.search.bilibili.com/main/hotword", Public Query None Plain Envelope false "|" => "search.search.hot_search_keywords";
        MANGA: POST "https://manga.bilibili.com/twirp/comic.v1.Comic/Search?device=pc&platform=web", Private Json None Plain Envelope true "|key_word,page_num,page_size" => "search.search.manga";
        SUGGEST: GET "https://s.search.bilibili.com/main/suggest", Public Query None Plain Envelope false "|" => "search.search.suggest";
        WEB_SEARCH: GET "https://api.bilibili.com/x/web-interface/wbi/search/all/v2", Public Query None Plain Envelope false "keyword,page|" => "search.search.web_search";
        WEB_SEARCH_BY_TYPE: GET "https://api.bilibili.com/x/web-interface/wbi/search/type", Public Query None Plain Envelope false "keyword,search_type,page|" => "search.search.web_search_by_type";
    }
    session {
        AT: GET "https://api.bilibili.com/x/msgfeed/at", Action Query None Plain Envelope true "|" => "session.session.at";
        FETCH: GET "https://api.vc.bilibili.com/svr_sync/v1/svr_sync/fetch_session_msgs", Private Query None Wbi Envelope true "talker_id,session_type,begin_seqno|" => "session.session.fetch";
        GET: GET "https://api.vc.bilibili.com/session_svr/v1/session_svr/get_sessions", Private Query None Plain Envelope true "session_type,group_fold,unfollow_fold,sort_rule,build,mobi_app|" => "session.session.get";
        GET_SESSION_DETAIL: GET "https://api.vc.bilibili.com/session_svr/v1/session_svr/session_detail", Private Query None Plain Envelope true "talker_id,session_type|" => "session.session.get_session_detail";
        LIKES: GET "https://api.bilibili.com/x/msgfeed/like", Action Query None Plain Envelope true "|" => "session.session.likes";
        NEW: GET "https://api.vc.bilibili.com/session_svr/v1/session_svr/new_sessions", Private Query None Plain Envelope true "begin_ts|" => "session.session.new";
        REPLIES: GET "https://api.bilibili.com/x/msgfeed/reply", Action Query None Plain Envelope true "|" => "session.session.replies";
        SEND_MSG: POST "https://api.vc.bilibili.com/web_im/v1/web_im/send_msg", Action Form Body Wbi Envelope true "sender_uid,receiver_id|msg[sender_uid],msg[receiver_id],msg[receiver_type],msg[msg_type],msg[msg_status],msg[content]" => "session.operate.send_msg";
        SESSION_SETTINGS: GET "https://api.vc.bilibili.com/link_setting/v1/link_setting/get", Private Query None Plain Envelope true "|" => "session.session.session_settings";
        SYSTEM_MSG: GET "https://message.bilibili.com/x/sys-msg/query_user_notify", Action Query None Plain Envelope true "page_size|" => "session.session.system_msg";
        UNREAD: GET "https://api.bilibili.com/x/msgfeed/unread", Private Query None Plain Envelope true "|" => "session.session.unread";
    }
    show {
        BUYER_INFO: GET "https://show.bilibili.com/api/ticket/buyer/list", Private Query None Plain Ticket true "|" => "show.info.buyer_info";
        GET: GET "https://show.bilibili.com/api/ticket/project/get", Public Query None Plain Ticket false "id,project_id,version|" => "show.info.get";
        ORDER: POST "https://show.bilibili.com/api/ticket/order/createV2", Spending Json None Plain Ticket true "project_id|" => "show.operate.order";
        TOKEN: POST "https://show.bilibili.com/api/ticket/order/prepare", Spending Json None Plain Ticket true "|project_id,screen_id,sku_id" => "show.info.token";
    }
    topic {
        ADD_FAVORITE: POST "https://app.bilibili.com/x/topic/fav/sub/add", Action Form Body Plain Envelope true "|topic_id" => "topic.operate.add_favorite";
        CANCEL_FAVORITE: POST "https://app.bilibili.com/x/topic/fav/sub/cancel", Action Form Body Plain Envelope true "|topic_id" => "topic.operate.cancel_favorite";
        CARDS: GET "https://app.bilibili.com/x/topic/web/details/cards", Public Query None Plain Envelope false "topic_id,page_size,sort_by,source,offset|" => "topic.info.cards";
        DYNAMIC_PAGE_TOPICS: GET "https://app.bilibili.com/x/topic/web/dynamic/rcmd", Public Query None Plain Envelope false "page_size|" => "topic.info.dynamic_page_topics";
        INFO: GET "https://app.bilibili.com/x/topic/web/details/top", Public Query None Plain Envelope false "topic_id|" => "topic.info.info";
        LIKE: POST "https://app.bilibili.com/x/topic/like", Action Form Body Plain Envelope true "|topic_id,action,business,up_mid" => "topic.operate.like";
        SEARCH: GET "https://app.bilibili.com/x/topic/pub/search", Public Query None Plain Envelope false "keywords,keyword,page_num,page_size,content,upload_id|" => "topic.info.search";
    }
    toview {
        ADD: POST "https://api.bilibili.com/x/v2/history/toview/add", Action Form Body Plain Envelope true "|aid,csrf" => "toview.operate.add";
        CLEAR: POST "https://api.bilibili.com/x/v2/history/toview/clear", Action Form Body Plain Envelope true "|csrf" => "toview.operate.clear";
        DEL: POST "https://api.bilibili.com/x/v2/history/toview/del", Action Form Body Plain Envelope true "|aid,viewed" => "toview.operate.del";
        LIST: GET "https://api.bilibili.com/x/v2/history/toview", Private Query None Plain Envelope true "|" => "toview.info.list";
    }
    user {
        ALBUM: GET "https://api.vc.bilibili.com/link_draw/v1/doc/doc_list", Public Query None Plain Envelope false "uid,page_size,page_num,biz|" => "user.info.album";
        ALL_FOLLOWINGS: GET "https://api.bilibili.com/x/web-interface/attentions", Private Query None Plain Envelope true "mid|" => "user.info.all_followings";
        ARTICLE: GET "https://api.bilibili.com/x/space/wbi/article", Public Query None Wbi Envelope false "mid,ps,pn,sort,web_location|" => "user.info.article";
        ARTICLE_LISTS: GET "https://api.bilibili.com/x/article/up/lists", Public Query None Plain Envelope false "mid,sort|" => "user.info.article_lists";
        AUDIO: GET "https://api.bilibili.com/audio/music-service/web/song/upper", Public Query None Plain Envelope false "uid,ps,pn,order|" => "user.info.audio";
        BANGUMI: GET "https://api.bilibili.com/x/space/bangumi/follow/list", Public Query None Plain Envelope false "vmid,pn,ps,type,follow_status|" => "user.info.bangumi";
        CHANNEL_LIST: GET "https://api.bilibili.com/x/polymer/web-space/seasons_series_list", Public Query None Plain Envelope false "mid,page_num,page_size|" => "user.info.channel_list";
        CHANNEL_SERIES_ADD_CHANNEL_AIDS_SERIES: POST "https://api.bilibili.com/x/series/series/addArchives", Action Form Body Plain Envelope true "|mid,series_id,aids" => "user.channel_series.add_channel_aids_series";
        CHANNEL_SERIES_CREATE: POST "https://api.bilibili.com/x/series/series/createAndAddArchives", Action Form Body Plain Envelope true "|mid,aids,name,keywords,description" => "user.channel_series.create";
        CHANNEL_SERIES_DEL_CHANNEL_AIDS_SERIES: POST "https://api.bilibili.com/x/series/series/delArchives", Action Form Body Plain Envelope true "|mid,series_id,aids" => "user.channel_series.del_channel_aids_series";
        CHANNEL_SERIES_DEL_CHANNEL_SERIES: POST "https://api.bilibili.com/x/series/series/delete", Action Form Body Plain Envelope true "|" => "user.channel_series.del_channel_series";
        CHANNEL_SERIES_INFO: GET "https://api.bilibili.com/x/series/series", Public Query None Plain Envelope false "series_id|" => "user.channel_series.info";
        CHANNEL_SERIES_SEASON_INFO: GET "https://api.bilibili.com/x/space/fav/season/list", Public Query None Plain Envelope false "season_id|" => "user.channel_series.season_info";
        CHANNEL_VIDEO_SEASON: GET "https://api.bilibili.com/x/polymer/web-space/seasons_archives_list", Public Query None Plain Envelope false "mid,season_id,sort_reverse,page_num,page_size|" => "user.info.channel_video_season";
        CHANNEL_VIDEO_SERIES: GET "https://api.bilibili.com/x/series/archives", Public Query None Plain Envelope false "mid,series_id,pn,ps|" => "user.info.channel_video_series";
        CREATE_SUBSCRIBE_GROUP: POST "https://api.bilibili.com/x/relation/tag/create", Action Form Body Plain Envelope true "|tag" => "user.operate.create_subscribe_group";
        DEL_SUBSCRIBE_GROUP: POST "https://api.bilibili.com/x/relation/tag/del", Action Form Body Plain Envelope true "|tagid" => "user.operate.del_subscribe_group";
        DYNAMIC: GET "https://api.vc.bilibili.com/dynamic_svr/v1/dynamic_svr/space_history", Public Query None Plain Envelope false "host_uid,offset_dynamic_id,need_top|" => "user.info.dynamic";
        DYNAMIC_NEW: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/feed/space", Public Query None Wbi Envelope false "host_mid,offset,timezone_offset,features,x-bili-device-req-json,x-bili-web-req-json|" => "user.info.dynamic_new";
        EDIT_MY_INFO: POST "https://api.bilibili.com/x/member/web/update", Action Form Body Plain Envelope true "|birthday,sex,uname,usersign" => "user.info.edit_my_info";
        ELEC_USER_MONTHLY: GET "https://api.bilibili.com/x/ugcpay-rank/elec/month/up", Private Query None Plain Envelope true "up_mid|" => "user.info.elec_user_monthly";
        EVENTS: GET "https://member.bilibili.com/x2/creative/h5/calendar/event", Private Query None Plain Envelope true "ts|" => "user.info.events";
        EXP_LOG: GET "https://api.bilibili.com/x/member/web/exp/log", Private Query None Plain Envelope true "|" => "user.info.exp_log";
        FOLLOWERS: GET "https://api.bilibili.com/x/relation/followers", Private Query None Plain Envelope true "vmid,ps,pn,order|" => "user.info.followers";
        FOLLOWINGS: GET "https://api.bilibili.com/x/relation/followings", Private Query None Plain Envelope true "vmid,ps,pn,order,order_type|" => "user.info.followings", "user.info.all_followings2";
        GET_BLACK_LIST: GET "https://api.bilibili.com/x/relation/blacks", Private Query None Plain Envelope true "pn,ps|" => "user.info.get_black_list";
        GET_COINS: GET "https://account.bilibili.com/site/getCoin", Private Query None Plain Envelope true "|" => "user.info.get_coins";
        GET_FRIENDS: GET "https://api.bilibili.com/x/relation/friends", Private Query None Plain Envelope true "|" => "user.info.get_friends";
        GET_SAME_FOLLOWINGS: GET "https://api.bilibili.com/x/relation/same/followings", Private Query None Plain Envelope true "vmid,pn,ps|" => "user.info.get_same_followings";
        GET_SPECIAL_FOLLOWINGS: GET "https://api.bilibili.com/x/relation/tag/special", Private Query None Plain Envelope true "pn,ps|" => "user.info.get_special_followings";
        GET_USER_IN_WHICH_SUBSCRIBE_GROUPS: GET "https://api.bilibili.com/x/relation/tag/user", Private Query None Plain Envelope true "fid|" => "user.info.get_user_in_which_subscribe_groups";
        GET_WHISPER_FOLLOWINGS: GET "https://api.bilibili.com/x/relation/whispers", Private Query None Plain Envelope true "pn,ps|" => "user.info.get_whisper_followings";
        HISTORY: GET "https://api.bilibili.com/x/v2/history", Private Query None Plain Envelope true "pn,ps|" => "user.info.history";
        HISTORY_NEW: GET "https://api.bilibili.com/x/web-interface/history/cursor", Private Query None Plain Envelope true "type,view_at,business,max,ps|" => "user.info.history_new";
        INFO: GET "https://api.bilibili.com/x/space/wbi/acc/info", Public Query None Wbi Envelope false "mid,w_webid|" => "user.info.info", "user.info.live";
        JURY: GET "https://api.bilibili.com/x/credit/v2/jury/jury", Private Query None Plain Envelope true "|" => "user.info.jury";
        LOGIN_LOG: GET "https://api.bilibili.com/x/member/web/login/log", Private Query None Plain Envelope true "|" => "user.info.login_log";
        MASTERPIECE: GET "https://api.bilibili.com/x/space/masterpiece", Public Query None Plain Envelope false "vmid|" => "user.info.masterpiece";
        MEDIA_LIST: GET "https://api.bilibili.com/x/v2/medialist/resource/list", Public Query None Wbi Envelope false "mobi_app,type,biz_id,oid,otype,ps,direction,desc,sort_field,tid,with_current|" => "user.info.media_list";
        MODIFY: POST "https://api.bilibili.com/x/relation/modify", Action Form Body Plain Envelope true "|fid,act,re_src" => "user.operate.modify";
        MORAL_LOG: GET "https://api.bilibili.com/x/member/web/moral/log", Private Query None Plain Envelope true "|" => "user.info.moral_log";
        MY_INFO: GET "https://api.bilibili.com/x/space/myinfo", Private Query None Plain Envelope true "|" => "user.info.my_info";
        NAME_TO_UID: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/name-to-uid", Public Query None Plain Envelope false "names|" => "user.info.name_to_uid";
        OPUS: GET "https://api.bilibili.com/x/polymer/web-dynamic/v1/opus/feed/space", Public Query None Wbi Envelope false "host_mid,page,offset,type,web_location,w_webid|" => "user.info.opus";
        OVERVIEW: GET "https://api.bilibili.com/x/space/navnum", Public Query None Plain Envelope false "mid,jsonp|" => "user.info.overview";
        PUBLIC_NOTES: GET "https://api.bilibili.com/x/note/publish/list/user", Private Query None Plain Envelope true "pn,ps|" => "user.info.public_notes";
        PUGV: GET "https://api.bilibili.com/pugv/app/web/season/page", Public Query None Plain Envelope false "mid|" => "user.info.pugv";
        RELATION: GET "https://api.bilibili.com/x/space/wbi/acc/relation", Private Query None Wbi Envelope true "mid|" => "user.info.relation";
        RELATION_STAT: GET "https://api.bilibili.com/x/relation/stat", Public Query None Plain Envelope false "vmid|" => "user.info.relation_stat";
        RENAME_SUBSCRIBE_GROUP: POST "https://api.bilibili.com/x/relation/tag/update", Action Form Body Plain Envelope true "|tagid,name" => "user.operate.rename_subscribe_group";
        RESERVATION: GET "https://api.bilibili.com/x/space/reservation", Public Query None Wbi Envelope false "vmid|" => "user.info.reservation";
        SELF_SUBSCRIBE_GROUP: GET "https://api.bilibili.com/x/relation/tags", Private Query None Plain Envelope true "|" => "user.info.self_subscribe_group";
        SET_SPACE_NOTICE: POST "https://api.bilibili.com/x/space/notice/set", Action Form Body Plain Envelope true "|notice,csrf" => "user.operate.set_space_notice";
        SET_USER_SUBSCRIBE_GROUP: POST "https://api.bilibili.com/x/relation/tags/addUsers", Action Form Body Plain Envelope true "|fids,tagids" => "user.operate.set_user_subscribe_group";
        SPACE_NOTICE: GET "https://api.bilibili.com/x/space/notice", Public Query None Plain Envelope false "mid|" => "user.info.space_notice";
        TOP_FOLLOWERS: GET "https://member.bilibili.com/x/web/data/fan", Private Query None Plain Envelope true "t|" => "user.info.top_followers";
        UPLIKEIMG: GET "https://api.bilibili.com/x/web-interface/view/uplikeimg", Private Query None Plain Envelope true "aid,vmid|" => "user.info.uplikeimg";
        UPOWER_QA_DETAIL: GET "https://api.bilibili.com/x/upower/qa/info", Private Query None Plain Envelope true "qa_id,t|" => "user.info.upower_qa_detail";
        UPOWER_QA_LIST: GET "https://api.bilibili.com/x/upower/qa/list", Private Query None Plain Envelope true "up_mid,anchor,privilege_type,fans_filter,up_filter,ps,t|" => "user.info.upower_qa_list";
        UPSTAT: GET "https://api.bilibili.com/x/space/upstat", Public Query None Plain Envelope false "mid|" => "user.info.upstat";
        USER_MEDAL: GET "https://api.live.bilibili.com/xlive/web-ucenter/user/MedalWall", Private Query None Plain Envelope true "target_id|" => "user.info.user_medal";
        USER_TAG: GET "https://api.bilibili.com/x/space/tag/sub/list", Public Query None Plain Envelope false "vmid,pn,ps|" => "user.info.user_tag";
        USER_TOP_VIDEOS: GET "https://api.bilibili.com/x/space/top/arc", Public Query None Plain Envelope false "vmid|" => "user.info.user_top_videos";
        VIDEO: GET "https://api.bilibili.com/x/space/wbi/arc/search", Public Query None Wbi Envelope false "mid,ps,tid,pn,keyword,w_webid|" => "user.info.video";
    }
    video {
        ADD_TAG: POST "https://api.bilibili.com/x/tag/archive/add", Action Form Body Plain Envelope true "|aid,tag_name" => "video.operate.add_tag";
        AI_CONCLUSION: GET "https://api.bilibili.com/x/web-interface/view/conclusion/get", Public Query None Wbi Envelope false "aid,bvid,cid,up_mid|" => "video.info.ai_conclusion";
        APPEAL: POST "https://api.bilibili.com/x/web-interface/appeal/v2/submit", Action Form Body Plain Envelope true "|aid,tid,desc,attach" => "video.operate.appeal";
        CHARGERS: GET "https://api.bilibili.com/x/web-interface/elec/show", Public Query None Plain Envelope false "aid,bvid,mid|" => "video.info.chargers";
        CID_INFO: GET "https://hd.biliplus.com/api/cidinfo", Public Query None Plain Envelope false "cid|" => "video.info.cid_info";
        DANMAKU_GET_DANMAKU: GET "https://api.bilibili.com/x/v2/dm/wbi/web/seg.so", Public Query None Wbi Bytes false "oid,type,segment_index,pid|" => "video.danmaku.get_danmaku";
        DANMAKU_GET_HISTORY_DANMAKU: GET "https://api.bilibili.com/x/v2/dm/web/history/seg.so", Private Query None Plain Bytes true "oid,type,date|" => "video.danmaku.get_history_danmaku";
        DANMAKU_GET_HISTORY_DANMAKU_INDEX: GET "https://api.bilibili.com/x/v2/dm/history/index", Private Query None Plain Envelope true "oid,type,month|" => "video.danmaku.get_history_danmaku_index";
        DANMAKU_HAS_LIKED_DANMAKU: GET "https://api.bilibili.com/x/v2/dm/thumbup/stats", Private Query None Plain Envelope true "oid,ids|" => "video.danmaku.has_liked_danmaku";
        DANMAKU_LIKE_DANMAKU: POST "https://api.bilibili.com/x/v2/dm/thumbup/add", Action Form Body Plain Envelope true "|dmid,oid,op,platform" => "video.danmaku.like_danmaku";
        DANMAKU_RECALL: GET "https://api.bilibili.com/x/dm/recall", Action Query Query Plain Envelope true "dmid,cid,csrf|" => "video.danmaku.recall";
        DANMAKU_SEND_DANMAKU: POST "https://api.bilibili.com/x/v2/dm/post", Action Form Body Plain Envelope true "|type,oid,msg,bvid,progress,color,fontsize,pool,mode,plat" => "video.danmaku.send_danmaku";
        DANMAKU_SNAPSHOT: GET "https://api.bilibili.com/x/v2/dm/ajax", Public Query None Plain Envelope false "aid|" => "video.danmaku.snapshot";
        DANMAKU_VIEW: GET "https://api.bilibili.com/x/v2/dm/web/view", Public Query None Plain Bytes false "type,oid,pid|" => "video.danmaku.view";
        DEL_TAG: POST "https://api.bilibili.com/x/tag/archive/del", Action Form Body Plain Envelope true "|aid,tag_id" => "video.operate.del_tag";
        DETAIL: GET "https://api.bilibili.com/x/web-interface/wbi/view/detail", Public Query None Plain Envelope false "aid,bvid,need_operation_card,need_elec|" => "video.info.detail";
        FAVORITE: POST "https://api.bilibili.com/x/v3/fav/resource/deal", Action Form Body Plain Envelope true "|rid,type,add_media_ids,del_media_ids" => "video.operate.favorite";
        GET_PAY_COINS: GET "https://api.bilibili.com/x/web-interface/archive/coins", Private Query None Plain Envelope true "aid,bvid|" => "video.info.get_pay_coins";
        GET_PLAYER_INFO: GET "https://api.bilibili.com/x/player/wbi/v2", Private Query None Wbi Envelope true "aid,cid,ep_id,isGaiaAvoided,web_location|" => "video.info.get_player_info";
        HAS_FAVOURED: GET "https://api.bilibili.com/x/v2/fav/video/favoured", Private Query None Plain Envelope true "aid|" => "video.info.has_favoured";
        HAS_LIKED: GET "https://api.bilibili.com/x/web-interface/archive/has/like", Private Query None Plain Envelope true "aid,bvid|" => "video.info.has_liked";
        INFO: GET "https://api.bilibili.com/x/web-interface/view", Public Query None Plain Envelope false "aid,bvid|" => "video.info.info";
        IS_FORBID: GET "https://api.bilibili.com/x/note/is_forbid", Private Query None Plain Envelope true "aid|" => "video.info.is_forbid";
        LIKE: POST "https://api.bilibili.com/x/web-interface/archive/like", Action Form Body Plain Envelope true "|aid,bvid,like" => "video.operate.like";
        ONLINE: GET "https://api.bilibili.com/x/player/online/total", Public Query None Plain Envelope false "aid,bvid,cid|" => "video.info.online";
        PAGES: GET "https://api.bilibili.com/x/player/pagelist", Public Query None Plain Envelope false "aid,bvid|" => "video.info.pages";
        PBP: GET "https://bvc.bilivideo.com/pbp/data", Public Query None Plain Document false "cid,bvid,aid|" => "video.info.pbp";
        PLAYURL: GET "https://api.bilibili.com/x/player/wbi/playurl", Public Query None Plain Envelope false "avid,cid,qn,otype,fnval,platform|" => "video.info.playurl";
        PRIVATE_NOTES: GET "https://api.bilibili.com/x/note/list/archive", Private Query None Plain Envelope true "oid,oid_type|" => "video.info.private_notes";
        PUBLIC_NOTES: GET "https://api.bilibili.com/x/note/publish/list/archive", Private Query None Plain Envelope true "oid,oid_type,pn,ps|" => "video.info.public_notes";
        RELATED: GET "https://api.bilibili.com/x/web-interface/archive/related", Public Query None Plain Envelope false "aid,bvid|" => "video.info.related";
        RELATION: GET "https://api.bilibili.com/x/web-interface/archive/relation", Private Query None Plain Envelope true "aid,bvid|" => "video.info.relation";
        REPORT_HISTORY: POST "https://api.bilibili.com/x/v2/history/report", Action Form Body Plain Envelope true "|aid,cid,progress,csrf" => "video.operate.report_history";
        REPORT_START_WATCHING: POST "https://api.bilibili.com/x/click-interface/click/web/h5", Action Form Body Plain Envelope true "|aid,cid,mid,part,csrf" => "video.operate.report_start_watching";
        SHARE: POST "https://api.bilibili.com/x/web-interface/share/add", Action Form Body Plain Envelope true "|aid,bvid,csrf" => "video.operate.share";
        STAT: GET "https://api.bilibili.com/x/web-interface/archive/stat", Public Query None Plain Envelope false "aid,bvid|" => "video.info.stat";
        SUBMIT_SUBTITLE: POST "https://api.bilibili.com/x/v2/dm/subtitle/draft/save", Action Form Body Plain Envelope true "|type,oid,lan,data,submit,sign,bvid" => "video.operate.submit_subtitle";
        SUBSCRIBE_TAG: POST "https://api.bilibili.com/x/tag/subscribe/add", Action Form Body Plain Envelope true "|tag_id" => "video.operate.subscribe_tag";
        TAGS: GET "https://api.bilibili.com/x/web-interface/view/detail/tag", Public Query None Plain Envelope false "aid,bvid|" => "video.info.tags";
        UNSUBSCRIBE_TAG: POST "https://api.bilibili.com/x/tag/subscribe/cancel", Action Form Body Plain Envelope true "|tag_id" => "video.operate.unsubscribe_tag";
        VIDEO_ONLINE_BROADCAST_SERVERS: GET "https://api.bilibili.com/x/web-interface/broadcast/servers?platform=pc", Public Query None Plain Envelope false "|" => "video.info.video_online_broadcast_servers";
        VIDEO_SNAPSHOT: GET "https://api.bilibili.com/x/player/videoshot", Public Query None Plain Envelope false "aid,bvid,cid,index|" => "video.info.video_snapshot";
        VIDEO_SNAPSHOT_PVIDEO: GET "https://api.bilibili.com/pvideo", Public Query None Plain Envelope false "aid|" => "video.info.video_snapshot_pvideo";
        YJSL: POST "https://api.bilibili.com/x/web-interface/archive/like/triple", Spending Form Body Plain Envelope true "|aid,bvid" => "video.operate.yjsl";
    }
    video_tag {
        GET_HISTORY_LIST: GET "https://api.vc.bilibili.com/topic_svr/v1/topic_svr/topic_history", Public Query None Plain Envelope false "topic_id,offset_dynamic_id|" => "video_tag.info.get_history_list";
        GET_LIST: GET "https://api.vc.bilibili.com/topic_svr/v1/topic_svr/topic_new", Public Query None Plain Envelope false "topic_id|" => "video_tag.info.get_list";
        GET_SIMILAR: GET "https://api.bilibili.com/x/tag/change/similar", Public Query None Plain Envelope false "tag_id|" => "video_tag.info.get_similar";
        TAG_INFO: GET "https://api.bilibili.com/x/tag/info", Public Query None Plain Envelope false "tag_name,tag_id|" => "video_tag.info.tag_info";
    }
    video_uploader {
        AVAILABLE_TOPICS: GET "https://member.bilibili.com/x/vupre/web/topic/type", Private Query None Plain Envelope true "type_id,pn,ps|" => "video_uploader.available_topics";
        CHECK_TAG_NAME: GET "https://member.bilibili.com/x/vupre/web/topic/tag/check", Private Query None Plain Envelope true "tag|" => "video_uploader.check_tag_name";
        COVER_UP: POST "https://member.bilibili.com/x/vu/web/cover/up", Action Form Body Plain Envelope true "|cover" => "video_uploader.cover_up";
        EDIT: POST "https://member.bilibili.com/x/vu/web/edit", Action Json Query Plain Envelope true "|act_reserve_create,copyright,source,cover,desc,desc_format_id,dynamic,interactive,no_reprint,open_elec,origin_state,subtitles,tag,tid,title,up_close_danmaku,up_close_reply,up_selection_reply,videos" => "video_uploader.edit";
        MISSIONS: GET "https://member.bilibili.com/x/vupre/app/h5/mission/type/all", Public Query None Plain Envelope false "tid|" => "video_uploader.missions";
        PRE: GET "https://member.bilibili.com/x/vupre/web/archive/pre", Private Query None Plain Envelope true "lang|" => "video_uploader.pre";
        SUBMIT: POST "https://member.bilibili.com/x/vu/web/add/v3", Action Json Query Plain Envelope true "|act_reserve_create,copyright,source,cover,desc,desc_format_id,dynamic,interactive,no_reprint,open_elec,origin_state,subtitles,tag,tid,title,up_close_danmaku,up_close_reply,up_selection_reply,videos,dtime" => "video_uploader.submit";
        UPLOAD_ARGS: GET "https://member.bilibili.com/x/vupre/web/archive/view?topic_grey=1", Private Query None Plain Envelope true "bvid|" => "video_uploader.upload_args";
    }
    video_zone {
        GET_HOT_TAGS: GET "https://api.bilibili.com/x/tag/hots", Public Query None Plain Envelope false "rid|" => "video_zone.get_hot_tags";
        NEW: GET "https://api.bilibili.com/x/web-interface/dynamic/region", Public Query None Plain Envelope false "ps,pn,rid|" => "video_zone.new";
        RANKING_GET_TOP10: GET "https://api.bilibili.com/x/web-interface/ranking/region", Public Query None Plain Envelope false "rid,day|" => "video_zone.ranking.get_top10";
    }
    vote {
        CREATE: POST "https://api.vc.bilibili.com/vote_svr/v1/vote_svr/create_vote", Action Form Body Plain Envelope true "|info[title],info[desc],info[type],info[choice_cnt],info[duration],info[options][n][desc],info[options][n][img_url]" => "vote.operate.create";
        UPDATE: POST "https://api.vc.bilibili.com/vote_svr/v1/vote_svr/update_vote", Action Form Body Plain Envelope true "|info[title],info[desc],info[type],info[choice_cnt],info[duration],info[options][n][desc],info[options][n][img_url],info[vote_id]" => "vote.operate.update";
        VOTE_INFO: GET "https://api.vc.bilibili.com/vote_svr/v1/vote_svr/vote_info", Public Query None Plain Envelope false "vote_id|" => "vote.info.vote_info";
    }
    watchroom {
        CREATE: POST "https://api.bilibili.com/pgc/freya/web/room/create", Action Form Body Plain Envelope true "|season_id,episode_id,is_open,platform,csrf" => "watchroom.operate.create";
        INFO: GET "https://api.bilibili.com/pgc/freya/web/room/info", Private Query None Plain Envelope true "room_id,platform|" => "watchroom.info.info";
        JOIN: POST "https://api.bilibili.com/pgc/freya/web/room/join", Action Form Body Plain Envelope true "|room_id,platform,csrf,token" => "watchroom.operate.join";
        KICKOUT: POST "https://api.bilibili.com/pgc/freya/web/room/kickout", Action Form Body Plain Envelope true "|room_id,mid,platform,csrf" => "watchroom.operate.kickout";
        MATCH: POST "https://api.bilibili.com/pgc/freya/web/room/match", Action Form Body Plain Envelope true "|fail_fast,season_id,from_type,season_type,platform,csrf" => "watchroom.operate.match";
        OPEN: POST "https://api.bilibili.com/pgc/freya/web/room/modify/info", Action Form Body Plain Envelope true "|room_id,is_open,platform,csrf" => "watchroom.operate.open";
        PROGRESS: POST "https://api.bilibili.com/pgc/freya/web/room/modify/progress", Action Form Body Plain Envelope true "|room_id,status,progress,platform,csrf" => "watchroom.operate.progress";
        SEASON: GET "https://api.bilibili.com/pgc/view/web/freya/season", Private Query Query Plain Envelope true "season_id,ep_id,room_id,platform,csrf|" => "watchroom.info.season";
        SEND: POST "https://api.bilibili.com/pgc/freya/web/im/msg/send", Action Form Body Plain Envelope true "|room_id,content_type,content,req_id,platform,csrf" => "watchroom.operate.send";
        SET_SEASON: POST "https://api.bilibili.com/pgc/freya/web/room/modify/season", Action Form Body Plain Envelope true "|room_id,season_id,episode_id,platform,csrf" => "watchroom.operate.season";
    }
}
