use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use bpi_rs::BpiClient;
use bpi_rs::fav::info::{CollectedFolderItem, CreatedFolderItem, CreatedFolderListData};
use bpi_rs::fav::{FavCollectedListParams, FavCreatedListParams, FavResourceInfosParams};
use bpi_rs::ids::Mid;
use bpi_rs::login::LoginNav;
use bpi_rs::login::LoginQrPollParams;
use bpi_rs::session::cookie::{format_cookie_pairs, parse_cookie_header};
use bpi_rs::user::UserCardsParams;
use qrcode::QrCode;
use qrcode::render::svg;
use serde::{Deserialize, Serialize};

use crate::error::{BdlError, BdlResult};
use crate::public_error::ErrorCode;

const MAX_REDACTED_TEXT_CHARS: usize = 4000;

// Only the authentication cookies used by bpi-rs belong in the saved session.
// Browser preferences and tracking cookies can dwarf a Windows credential.
const LOGIN_COOKIES: [&str; 5] = [
    "DedeUserID",
    "DedeUserID__ckMd5",
    "SESSDATA",
    "bili_jct",
    "buvid3",
];

#[derive(Clone, PartialEq, Eq)]
pub struct ImportedCookie {
    raw: String,
    dede_user_id: Option<String>,
}

impl std::fmt::Debug for ImportedCookie {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportedCookie").finish_non_exhaustive()
    }
}

impl ImportedCookie {
    pub fn parse(raw: impl AsRef<str>) -> BdlResult<Self> {
        let pairs = parse_login_cookies(raw.as_ref().trim())?;
        if !pairs.contains_key("SESSDATA") {
            return Err(BdlError::classified(
                ErrorCode::AccountCookieInvalid,
                "Cookie 缺少有效的 SESSDATA。",
            ));
        }
        if !pairs.contains_key("bili_jct") {
            return Err(BdlError::classified(
                ErrorCode::AccountCookieCsrfMissing,
                "Cookie 缺少有效的 bili_jct。",
            ));
        }
        let dede_user_id = pairs.get("DedeUserID").cloned();
        let raw = format_cookie_pairs(&pairs.into_iter().collect::<Vec<_>>());
        Ok(Self { raw, dede_user_id })
    }

    pub fn as_header(&self) -> &str {
        &self.raw
    }

    pub fn dede_user_id(&self) -> Option<&str> {
        self.dede_user_id.as_deref()
    }

    pub fn into_header(self) -> String {
        self.raw
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct AccountSummary {
    pub logged_in: bool,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub mid: Option<String>,
    pub vip_label: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountLibraryFolderKind {
    CreatedFavorite,
    CollectedFavorite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountLibraryFolder {
    pub kind: AccountLibraryFolderKind,
    pub media_id: String,
    pub title: String,
    pub description: Option<String>,
    pub cover_url: Option<String>,
    pub owner_name: Option<String>,
    pub owner_mid: Option<String>,
    pub owner_avatar_url: Option<String>,
    pub media_count: u32,
    pub expired: bool,
    pub source_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountLibraryPage {
    pub items: Vec<AccountLibraryFolder>,
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
    pub has_more: bool,
}

impl AccountLibraryPage {
    pub fn from_created(data: CreatedFolderListData, page: u32, page_size: u32) -> Self {
        let page = page.max(1);
        let page_size = page_size.max(1);
        let start = ((page - 1) as usize).saturating_mul(page_size as usize);
        let items = data
            .list
            .into_iter()
            .skip(start)
            .take(page_size as usize)
            .map(AccountLibraryFolder::from_created)
            .collect::<Vec<_>>();
        let loaded = start.saturating_add(items.len());

        Self {
            items,
            total: data.count,
            page,
            page_size,
            has_more: loaded < data.count as usize,
        }
    }

    pub fn from_collected(
        page: u32,
        page_size: u32,
        total: u32,
        items: Vec<CollectedFolderItem>,
    ) -> Self {
        let page = page.max(1);
        let page_size = page_size.max(1);
        let loaded = ((page - 1) as usize)
            .saturating_mul(page_size as usize)
            .saturating_add(items.len());

        Self {
            items: items
                .into_iter()
                .map(AccountLibraryFolder::from_collected)
                .collect(),
            total,
            page,
            page_size,
            has_more: loaded < total as usize,
        }
    }
}

impl AccountLibraryFolder {
    fn from_created(folder: CreatedFolderItem) -> Self {
        Self {
            kind: AccountLibraryFolderKind::CreatedFavorite,
            media_id: folder.id.to_string(),
            title: folder.title,
            description: None,
            cover_url: None,
            owner_name: None,
            owner_avatar_url: None,
            owner_mid: Some(folder.mid.to_string()),
            media_count: folder.media_count,
            expired: false,
            source_url: favorite_source_url(
                folder.mid,
                folder.id,
                AccountLibraryFolderKind::CreatedFavorite,
            ),
        }
    }

    fn from_collected(folder: CollectedFolderItem) -> Self {
        Self {
            kind: AccountLibraryFolderKind::CollectedFavorite,
            media_id: folder.id.to_string(),
            title: folder.title,
            description: non_blank(folder.intro),
            cover_url: normalize_remote_url(folder.cover),
            owner_name: non_blank(folder.upper.name),
            owner_avatar_url: normalize_remote_url(folder.upper.face),
            owner_mid: Some(folder.mid.to_string()),
            media_count: folder.media_count,
            // A removed subscription can still have a cover and a nonzero item count.
            expired: folder.state == 1,
            source_url: favorite_source_url(
                folder.mid,
                folder.id,
                AccountLibraryFolderKind::CollectedFavorite,
            ),
        }
    }
}

pub async fn account_library_page(
    cookie: &str,
    mid: u64,
    kind: AccountLibraryFolderKind,
    page: u32,
    page_size: u32,
) -> BdlResult<AccountLibraryPage> {
    let mid = Mid::new(mid).map_err(|error| BdlError::Account {
        message: error.to_string(),
    })?;
    let client = BpiClient::builder()
        .cookie(cookie)
        .build()
        .map_err(|error| crate::error::bpi_error(error))?;

    match kind {
        AccountLibraryFolderKind::CreatedFavorite => {
            let data = client
                .fav()
                .created_list(FavCreatedListParams::new(mid))
                .await
                .map_err(|error| crate::error::bpi_error(error))?;
            Ok(AccountLibraryPage::from_created(data, page, page_size))
        }
        AccountLibraryFolderKind::CollectedFavorite => {
            let params = FavCollectedListParams::new(mid)
                .with_page(page)
                .and_then(|params| params.with_page_size(page_size))
                .map_err(|error| BdlError::Account {
                    message: error.to_string(),
                })?;
            let mut data = client
                .fav()
                .collected_list(params)
                .await
                .map_err(|error| crate::error::bpi_error(error))?;
            load_collection_avatars(&client, &mut data.list).await;
            Ok(AccountLibraryPage::from_collected(
                page, page_size, data.count, data.list,
            ))
        }
    }
}

async fn load_collection_avatars(client: &BpiClient, folders: &mut [CollectedFolderItem]) {
    let missing = folders
        .iter()
        .filter(|folder| folder.state != 1 && folder.upper.face.trim().is_empty())
        .filter_map(|folder| Mid::new(folder.upper.mid).ok())
        .collect::<BTreeSet<_>>();
    let Ok(params) = UserCardsParams::new(missing) else {
        return;
    };
    // The subscription list is already complete. Bound the time spent on its optional portraits.
    let users = client.user();
    let Ok(Ok(cards)) = tokio::time::timeout(Duration::from_secs(2), users.cards(params)).await
    else {
        return;
    };
    let faces: BTreeMap<_, _> = cards.into_iter().map(|c| (c.mid.get(), c.face)).collect();
    for folder in folders {
        if folder.state != 1
            && folder.upper.face.trim().is_empty()
            && let Some(face) = faces.get(&folder.upper.mid)
        {
            folder.upper.face.clone_from(face);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaybackCursor {
    pub max: u64,
    pub view_at: u64,
    pub business: String,
}

#[derive(Debug, Serialize)]
pub struct PlaybackEntry {
    pub media_id: String,
    pub bvid: Option<String>,
    pub aid: Option<u64>,
    pub cid: Option<u64>,
    pub page_number: Option<u32>,
    pub grouped_video: bool,
    pub title: String,
    pub source_url: String,
    pub cover_url: Option<String>,
    pub owner_name: Option<String>,
    pub owner_mid: Option<String>,
    pub owner_avatar_url: Option<String>,
    pub viewed_at: u64,
    pub duration_seconds: Option<u32>,
    pub play_count: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct PlaybackHistoryPage {
    pub items: Vec<PlaybackEntry>,
    pub next_cursor: Option<PlaybackCursor>,
}

pub async fn playback_history_page(
    cookie: &str,
    cursor: Option<PlaybackCursor>,
) -> BdlResult<PlaybackHistoryPage> {
    use bpi_rs::historytoview::{HistoryListParams, HistoryListType};
    let client = BpiClient::builder()
        .cookie(cookie)
        .build()
        .map_err(crate::error::bpi_error)?;
    let mut params = HistoryListParams::new()
        .with_type(HistoryListType::Archive)
        .with_page_size(20)
        .map_err(crate::error::bpi_error)?;
    if let Some(c) = &cursor {
        params = params
            .with_max(c.max)
            .with_view_at(c.view_at)
            .with_raw_business(&c.business)
            .map_err(crate::error::bpi_error)?;
    }
    let page = client
        .historytoview()
        .history_list(params)
        .await
        .map_err(crate::error::bpi_error)?;
    let next = PlaybackCursor {
        max: page.cursor.max,
        view_at: page.cursor.view_at,
        business: page.cursor.business,
    };
    let next_cursor = (!page.list.is_empty()
        && next.view_at > 0
        && !next.business.is_empty()
        && cursor.as_ref() != Some(&next))
    .then_some(next);
    let mut items: Vec<_> = page
        .list
        .into_iter()
        .filter_map(|row| {
            let h = row.history;
            let (id, url) = match h.business.as_str() {
                "archive" if h.oid > 0 => {
                    let id = h
                        .bvid
                        .clone()
                        .and_then(non_blank)
                        .unwrap_or_else(|| format!("av{}", h.oid));
                    let mut url = format!("https://www.bilibili.com/video/{id}");
                    if let Some(p) = h.page.filter(|p| *p > 1) {
                        url.push_str(&format!("?p={p}"));
                    }
                    (format!("av{}", h.oid), url)
                }
                "pgc" => {
                    let ep = h.epid.filter(|id| *id > 0)?;
                    (
                        format!("ep{ep}"),
                        format!("https://www.bilibili.com/bangumi/play/ep{ep}"),
                    )
                }
                _ => return None,
            };
            Some(PlaybackEntry {
                media_id: id,
                bvid: h.bvid,
                aid: (h.business == "archive").then_some(h.oid),
                cid: h.cid.filter(|id| *id > 0),
                page_number: h.page.filter(|page| *page > 0),
                grouped_video: match h.business.as_str() {
                    "pgc" => row.total.is_some_and(|n| n > 1),
                    _ => row.videos.is_some_and(|n| n > 1) || h.page.is_some_and(|n| n > 1),
                },
                title: row.title,
                source_url: url,
                cover_url: row.cover.and_then(normalize_remote_url),
                owner_name: row.author_name.and_then(non_blank),
                owner_mid: row.author_mid.map(|mid| mid.to_string()),
                owner_avatar_url: row.author_face.and_then(normalize_remote_url),
                viewed_at: row.view_at,
                duration_seconds: row.duration.filter(|seconds| *seconds > 0),
                play_count: None,
            })
        })
        .collect();
    load_history_play_counts(&client, &mut items).await;
    Ok(PlaybackHistoryPage { items, next_cursor })
}

async fn load_history_play_counts(client: &BpiClient, items: &mut [PlaybackEntry]) {
    let resources = items
        .iter()
        .filter_map(|item| item.aid)
        .map(|aid| format!("{aid}:2"))
        .collect::<Vec<_>>()
        .join(",");
    let Ok(params) = FavResourceInfosParams::new(resources) else {
        return;
    };
    let fav = client.fav();
    let Ok(Ok(videos)) =
        tokio::time::timeout(Duration::from_secs(2), fav.resource_infos(params)).await
    else {
        return;
    };
    let counts: BTreeMap<_, _> = videos
        .into_iter()
        .map(|v| (v.id, v.cnt_info.play))
        .collect();
    for item in items {
        item.play_count = item.aid.and_then(|aid| counts.get(&aid).copied());
    }
}

fn favorite_source_url(mid: u64, media_id: u64, kind: AccountLibraryFolderKind) -> String {
    match kind {
        AccountLibraryFolderKind::CreatedFavorite => {
            format!("https://space.bilibili.com/{mid}/favlist?fid={media_id}&ftype=create")
        }
        AccountLibraryFolderKind::CollectedFavorite => {
            format!("https://space.bilibili.com/{mid}/lists/{media_id}?type=season")
        }
    }
}

fn non_blank(value: String) -> Option<String> {
    (!value.trim().is_empty()).then_some(value)
}

fn normalize_remote_url(value: String) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    Some(
        value
            .strip_prefix("http://")
            .map_or_else(|| value.to_owned(), |rest| format!("https://{rest}")),
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QrLoginSession {
    pub qr_url: String,
    pub qrcode_key: String,
    pub qr_image_svg: String,
    pub expires_in_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QrLoginStatus {
    Waiting,
    Scanned,
    Confirmed,
    Expired,
    Unknown,
}

impl QrLoginStatus {
    pub fn from_bilibili_code(code: i32) -> Self {
        match code {
            0 => Self::Confirmed,
            86038 => Self::Expired,
            86090 => Self::Scanned,
            86101 => Self::Waiting,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrLoginPollOutcome {
    pub status: QrLoginStatus,
    pub message: String,
    pub cookie_header: Option<String>,
}

impl AccountSummary {
    pub fn from_imported_cookie(cookie: &ImportedCookie) -> Self {
        Self {
            logged_in: true,
            name: None,
            avatar_url: None,
            mid: cookie.dede_user_id().map(str::to_owned),
            vip_label: None,
        }
    }

    pub fn from_login_nav(nav: &LoginNav) -> Self {
        if !nav.is_login {
            return Self::default();
        }

        Self {
            logged_in: true,
            name: nav.uname.clone(),
            avatar_url: nav.face.clone().and_then(normalize_remote_url),
            mid: nav.mid.map(|mid| mid.get().to_string()),
            vip_label: None,
        }
    }
}

pub async fn start_qr_login() -> BdlResult<QrLoginSession> {
    let client = BpiClient::new().map_err(|error| crate::error::bpi_error(error))?;
    let data = client
        .login()
        .qr_generate()
        .await
        .map_err(|error| crate::error::bpi_error(error))?;

    Ok(QrLoginSession {
        qr_image_svg: render_qr_svg(&data.url)?,
        qr_url: data.url,
        qrcode_key: data.qrcode_key,
        expires_in_seconds: 180,
    })
}

pub async fn poll_qr_login(qrcode_key: &str) -> BdlResult<QrLoginPollOutcome> {
    let client = BpiClient::new().map_err(|error| crate::error::bpi_error(error))?;
    let params =
        LoginQrPollParams::new(qrcode_key).map_err(|error| crate::error::bpi_error(error))?;
    let data = client
        .login()
        .qr_poll(params)
        .await
        .map_err(|error| crate::error::bpi_error(error))?;
    let status = QrLoginStatus::from_bilibili_code(data.code);
    let cookie_header = if status == QrLoginStatus::Confirmed {
        Some(cookie_header_from_pairs(&data.cookies)?)
    } else {
        None
    };

    Ok(QrLoginPollOutcome {
        status,
        message: data.message,
        cookie_header,
    })
}

pub async fn verify_cookie_session(cookie: &str) -> BdlResult<AccountSummary> {
    let client = BpiClient::builder()
        .cookie(cookie)
        .build()
        .map_err(|error| crate::error::bpi_error(error))?;
    let nav = match client.login().nav().await {
        Ok(nav) => nav,
        Err(error) if error.requires_login() => return Ok(AccountSummary::default()),
        Err(error) => return Err(crate::error::bpi_error(error)),
    };

    Ok(AccountSummary::from_login_nav(&nav))
}

pub fn redact_sensitive(input: &str) -> String {
    redact_with_limit(input, MAX_REDACTED_TEXT_CHARS)
}

/// Structured diagnostics aggregate multiple already-bounded response errors.
pub fn redact_diagnostic(input: &str) -> String {
    redact_with_limit(input, 64 * 1024)
}

fn redact_with_limit(input: &str, max_chars: usize) -> String {
    let value = ["Cookie", "Authorization", "Proxy-Authorization"]
        .into_iter()
        .fold(input.to_owned(), |value, key| {
            redact_header_value(&value, key)
        });
    let value = redact_signed_urls(&value);
    let value = [
        "SESSDATA",
        "bili_jct",
        "DedeUserID",
        "DedeUserID__ckMd5",
        "buvid3",
        "sid",
        "access_key",
        "token",
        "deadline",
        "expires",
        "bili_ticket",
        "bili_ticket_expires",
        "sign",
    ]
    .into_iter()
    .fold(value, |value, key| redact_key_value(&value, key));
    truncate_chars(&value, max_chars)
}

fn render_qr_svg(url: &str) -> BdlResult<String> {
    QrCode::new(url.as_bytes())
        .map_err(|error| BdlError::Account {
            message: format!("二维码生成失败: {error}"),
        })
        .map(|code| {
            code.render::<svg::Color<'_>>()
                .min_dimensions(180, 180)
                .dark_color(svg::Color("#17211d"))
                .light_color(svg::Color("#ffffff"))
                .build()
        })
}

fn cookie_header_from_pairs(pairs: &[(String, String)]) -> BdlResult<String> {
    if pairs.is_empty() {
        return Err(BdlError::Account {
            message: "扫码登录成功但未返回 Cookie，请重新扫码。".to_owned(),
        });
    }

    Ok(format_cookie_pairs(pairs))
}

fn parse_login_cookies(raw: &str) -> BdlResult<BTreeMap<String, String>> {
    let invalid_format =
        || BdlError::classified(ErrorCode::AccountCookieFormat, "Cookie 格式有误。");
    let mut login = BTreeMap::new();
    let mut keep_login_field = |name: &str, value: Option<&str>| {
        let Some(key) = LOGIN_COOKIES
            .iter()
            .find(|key| key.eq_ignore_ascii_case(name))
        else {
            return Ok(());
        };
        let value = value.ok_or_else(invalid_format)?;
        if value.contains(';') || !value.bytes().all(|b| matches!(b, b' '..=b'~')) {
            return Err(invalid_format());
        }
        // Match the resolver's last-value semantics, including a cleared field.
        let value = value.trim();
        if value.is_empty() {
            login.remove(*key);
        } else {
            login.insert((*key).to_owned(), value.to_owned());
        }
        Ok(())
    };
    if raw.starts_with('{') {
        let fields = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(raw)
            .map_err(|_| invalid_format())?;
        for (name, value) in fields {
            keep_login_field(&name, value.as_str())?;
        }
    } else {
        let header = raw
            .split_once(':')
            .filter(|(name, _)| name.eq_ignore_ascii_case("cookie"))
            .map_or(raw, |(_, value)| value);
        let pairs = parse_cookie_header(&header.lines().collect::<Vec<_>>().join("; "))
            .map_err(|_| invalid_format())?;
        for (name, value) in pairs {
            if reqwest::header::HeaderName::from_bytes(name.as_bytes()).is_err()
                || value.contains(['\r', '\n', '\0'])
            {
                return Err(invalid_format());
            }
            keep_login_field(&name, Some(&value))?;
        }
    }
    Ok(login)
}

fn redact_key_value(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let key_lower = key.to_ascii_lowercase();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(relative_start) = lower[cursor..].find(&key_lower) {
        let start = cursor + relative_start;
        let key_end = start + key_lower.len();
        let Some((separator_start, separator)) = next_separator(input, key_end) else {
            output.push_str(&input[cursor..key_end]);
            cursor = key_end;
            continue;
        };

        output.push_str(&input[cursor..separator_start]);
        output.push(separator);
        output.push_str("<redacted>");
        cursor = consume_sensitive_value(input, separator_start + separator.len_utf8());
    }

    output.push_str(&input[cursor..]);
    output
}

fn redact_header_value(input: &str, key: &str) -> String {
    let lower = input.to_ascii_lowercase();
    let key_lower = key.to_ascii_lowercase();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(relative_start) = lower[cursor..].find(&key_lower) {
        let start = cursor + relative_start;
        let key_end = start + key_lower.len();
        let Some((separator_start, separator)) = next_separator(input, key_end) else {
            output.push_str(&input[cursor..key_end]);
            cursor = key_end;
            continue;
        };
        if separator != ':' {
            output.push_str(&input[cursor..=separator_start]);
            cursor = separator_start + separator.len_utf8();
            continue;
        }

        output.push_str(&input[cursor..separator_start]);
        output.push_str(": <redacted>");
        cursor = consume_header_value(input, separator_start + separator.len_utf8());
    }

    output.push_str(&input[cursor..]);
    output
}

fn redact_signed_urls(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;

    while let Some(relative_start) = find_next_url(&input[cursor..]) {
        let start = cursor + relative_start;
        output.push_str(&input[cursor..start]);
        let end = url_end(input, start);
        let raw_url = &input[start..end];
        output.push_str(&redact_url(raw_url));
        cursor = end;
    }

    output.push_str(&input[cursor..]);
    output
}

fn find_next_url(input: &str) -> Option<usize> {
    match (input.find("http://"), input.find("https://")) {
        (Some(http), Some(https)) => Some(http.min(https)),
        (Some(http), None) => Some(http),
        (None, Some(https)) => Some(https),
        (None, None) => None,
    }
}

fn url_end(input: &str, start: usize) -> usize {
    let mut end = start;
    for ch in input[start..].chars() {
        if ch.is_whitespace() || matches!(ch, '"' | '\'' | ')' | ']' | '}' | '<' | '>') {
            break;
        }
        end += ch.len_utf8();
    }

    end
}

fn redact_url(raw_url: &str) -> String {
    let Ok(parsed) = url::Url::parse(raw_url) else {
        return raw_url.to_owned();
    };
    let safe_url = if !parsed.username().is_empty() || parsed.password().is_some() {
        let host_start = raw_url
            .find('@')
            .expect("parsed URL credentials have a separator")
            + 1;
        format!(
            "{}://<redacted>@{}",
            parsed.scheme(),
            &raw_url[host_start..]
        )
    } else {
        raw_url.to_owned()
    };
    let Some(query) = parsed.query() else {
        return safe_url;
    };
    if query.len() < 32 && !signed_query_like(query) {
        return safe_url;
    }

    safe_url
        .find('?')
        .map(|query_start| format!("{}?<redacted>", &safe_url[..query_start]))
        .unwrap_or(safe_url)
}

fn signed_query_like(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    [
        "token",
        "sign",
        "deadline",
        "expires",
        "bcdn_token",
        "access_key",
    ]
    .iter()
    .any(|key| lower.contains(key))
}

fn next_separator(input: &str, offset: usize) -> Option<(usize, char)> {
    let mut index = offset;
    for ch in input[offset..].chars() {
        if ch.is_whitespace() {
            index += ch.len_utf8();
            continue;
        }

        return matches!(ch, '=' | ':').then_some((index, ch));
    }

    None
}

fn consume_header_value(input: &str, offset: usize) -> usize {
    let mut index = offset;
    for ch in input[offset..].chars() {
        if matches!(ch, '\n' | '\r') {
            return index;
        }
        index += ch.len_utf8();
    }

    index
}

fn consume_sensitive_value(input: &str, offset: usize) -> usize {
    let mut index = offset;
    let mut saw_non_space = false;

    for ch in input[offset..].chars() {
        if !saw_non_space && ch.is_whitespace() {
            index += ch.len_utf8();
            continue;
        }

        saw_non_space = true;
        if matches!(ch, ';' | '&') || ch.is_whitespace() {
            return index;
        }

        index += ch.len_utf8();
    }

    index
}

fn truncate_chars(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_owned();
    }

    let keep_chars = max_chars.saturating_sub(20);
    let mut truncated = value.chars().take(keep_chars).collect::<String>();
    truncated.push_str("...<truncated>");
    truncated
}
