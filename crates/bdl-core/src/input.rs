use url::Url;

use crate::error::{BdlError, BdlResult};
use crate::model::SourceKind;
use crate::short_links::is_short_link_host;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClassifiedInput {
    WatchLater,
    VideoBvid(String),
    VideoAid(u64),
    ShortUrl(String),
    Uploader { mid: u64 },
    Favorite { raw_url: String },
    Collection { raw_url: String },
    Series { raw_url: String },
    Bangumi { raw_url: String },
    Cheese { raw_url: String },
}

impl ClassifiedInput {
    pub fn source_kind(&self) -> SourceKind {
        match self {
            Self::WatchLater => SourceKind::WatchLater,
            Self::VideoBvid(_) | Self::VideoAid(_) => SourceKind::Video,
            Self::ShortUrl(_) => SourceKind::Unknown,
            Self::Uploader { .. } => SourceKind::Uploader,
            Self::Favorite { .. } => SourceKind::Favorite,
            Self::Collection { .. } => SourceKind::Collection,
            Self::Series { .. } => SourceKind::Series,
            Self::Bangumi { .. } => SourceKind::Bangumi,
            Self::Cheese { .. } => SourceKind::Cheese,
        }
    }
}

pub fn classify_input(input: &str) -> BdlResult<ClassifiedInput> {
    let trimmed = input.trim();

    if !trimmed.contains(char::is_whitespace)
        && let Ok(url) = Url::parse(trimmed)
    {
        return classify_url(trimmed, &url).ok_or_else(unrecognized);
    }

    if let Some(bvid) = extract_bvid(trimmed) {
        return Ok(ClassifiedInput::VideoBvid(bvid));
    }

    if let Some(aid) = extract_aid(trimmed) {
        return Ok(ClassifiedInput::VideoAid(aid));
    }

    if let Some(classified) = classify_embedded_url(trimmed) {
        return Ok(classified);
    }

    let contains_url = trimmed.contains("http://") || trimmed.contains("https://");
    if !contains_url {
        let mut words = trimmed
            .split_whitespace()
            .filter(|word| !looks_like_bare_url(word));
        if let Some(bvid) = words.clone().find_map(extract_embedded_bvid) {
            return Ok(ClassifiedInput::VideoBvid(bvid));
        }

        if let Some(aid) = words.find_map(extract_embedded_aid) {
            return Ok(ClassifiedInput::VideoAid(aid));
        }
    }

    Err(unrecognized())
}

fn classify_embedded_url(input: &str) -> Option<ClassifiedInput> {
    for token in input.split_whitespace() {
        let token = token.trim_end_matches(is_share_url_trailing_punctuation);
        let absolute;
        let candidate = if looks_like_bare_url(token) {
            absolute = format!("https://{token}");
            absolute.as_str()
        } else {
            let start = match (token.find("http://"), token.find("https://")) {
                (Some(left), Some(right)) => left.min(right),
                (Some(start), None) | (None, Some(start)) => start,
                (None, None) => continue,
            };
            &token[start..]
        };
        if let Ok(url) = Url::parse(candidate)
            && let Some(classified) = classify_url(candidate, &url)
        {
            return Some(classified);
        }
    }

    None
}

fn looks_like_bare_url(token: &str) -> bool {
    token.split_once('/').is_some_and(|(host, path)| {
        !path.is_empty()
            && host.contains('.')
            && host
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
    })
}

fn is_share_url_trailing_punctuation(ch: char) -> bool {
    matches!(
        ch,
        ',' | '.'
            | ';'
            | '!'
            | '?'
            | ')'
            | ']'
            | '}'
            | '，'
            | '。'
            | '；'
            | '！'
            | '？'
            | '、'
            | '）'
            | '】'
            | '》'
            | '」'
            | '』'
    )
}

fn classify_url(raw_url: &str, url: &Url) -> Option<ClassifiedInput> {
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }

    let host = url.host_str()?.to_ascii_lowercase();
    if is_short_link_host(&host) {
        return Some(ClassifiedInput::ShortUrl(raw_url.to_string()));
    }

    if !is_bilibili_host(&host) {
        return None;
    }

    // Mobile profile shares use /space/<mid> instead of the desktop space host.
    // Normalize before source classification so list resolvers and paging reuse
    // the same desktop URL grammar, including all original query parameters.
    if host == "m.bilibili.com"
        && let Some(path) = url.path().strip_prefix("/space/")
    {
        let mut desktop = url.clone();
        desktop.set_host(Some("space.bilibili.com")).ok()?;
        desktop.set_path(&format!("/{path}"));
        return classify_url(desktop.as_str(), &desktop);
    }

    if matches!(
        url.path().trim_end_matches('/'),
        "/list/watchlater" | "/watchlater"
    ) {
        if let Some((_, bvid)) = url.query_pairs().find(|(key, _)| key == "bvid") {
            return extract_bvid(&bvid).map(ClassifiedInput::VideoBvid);
        }
        return Some(ClassifiedInput::WatchLater);
    }
    let segments = path_segments(url);

    if favorite_id_from_path(url).is_some() {
        return Some(ClassifiedInput::Favorite {
            raw_url: raw_url.to_string(),
        });
    }

    if let Some(video) = classify_video_path(&segments) {
        return Some(video);
    }

    if is_space_host(&host) {
        if is_collected_favorite_path(url, &segments) {
            return Some(ClassifiedInput::Collection {
                raw_url: raw_url.to_string(),
            });
        }

        if is_favorite_path(&segments) {
            return Some(ClassifiedInput::Favorite {
                raw_url: raw_url.to_string(),
            });
        }

        if is_uploader_path(&segments)
            && let Some(mid) = space_mid(&segments)
        {
            return Some(ClassifiedInput::Uploader { mid });
        }

        if is_space_channel_path(&segments, "collectiondetail") {
            return Some(ClassifiedInput::Collection {
                raw_url: raw_url.to_string(),
            });
        }

        if is_space_channel_path(&segments, "seriesdetail") {
            return Some(ClassifiedInput::Series {
                raw_url: raw_url.to_string(),
            });
        }

        if is_space_list_path(&segments) {
            if query_param_eq(url, "type", "series") || has_query_param(url, "series_id") {
                return Some(ClassifiedInput::Series {
                    raw_url: raw_url.to_string(),
                });
            }

            if query_param_eq(url, "type", "season")
                || query_param_eq(url, "type", "collection")
                || has_query_param(url, "season_id")
            {
                return Some(ClassifiedInput::Collection {
                    raw_url: raw_url.to_string(),
                });
            }
        }
    }

    if path_starts_with(&segments, &["bangumi", "play"]) {
        return Some(ClassifiedInput::Bangumi {
            raw_url: raw_url.to_string(),
        });
    }

    if path_starts_with(&segments, &["cheese", "play"]) {
        return Some(ClassifiedInput::Cheese {
            raw_url: raw_url.to_string(),
        });
    }

    if path_starts_with(&segments, &["medialist", "play"]) || has_query_param(url, "season_id") {
        return Some(ClassifiedInput::Collection {
            raw_url: raw_url.to_string(),
        });
    }

    if segments
        .iter()
        .any(|segment| segment.eq_ignore_ascii_case("series"))
        || has_query_param(url, "series_id")
    {
        return Some(ClassifiedInput::Series {
            raw_url: raw_url.to_string(),
        });
    }

    None
}

fn classify_video_path(segments: &[&str]) -> Option<ClassifiedInput> {
    if !path_starts_with(segments, &["video"]) {
        return None;
    }

    let video_id = segments.get(1)?;
    if let Some(bvid) = parse_bvid_token(video_id) {
        return Some(ClassifiedInput::VideoBvid(bvid.to_owned()));
    }

    parse_aid_token(video_id).map(ClassifiedInput::VideoAid)
}

fn extract_bvid(input: &str) -> Option<String> {
    parse_bvid_token(input).map(ToOwned::to_owned)
}

fn extract_aid(input: &str) -> Option<u64> {
    parse_aid_token(input)
}

fn extract_embedded_bvid(input: &str) -> Option<String> {
    input
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .find_map(|token| parse_bvid_token(token).map(ToOwned::to_owned))
}

fn extract_embedded_aid(input: &str) -> Option<u64> {
    input
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .find_map(parse_aid_token)
}

fn parse_bvid_token(token: &str) -> Option<&str> {
    let suffix = token.strip_prefix("BV")?;
    (suffix.len() == 10 && suffix.chars().all(|ch| ch.is_ascii_alphanumeric())).then_some(token)
}

fn parse_aid_token(token: &str) -> Option<u64> {
    let lower = token.to_ascii_lowercase();
    let digits = lower.strip_prefix("av")?;
    (!digits.is_empty() && digits.chars().all(|ch| ch.is_ascii_digit()))
        .then(|| digits.parse::<u64>().ok())
        .flatten()
}

fn path_segments(url: &Url) -> Vec<&str> {
    url.path_segments()
        .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default()
}

fn path_starts_with(segments: &[&str], prefix: &[&str]) -> bool {
    segments
        .iter()
        .zip(prefix.iter())
        .all(|(segment, expected)| segment.eq_ignore_ascii_case(expected))
        && segments.len() >= prefix.len()
}

fn is_favorite_path(segments: &[&str]) -> bool {
    segments
        .get(1)
        .is_some_and(|segment| segment.eq_ignore_ascii_case("favlist"))
}

fn is_uploader_path(segments: &[&str]) -> bool {
    segments.len() == 1
        || segments
            .get(1)
            .is_some_and(|segment| segment.eq_ignore_ascii_case("video"))
}

fn is_collected_favorite_path(url: &Url, segments: &[&str]) -> bool {
    is_favorite_path(segments)
        && query_param_eq(url, "ftype", "collect")
        && query_param_eq(url, "ctype", "21")
}

fn is_space_list_path(segments: &[&str]) -> bool {
    segments
        .get(1)
        .is_some_and(|segment| segment.eq_ignore_ascii_case("lists"))
}

pub(crate) fn is_space_channel_path(segments: &[&str], detail: &str) -> bool {
    segments.len() == 3
        && segments[0].parse::<u64>().is_ok()
        && path_starts_with(&segments[1..], &["channel", detail])
}

pub(crate) fn favorite_id_from_path(url: &Url) -> Option<u64> {
    if !matches!(url.scheme(), "http" | "https") || !is_bilibili_host(url.host_str()?) {
        return None;
    }
    let segments = path_segments(url);
    let token = match segments.as_slice() {
        ["medialist", "detail" | "play", token] | ["list", token] => token,
        _ => return None,
    };
    let digits = token.strip_prefix("ml")?;
    if digits.is_empty() || !digits.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok().filter(|id| *id > 0)
}

fn space_mid(segments: &[&str]) -> Option<u64> {
    segments.first()?.parse::<u64>().ok()
}

fn has_query_param(url: &Url, key: &str) -> bool {
    url.query_pairs().any(|(name, _)| name == key)
}

fn query_param_eq(url: &Url, key: &str, expected_value: &str) -> bool {
    url.query_pairs()
        .any(|(name, value)| name == key && value.eq_ignore_ascii_case(expected_value))
}

fn is_bilibili_host(host: &str) -> bool {
    host == "bilibili.com" || host.ends_with(".bilibili.com")
}

fn is_space_host(host: &str) -> bool {
    host == "space.bilibili.com"
}

fn unrecognized() -> BdlError {
    BdlError::InvalidInput {
        message: "无法识别这个输入。请粘贴 BV/AV、视频、番剧、课程、收藏夹、合集或 UP 主空间链接。"
            .into(),
    }
}
