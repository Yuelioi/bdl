use async_trait::async_trait;
use bpi_rs::BpiClient;
use bpi_rs::ids::{Mid, SeasonId};
use bpi_rs::video::collection::{
    Archive, GetSeasonsArchivesData, GetSeriesArchivesData, GetSeriesData,
};
use bpi_rs::video::{
    CollectionArchiveSort, VideoCollectionSeasonsArchivesParams,
    VideoCollectionSeriesArchivesParams, VideoCollectionSeriesInfoParams,
};
use std::sync::Arc;
use url::Url;

use super::paged::{PageRequest, PagedSourceKind, page_state};
use super::{ResolveOptions, Resolver, bilibili_publish_date};
use crate::error::{BdlError, BdlResult};
use crate::ids::{GroupId, ItemId, PartId, SourceId};
use crate::input::{ClassifiedInput, is_space_channel_path};
use crate::model::{
    AssetKind, FetchPolicy, NormalizedGroup, NormalizedItem, NormalizedPart, NormalizedSourceTree,
    SourceKind, SourceSummary,
};

const COLLECTION_API_MAX_PAGE_SIZE: u32 = 20;
const SERIES_API_MAX_PAGE_SIZE: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectionInputIds {
    pub mid: u64,
    pub season_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeriesInputIds {
    pub mid: Option<u64>,
    pub series_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedArchiveVideo {
    pub aid: u64,
    pub bvid: String,
    pub title: String,
    pub owner_mid: u64,
    pub owner_name: Option<String>,
    pub publish_date: Option<String>,
    pub cover_url: Option<String>,
    pub duration_seconds: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCollectionPage {
    pub cover_url: Option<String>,
    pub mid: u64,
    pub season_id: u64,
    pub sections: Vec<CollectionSection>,
    pub title: String,
    pub owner_name: Option<String>,
    pub request: PageRequest,
    pub total_count: Option<usize>,
    pub videos: Vec<ResolvedArchiveVideo>,
}

/// Section membership comes from the video view. Archive pages share one collection cursor.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(bound(deserialize = "E: serde::Deserialize<'de>"))]
pub struct CollectionSection<E = CollectionSectionEpisode> {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub episodes: Vec<E>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct CollectionSectionEpisode {
    pub title: Option<String>,
    pub arc: Option<SectionCover>,
    #[serde(default)]
    pub aid: u64,
}

impl CollectionSection {
    pub(super) fn cover_url(&self) -> Option<String> {
        self.episodes.iter().find_map(|episode| {
            let pic = episode.arc.as_ref()?.pic.as_deref()?.trim();
            (!pic.is_empty()).then(|| pic.to_owned())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct SectionCover {
    author: Option<SectionAuthor>,
    pub stat: Option<SectionStats>,
    pub pic: Option<String>,
    pub videos: Option<u32>,
}

#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "E: serde::Deserialize<'de>"))]
struct SectionResponse<E = CollectionSectionEpisode> {
    code: i64,
    data: Option<SectionVideo<E>>,
}
#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "E: serde::Deserialize<'de>"))]
struct SectionVideo<E> {
    ugc_season: Option<SectionSeason<E>>,
}
#[derive(serde::Deserialize)]
#[serde(bound(deserialize = "E: serde::Deserialize<'de>"))]
struct SectionSeason<E> {
    id: u64,
    #[serde(default)]
    sections: Vec<CollectionSection<E>>,
}

#[derive(serde::Deserialize)]
struct SectionArchiveEpisode {
    aid: u64,
    #[serde(default)]
    bvid: String,
    title: String,
    arc: Option<SectionArchive>,
}
#[derive(serde::Deserialize)]
struct SectionArchive {
    stat: Option<SectionStats>,
    videos: Option<u32>,
    pubdate: u64,
    pic: String,
    duration: u64,
    author: SectionAuthor,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct SectionStats {
    view: Option<i64>,
    danmaku: Option<i64>,
}

fn episode_info(
    title: Option<&str>,
    stat: Option<&SectionStats>,
) -> Option<crate::model::CollectionEpisodeInfo> {
    let title = title.map(str::trim).filter(|s| !s.is_empty());
    let play_count = stat.and_then(|s| u64::try_from(s.view?).ok());
    let danmaku_count = stat.and_then(|s| u64::try_from(s.danmaku?).ok());
    (title.is_some() || play_count.is_some() || danmaku_count.is_some()).then(|| {
        crate::model::CollectionEpisodeInfo {
            title: title.map(str::to_owned),
            play_count,
            danmaku_count,
        }
    })
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
struct SectionAuthor {
    mid: u64,
    name: String,
    face: Option<String>,
}

fn decode_sections(body: &[u8], season_id: u64) -> Option<Vec<CollectionSection>> {
    let response: SectionResponse = serde_json::from_slice(body).ok()?;
    if response.code != 0 {
        return None;
    }
    let season = response.data?.ugc_season?;
    (season.id == season_id).then_some(season.sections)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSeriesPage {
    pub mid: u64,
    pub series_id: u64,
    pub title: String,
    pub owner_name: Option<String>,
    pub request: PageRequest,
    pub total_count: Option<usize>,
    pub videos: Vec<ResolvedArchiveVideo>,
}

#[async_trait]
pub trait CollectionApi: Send + Sync {
    async fn collection_page(
        &self,
        ids: CollectionInputIds,
        request: PageRequest,
    ) -> BdlResult<ResolvedCollectionPage>;
}

#[async_trait]
pub trait SeriesApi: Send + Sync {
    async fn series_page(
        &self,
        ids: SeriesInputIds,
        request: PageRequest,
    ) -> BdlResult<ResolvedSeriesPage>;
}

#[derive(Debug)]
pub struct CollectionResolver<A = BpiCollectionApi> {
    api: A,
}

#[derive(Debug)]
pub struct SeriesResolver<A = BpiSeriesApi> {
    api: A,
}

impl CollectionResolver<BpiCollectionApi> {
    pub async fn resolve_video_collection(
        &self,
        hint: super::video::VideoCollectionRef,
    ) -> BdlResult<NormalizedSourceTree> {
        let ids = CollectionInputIds {
            mid: hint.mid,
            season_id: hint.season_id,
        };
        let request = PageRequest::first(
            PagedSourceKind::Collection,
            Some(COLLECTION_API_MAX_PAGE_SIZE),
        );
        let mut page = self.api.archive_page(ids, request).await?;
        page.sections = hint.sections;
        Ok(collection_tree_from_page(page, None))
    }

    pub async fn resolve_section(
        &self,
        tree: &NormalizedSourceTree,
        ids: CollectionInputIds,
        group_id: &str,
    ) -> BdlResult<NormalizedSourceTree> {
        let invalid = |message: &str| BdlError::InvalidInput {
            message: message.into(),
        };
        let group = tree
            .groups
            .iter()
            .find(|g| g.id.0 == group_id && g.kind == "collection_section")
            .ok_or_else(|| invalid("找不到这个合集分组。"))?;
        let bvid = tree
            .groups
            .iter()
            .filter(|group| group.kind == "collection_section")
            .flat_map(|group| &group.items)
            .flat_map(|item| &item.parts)
            .find_map(|part| part.bvid.as_deref())
            .ok_or_else(|| invalid("合集缺少视频标识。"))?;
        let body = self.api.section_response(bvid).await?;
        let response: SectionResponse<SectionArchiveEpisode> = serde_json::from_slice(&body)
            .map_err(|error| BdlError::Bpi(format!("无法读取合集分组：{error}")))?;
        if response.code != 0 {
            return Err(BdlError::Bpi(format!(
                "读取合集分组失败，B 站错误码 {}",
                response.code
            )));
        }
        let season = response
            .data
            .and_then(|video| video.ugc_season)
            .filter(|season| season.id == ids.season_id)
            .ok_or_else(|| invalid("视频所属合集已发生变化，请重新解析。"))?;
        let mut offset = 0;
        let mut seen = std::collections::HashSet::new();
        for section in season.sections {
            if format!("group:{}:section:{}", tree.source.id.0, section.id) != group_id {
                offset += section.episodes.len();
                seen.extend(section.episodes.iter().map(|entry| entry.aid));
                continue;
            }
            let mut incoming = group.clone();
            incoming.items.clear();
            for (index, episode) in section.episodes.into_iter().enumerate() {
                if episode.aid == 0 || !seen.insert(episode.aid) {
                    continue;
                }
                if episode.bvid.trim().is_empty() {
                    return Err(invalid("分组内的视频缺少 BV 号，请刷新合集后重试。"));
                }
                let archive = episode.arc;
                let avatar = archive
                    .as_ref()
                    .and_then(|arc| arc.author.face.clone())
                    .and_then(non_empty);
                let parts = archive.as_ref().and_then(|arc| arc.videos);
                let display = episode_info(
                    Some(&episode.title),
                    archive.as_ref().and_then(|arc| arc.stat.as_ref()),
                );
                let video = ResolvedArchiveVideo {
                    aid: episode.aid,
                    bvid: episode.bvid,
                    title: episode.title,
                    owner_mid: archive.as_ref().map_or(ids.mid, |a| a.author.mid),
                    owner_name: archive
                        .as_ref()
                        .and_then(|a| non_empty(a.author.name.clone())),
                    cover_url: archive.as_ref().and_then(|a| non_empty(a.pic.clone())),
                    publish_date: archive
                        .as_ref()
                        .and_then(|a| bilibili_publish_date(a.pubdate)),
                    duration_seconds: archive.map(|a| a.duration),
                };
                // Archive-page position is unknown until that page is requested.
                let mut item = map_archive_item(&tree.source.id.0, video, 0);
                item.list_structure = multipart_structure(parts);
                item.owner_avatar_url = avatar;
                item.collection = Some(crate::model::VideoCollection {
                    cover_url: tree.source.cover_url.clone(),
                    section_cover_url: group.section_cover_url.clone(),
                    section_episode_count: group.section_count,
                    episode: display,
                    episode_count: tree.source.total_count,
                    section_count: Some(
                        tree.groups
                            .iter()
                            .filter(|g| g.kind == "collection_section")
                            .count(),
                    ),
                    season_id: ids.season_id,
                    title: tree.source.title.clone(),
                    section: non_empty(section.title.trim().to_owned()),
                    index: Some(offset + index + 1),
                });
                incoming.items.push(item);
            }
            incoming.section_count = Some(incoming.items.len());
            let page = NormalizedSourceTree {
                source: tree.source.clone(),
                groups: vec![incoming],
            };
            let mut merged = tree.clone();
            super::paged::merge_collection_page(&mut merged, page, false)?;
            if let Some(group) = merged
                .groups
                .iter_mut()
                .find(|group| group.id.0 == group_id)
            {
                group.items.sort_by_key(|item| {
                    item.collection
                        .as_ref()
                        .and_then(|c| c.index)
                        .unwrap_or(usize::MAX)
                });
            }
            return Ok(merged);
        }
        Err(invalid("这个分组已发生变化，请重新解析合集。"))
    }

    pub fn new() -> BdlResult<Self> {
        Ok(Self::with_api(BpiCollectionApi::new()?))
    }

    pub fn from_cookie(cookie: &str) -> BdlResult<Self> {
        BpiClient::builder()
            .cookie(cookie)
            .build()
            .map(Self::from_bpi_client)
            .map_err(|error| crate::error::bpi_error(error))
    }

    pub fn from_bpi_client(client: impl Into<Arc<BpiClient>>) -> Self {
        Self::with_api(BpiCollectionApi::from_client(client))
    }
}

impl SeriesResolver<BpiSeriesApi> {
    pub fn new() -> BdlResult<Self> {
        Ok(Self::with_api(BpiSeriesApi::new()?))
    }

    pub fn from_cookie(cookie: &str) -> BdlResult<Self> {
        BpiClient::builder()
            .cookie(cookie)
            .build()
            .map(Self::from_bpi_client)
            .map_err(|error| crate::error::bpi_error(error))
    }

    pub fn from_bpi_client(client: impl Into<Arc<BpiClient>>) -> Self {
        Self::with_api(BpiSeriesApi::from_client(client))
    }
}

impl<A> CollectionResolver<A> {
    pub fn with_api(api: A) -> Self {
        Self { api }
    }
}

impl<A> SeriesResolver<A> {
    pub fn with_api(api: A) -> Self {
        Self { api }
    }
}

impl<A> CollectionResolver<A>
where
    A: CollectionApi,
{
    pub async fn resolve_page(
        &self,
        ids: CollectionInputIds,
        request: PageRequest,
    ) -> BdlResult<NormalizedSourceTree> {
        let page = self.api.collection_page(ids, request).await?;
        Ok(collection_tree_from_page(page, None))
    }
}

impl<A> SeriesResolver<A>
where
    A: SeriesApi,
{
    pub async fn resolve_page(
        &self,
        ids: SeriesInputIds,
        request: PageRequest,
    ) -> BdlResult<NormalizedSourceTree> {
        let page = self.api.series_page(ids, request).await?;
        Ok(series_tree_from_page(page, None))
    }
}

#[async_trait]
impl<A> Resolver for CollectionResolver<A>
where
    A: CollectionApi,
{
    async fn resolve(
        &self,
        input: ClassifiedInput,
        _options: ResolveOptions,
    ) -> BdlResult<NormalizedSourceTree> {
        let ClassifiedInput::Collection { raw_url } = input else {
            return Err(BdlError::UnsupportedSource {
                kind: source_kind_name(input.source_kind()).to_owned(),
            });
        };

        let ids = collection_ids_from_url(&raw_url)?;
        let request = PageRequest::first(
            PagedSourceKind::Collection,
            Some(COLLECTION_API_MAX_PAGE_SIZE),
        );
        let page = self.api.collection_page(ids, request).await?;

        Ok(collection_tree_from_page(page, Some(raw_url)))
    }
}

#[async_trait]
impl<A> Resolver for SeriesResolver<A>
where
    A: SeriesApi,
{
    async fn resolve(
        &self,
        input: ClassifiedInput,
        _options: ResolveOptions,
    ) -> BdlResult<NormalizedSourceTree> {
        let ClassifiedInput::Series { raw_url } = input else {
            return Err(BdlError::UnsupportedSource {
                kind: source_kind_name(input.source_kind()).to_owned(),
            });
        };

        let ids = series_ids_from_url(&raw_url)?;
        let request = PageRequest::first(PagedSourceKind::Series, Some(SERIES_API_MAX_PAGE_SIZE));
        let page = self.api.series_page(ids, request).await?;

        Ok(series_tree_from_page(page, Some(raw_url)))
    }
}

pub struct BpiCollectionApi {
    client: Arc<BpiClient>,
}

pub struct BpiSeriesApi {
    client: Arc<BpiClient>,
}

impl BpiCollectionApi {
    async fn archive_page(
        &self,
        ids: CollectionInputIds,
        request: PageRequest,
    ) -> BdlResult<ResolvedCollectionPage> {
        let mid = Mid::new(ids.mid).map_err(|error| crate::error::bpi_error(error))?;
        let season_id =
            SeasonId::new(ids.season_id).map_err(|error| crate::error::bpi_error(error))?;
        let params = VideoCollectionSeasonsArchivesParams::new(mid, season_id)
            .with_sort_reverse(false)
            .with_page_num(u64::from(request.page_number))
            .map_err(|error| crate::error::bpi_error(error))?
            .with_page_size(u64::from(request.page_size))
            .map_err(|error| crate::error::bpi_error(error))?;
        let data = self
            .client
            .video()
            .seasons_archives_list(params)
            .await
            .map_err(|error| crate::error::bpi_error(error))?;

        Ok(ResolvedCollectionPage::from_bpi(data, request))
    }

    async fn section_response(&self, bvid: &str) -> BdlResult<Vec<u8>> {
        let response = bpi_rs::transport::ReqwestTransport::send_request_builder(
            self.client
                .get("https://api.bilibili.com/x/web-interface/view")
                .query(&[("bvid", bvid)]),
            "collection-sections",
        )
        .await
        .map_err(crate::error::bpi_error)?;
        Ok(response.body.to_vec())
    }

    pub fn new() -> BdlResult<Self> {
        BpiClient::new()
            .map(Self::from_client)
            .map_err(|error| crate::error::bpi_error(error))
    }

    pub fn from_client(client: impl Into<Arc<BpiClient>>) -> Self {
        Self {
            client: client.into(),
        }
    }
}

impl BpiSeriesApi {
    pub fn new() -> BdlResult<Self> {
        BpiClient::new()
            .map(Self::from_client)
            .map_err(|error| crate::error::bpi_error(error))
    }

    pub fn from_client(client: impl Into<Arc<BpiClient>>) -> Self {
        Self {
            client: client.into(),
        }
    }
}

#[async_trait]
impl CollectionApi for BpiCollectionApi {
    async fn collection_page(
        &self,
        ids: CollectionInputIds,
        request: PageRequest,
    ) -> BdlResult<ResolvedCollectionPage> {
        let mut page = self.archive_page(ids, request).await?;
        // Enrichment failure must never make an otherwise downloadable page fail.
        if let Some(video) = page.videos.first()
            && let Ok(body) = self.section_response(&video.bvid).await
        {
            page.sections = decode_sections(&body, ids.season_id).unwrap_or_default();
        }
        Ok(page)
    }
}

#[async_trait]
impl SeriesApi for BpiSeriesApi {
    async fn series_page(
        &self,
        ids: SeriesInputIds,
        request: PageRequest,
    ) -> BdlResult<ResolvedSeriesPage> {
        let info_params = VideoCollectionSeriesInfoParams::new(ids.series_id)
            .map_err(|error| crate::error::bpi_error(error))?;
        let info = self
            .client
            .video()
            .series_info(info_params)
            .await
            .map_err(|error| crate::error::bpi_error(error))?;
        let mid = ids.mid.unwrap_or(info.meta.mid);
        let params = VideoCollectionSeriesArchivesParams::new(
            Mid::new(mid).map_err(|error| crate::error::bpi_error(error))?,
            ids.series_id,
        )
        .map_err(|error| crate::error::bpi_error(error))?
        .with_sort(CollectionArchiveSort::Asc)
        .with_page_num(u64::from(request.page_number))
        .map_err(|error| crate::error::bpi_error(error))?
        .with_page_size(u64::from(request.page_size))
        .map_err(|error| crate::error::bpi_error(error))?;
        let archives = self
            .client
            .video()
            .series_archives(params)
            .await
            .map_err(|error| crate::error::bpi_error(error))?;

        Ok(ResolvedSeriesPage::from_bpi(info, archives, request))
    }
}

impl ResolvedCollectionPage {
    fn from_bpi(data: GetSeasonsArchivesData, fallback_request: PageRequest) -> Self {
        let meta = data.meta;
        let request =
            page_request_from_bpi(data.page.page_num, data.page.page_size, fallback_request);
        let total_count = usize::try_from(meta.total)
            .ok()
            .or_else(|| usize::try_from(data.page.total).ok());
        let videos = data
            .archives
            .into_iter()
            .filter_map(|archive| ResolvedArchiveVideo::from_archive(meta.mid, None, archive))
            .collect();

        Self {
            mid: meta.mid,
            season_id: meta.season_id,
            cover_url: non_empty(meta.cover),
            sections: Vec::new(),
            title: meta.name,
            owner_name: None,
            request,
            total_count,
            videos,
        }
    }
}

impl ResolvedSeriesPage {
    fn from_bpi(
        info: GetSeriesData,
        archives: GetSeriesArchivesData,
        fallback_request: PageRequest,
    ) -> Self {
        let meta = info.meta;
        let request = page_request_from_bpi(
            archives.page.page_num,
            archives.page.page_size,
            fallback_request,
        );
        let total_count = usize::try_from(meta.total)
            .ok()
            .or_else(|| usize::try_from(archives.page.total).ok());
        let owner_name = non_empty(meta.creator);
        let videos = archives
            .archives
            .into_iter()
            .filter_map(|archive| {
                ResolvedArchiveVideo::from_archive(meta.mid, owner_name.clone(), archive)
            })
            .collect();

        Self {
            mid: meta.mid,
            series_id: meta.series_id,
            title: meta.name,
            owner_name,
            request,
            total_count,
            videos,
        }
    }
}

impl ResolvedArchiveVideo {
    fn from_archive(owner_mid: u64, owner_name: Option<String>, archive: Archive) -> Option<Self> {
        (!archive.bvid.trim().is_empty()).then_some(Self {
            aid: archive.aid,
            bvid: archive.bvid,
            title: archive.title,
            owner_mid,
            owner_name,
            publish_date: bilibili_publish_date(archive.pubdate),
            cover_url: non_empty(archive.pic),
            duration_seconds: Some(archive.duration),
        })
    }
}

pub fn collection_ids_from_url(raw_url: &str) -> BdlResult<CollectionInputIds> {
    let url = Url::parse(raw_url).map_err(|_| BdlError::InvalidInput {
        message: "无法识别合集链接。".to_owned(),
    })?;
    let segments = path_segments(&url);
    let mid = query_u64(&url, &["mid", "owner_mid"])
        .or_else(|| mid_from_path(&url, &segments))
        .ok_or_else(|| BdlError::InvalidInput {
            message: "合集链接缺少 UP 主 mid，无法调用合集分页接口。".to_owned(),
        })?;
    let season_id = query_u64(&url, &["season_id"])
        .or_else(|| channel_detail_id(&url, &segments, "collectiondetail"))
        .or_else(|| list_id_from_space_path(&url, &segments, &["season", "collection"]))
        .or_else(|| collected_favorite_id(&url, &segments))
        .ok_or_else(|| BdlError::InvalidInput {
            message: "合集链接缺少 season_id 参数。".to_owned(),
        })?;

    Ok(CollectionInputIds { mid, season_id })
}

pub fn series_ids_from_url(raw_url: &str) -> BdlResult<SeriesInputIds> {
    let url = Url::parse(raw_url).map_err(|_| BdlError::InvalidInput {
        message: "无法识别系列链接。".to_owned(),
    })?;
    let segments = path_segments(&url);
    let mid = query_u64(&url, &["mid", "owner_mid"]).or_else(|| mid_from_path(&url, &segments));
    let series_id = query_u64(&url, &["series_id", "sid"])
        .or_else(|| list_id_from_space_path(&url, &segments, &["series"]))
        .ok_or_else(|| BdlError::InvalidInput {
            message: "系列链接缺少 series_id 参数。".to_owned(),
        })?;

    Ok(SeriesInputIds { mid, series_id })
}

fn collection_tree_from_page(
    page: ResolvedCollectionPage,
    input_override: Option<String>,
) -> NormalizedSourceTree {
    let page_state = page_state(page.request, page.videos.len(), page.total_count);
    let title = source_title(&page.title, || format!("合集 {}", page.season_id));
    let source_key = format!("collection:{}:{}", page.mid, page.season_id);
    let items = page
        .videos
        .into_iter()
        .enumerate()
        .map(|(offset, video)| {
            let mut item = map_archive_item(
                &source_key,
                video,
                super::paged::page_item_index(page.request, offset),
            );
            item.collection = Some(crate::model::VideoCollection {
                cover_url: page.cover_url.clone(),
                section_cover_url: None,
                section_episode_count: None,
                episode: None,
                episode_count: page.total_count,
                section_count: (!page.sections.is_empty()).then_some(page.sections.len()),
                season_id: page.season_id,
                title: title.clone(),
                section: None,
                index: Some(item.nfo_metadata.index),
            });
            item
        })
        .collect::<Vec<_>>();

    let loaded_count = items.len();
    let groups = collection_groups(
        &source_key,
        &title,
        items,
        &page.sections,
        page_state.clone(),
    );
    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: page.cover_url,
            id: SourceId(source_key.clone()),
            kind: SourceKind::Collection,
            input: input_override.unwrap_or_else(|| {
                format!(
                    "https://space.bilibili.com/{}/lists/{}?type=season",
                    page.mid, page.season_id
                )
            }),
            title,
            loaded_count,
            total_count: page.total_count,
            has_more: page_state.has_more,
        },
        groups,
    }
}

fn collection_groups(
    source_key: &str,
    title: &str,
    items: Vec<NormalizedItem>,
    sections: &[CollectionSection],
    page: crate::model::PageState,
) -> Vec<NormalizedGroup> {
    let mut seen = std::collections::HashSet::new();
    let sections: Vec<_> = sections
        .iter()
        .filter(|section| section.id > 0 && seen.insert(section.id))
        .collect();
    if sections.is_empty() {
        return vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId(format!("group:{source_key}")),
            kind: "collection".into(),
            title: title.into(),
            items,
            page: Some(page),
        }];
    }
    let mut groups: Vec<_> = sections
        .iter()
        .map(|section| NormalizedGroup {
            section_count: Some(0),
            section_cover_url: section.cover_url(),
            id: GroupId(format!("group:{source_key}:section:{}", section.id)),
            kind: "collection_section".into(),
            title: source_title(&section.title, || format!("分组 {}", section.id)),
            items: vec![],
            page: Some(page.clone()),
        })
        .collect();
    let mut membership = std::collections::HashMap::new();
    let mut offset = 0;
    for (index, section) in sections.iter().enumerate() {
        let before = membership.len();
        for (position, episode) in section.episodes.iter().enumerate() {
            if episode.aid > 0 {
                membership
                    .entry(episode.aid)
                    .or_insert((index, offset + position + 1, episode));
            }
        }
        groups[index].section_count = Some(membership.len() - before);
        offset += section.episodes.len();
    }
    let mut unassigned = vec![];
    for mut item in items {
        if let Some((index, position, episode)) = item
            .parts
            .first()
            .and_then(|part| part.aid)
            .and_then(|aid| membership.get(&aid))
        {
            if let Some(author) = episode.arc.as_ref().and_then(|arc| arc.author.as_ref()) {
                item.owner_mid = Some(author.mid);
                item.owner_name = non_empty(author.name.clone());
                item.owner_avatar_url = author.face.clone().and_then(non_empty);
            }
            item.list_structure =
                multipart_structure(episode.arc.as_ref().and_then(|arc| arc.videos));
            if let Some(collection) = &mut item.collection {
                collection.section = non_empty(sections[*index].title.trim().to_owned());
                collection
                    .section_cover_url
                    .clone_from(&groups[*index].section_cover_url);
                collection.section_episode_count = groups[*index].section_count;
                collection.index = Some(*position);
                collection.episode = episode_info(
                    episode.title.as_deref(),
                    episode.arc.as_ref().and_then(|arc| arc.stat.as_ref()),
                );
            }
            groups[*index].items.push(item);
        } else {
            unassigned.push(item);
        }
    }
    if !unassigned.is_empty() {
        groups.push(NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId(format!("group:{source_key}")),
            kind: "collection".into(),
            title: "其他视频".into(),
            items: unassigned,
            page: Some(page),
        });
    }
    groups
}

fn series_tree_from_page(
    page: ResolvedSeriesPage,
    input_override: Option<String>,
) -> NormalizedSourceTree {
    let page_state = page_state(page.request, page.videos.len(), page.total_count);
    let title = source_title(&page.title, || format!("系列 {}", page.series_id));
    let source_key = format!("series:{}:{}", page.mid, page.series_id);
    let items = page
        .videos
        .into_iter()
        .enumerate()
        .map(|(offset, video)| {
            map_archive_item(
                &source_key,
                video,
                super::paged::page_item_index(page.request, offset),
            )
        })
        .collect::<Vec<_>>();

    NormalizedSourceTree {
        source: SourceSummary {
            cover_url: None,
            id: SourceId(source_key.clone()),
            kind: SourceKind::Series,
            input: input_override.unwrap_or_else(|| {
                format!(
                    "https://space.bilibili.com/{}/lists/{}?type=series",
                    page.mid, page.series_id
                )
            }),
            title: title.clone(),
            loaded_count: items.len(),
            total_count: page.total_count,
            has_more: page_state.has_more,
        },
        groups: vec![NormalizedGroup {
            section_count: None,
            section_cover_url: None,
            id: GroupId(format!("group:{source_key}")),
            kind: "series".to_owned(),
            title,
            items,
            page: Some(page_state),
        }],
    }
}

fn multipart_structure(parts: Option<u32>) -> Option<crate::model::VideoListStructure> {
    parts
        .filter(|count| *count > 1)
        .map(|count| crate::model::VideoListStructure::MultiPart { count })
}

fn map_archive_item(source_key: &str, video: ResolvedArchiveVideo, index: usize) -> NormalizedItem {
    let video_key = format!("{source_key}:{}", video.bvid);

    NormalizedItem {
        statistics: None,
        list_structure: None,
        episode_number: None,
        collection: None,
        nfo_metadata: crate::nfo::NfoMetadata {
            index,
            ..Default::default()
        },
        id: ItemId(format!("item:{video_key}")),
        title: video.title.clone(),
        owner_name: video.owner_name.clone(),
        owner_avatar_url: None,
        owner_mid: Some(video.owner_mid),
        publish_date: video.publish_date,
        cover_url: video.cover_url.clone(),
        duration_seconds: video.duration_seconds,
        parts: vec![NormalizedPart {
            id: PartId(format!("part:{video_key}")),
            title: video.title,
            aid: Some(video.aid),
            bvid: Some(video.bvid),
            cid: None,
            duration_seconds: video.duration_seconds,
            streams: Vec::new(),
            assets: vec![AssetKind::Cover.with_policy(FetchPolicy::OnDemand)],
        }],
    }
}

fn page_request_from_bpi(page_number: u64, page_size: u64, fallback: PageRequest) -> PageRequest {
    PageRequest {
        page_number: positive_u32(page_number).unwrap_or(fallback.page_number),
        page_size: positive_u32(page_size).unwrap_or(fallback.page_size),
    }
}

fn positive_u32(value: u64) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value > 0)
}

fn path_segments(url: &Url) -> Vec<&str> {
    url.path_segments()
        .map(|segments| segments.filter(|segment| !segment.is_empty()).collect())
        .unwrap_or_default()
}

fn mid_from_path(url: &Url, segments: &[&str]) -> Option<u64> {
    if is_space_host(url.host_str()?) {
        return segments.first()?.parse::<u64>().ok();
    }

    if path_starts_with(segments, &["medialist", "play"]) {
        return segments.get(2)?.parse::<u64>().ok();
    }

    None
}

fn list_id_from_space_path(url: &Url, segments: &[&str], allowed_types: &[&str]) -> Option<u64> {
    if !is_space_host(url.host_str()?)
        || !segments
            .get(1)
            .is_some_and(|segment| segment.eq_ignore_ascii_case("lists"))
    {
        return None;
    }

    let list_type = query_value(url, "type")?;
    if !allowed_types
        .iter()
        .any(|allowed| list_type.eq_ignore_ascii_case(allowed))
    {
        return None;
    }

    segments.get(2)?.parse::<u64>().ok()
}

fn collected_favorite_id(url: &Url, segments: &[&str]) -> Option<u64> {
    if !is_space_host(url.host_str()?)
        || !segments
            .get(1)
            .is_some_and(|segment| segment.eq_ignore_ascii_case("favlist"))
        || !query_value(url, "ftype")?.eq_ignore_ascii_case("collect")
        || !query_value(url, "ctype")?.eq_ignore_ascii_case("21")
    {
        return None;
    }

    query_u64(url, &["fid"])
}

fn channel_detail_id(url: &Url, segments: &[&str], detail: &str) -> Option<u64> {
    (is_space_host(url.host_str()?) && is_space_channel_path(segments, detail))
        .then(|| query_u64(url, &["sid"]))
        .flatten()
}

fn query_u64(url: &Url, keys: &[&str]) -> Option<u64> {
    url.query_pairs().find_map(|(key, value)| {
        keys.iter()
            .any(|expected| key == *expected)
            .then(|| value.parse::<u64>().ok().filter(|value| *value > 0))
            .flatten()
    })
}

fn query_value(url: &Url, key: &str) -> Option<String> {
    url.query_pairs()
        .find_map(|(name, value)| (name == key).then(|| value.into_owned()))
}

fn path_starts_with(segments: &[&str], prefix: &[&str]) -> bool {
    segments
        .iter()
        .zip(prefix.iter())
        .all(|(segment, expected)| segment.eq_ignore_ascii_case(expected))
        && segments.len() >= prefix.len()
}

fn is_space_host(host: &str) -> bool {
    host.eq_ignore_ascii_case("space.bilibili.com")
}

fn source_title(title: &str, fallback: impl FnOnce() -> String) -> String {
    if title.trim().is_empty() {
        fallback()
    } else {
        title.to_owned()
    }
}

fn source_kind_name(kind: SourceKind) -> &'static str {
    match kind {
        SourceKind::Video => "video",
        SourceKind::Bangumi => "bangumi",
        SourceKind::Cheese => "cheese",
        SourceKind::Favorite => "favorite",
        SourceKind::WatchLater => "watch_later",
        SourceKind::Collection => "collection",
        SourceKind::Series => "series",
        SourceKind::Uploader => "uploader",
        SourceKind::Unknown => "unknown",
    }
}

fn non_empty(value: String) -> Option<String> {
    (!value.trim().is_empty()).then_some(value)
}

#[cfg(test)]
mod section_tests {
    use super::*;
    fn fixture(page_number: u32, aids: &[u64], sections: bool) -> NormalizedSourceTree {
        collection_tree_from_page(
            ResolvedCollectionPage {
                mid: 1,
                season_id: 2,
                cover_url: None,
                title: "合集".into(),
                owner_name: None,
                request: PageRequest {
                    page_number,
                    page_size: 2,
                },
                total_count: Some(5),
                sections: if sections {
                    vec![
                        CollectionSection {
                            id: 10,
                            title: "A".into(),
                            episodes: vec![
                                CollectionSectionEpisode {
                                    title: None,
                                    aid: 1,
                                    arc: None,
                                },
                                CollectionSectionEpisode {
                                    title: None,
                                    aid: 3,
                                    arc: None,
                                },
                            ],
                        },
                        CollectionSection {
                            id: 20,
                            title: "B".into(),
                            episodes: vec![
                                CollectionSectionEpisode {
                                    title: None,
                                    aid: 2,
                                    arc: None,
                                },
                                CollectionSectionEpisode {
                                    title: None,
                                    aid: 4,
                                    arc: None,
                                },
                            ],
                        },
                    ]
                } else {
                    vec![]
                },
                videos: aids
                    .iter()
                    .map(|aid| ResolvedArchiveVideo {
                        aid: *aid,
                        bvid: format!("BV{aid}"),
                        title: format!("视频{aid}"),
                        owner_mid: 1,
                        owner_name: None,
                        publish_date: None,
                        cover_url: None,
                        duration_seconds: None,
                    })
                    .collect(),
            },
            None,
        )
    }
    #[test]
    fn optional_metadata_checks_identity_and_can_fail_without_losing_archives() {
        assert!(decode_sections(br#"{"code":-1,"data":null}"#, 2).is_none());
        assert!(
            decode_sections(
                br#"{"code":0,"data":{"ugc_season":{"id":99,"sections":[]}}}"#,
                2
            )
            .is_none()
        );
        let tree = fixture(1, &[1, 2], false);
        assert_eq!(tree.groups.len(), 1);
        assert_eq!(tree.source.loaded_count, 2);
        let group = &tree.groups[0];
        let single = collection_groups(
            "fixture",
            "合集",
            group.items.clone(),
            &[CollectionSection {
                id: 8,
                title: "唯一小节".into(),
                episodes: vec![serde_json::from_str(r#"{"aid":2,"title":"Short title","arc":{"stat":{"view":321,"danmaku":0}}}"#).unwrap()],
            }],
            group.page.clone().unwrap(),
        );
        let item = &single[0].items[0];
        let episode = item.collection.as_ref().unwrap().episode.as_ref().unwrap();
        assert_eq!(episode.title.as_deref(), Some("Short title"));
        assert_eq!(episode.play_count, Some(321));
        assert_eq!(episode.danmaku_count, Some(0));
        assert_eq!(item.title, "视频2");
        assert_eq!(item.parts[0].aid, Some(2));
        assert_eq!(
            single[0].items[0]
                .collection
                .as_ref()
                .unwrap()
                .section
                .as_deref(),
            Some("唯一小节")
        );
        assert_eq!(single[1].title, "其他视频");
        assert!(
            single[1].items[0]
                .collection
                .as_ref()
                .unwrap()
                .section
                .is_none()
        );
    }
    #[test]
    fn all_sections_merge_across_pages_without_duplicate_or_lost_hydrated_items() {
        let mut tree = fixture(1, &[1, 2], true);
        assert_eq!(
            tree.groups
                .iter()
                .map(|g| g.title.as_str())
                .collect::<Vec<_>>(),
            vec!["A", "B"]
        );
        tree.groups[0].items[0].parts[0].cid = Some(999);
        super::super::paged::merge_collection_page(&mut tree, fixture(2, &[1, 3, 4], true), true)
            .unwrap();
        assert_eq!(tree.source.loaded_count, 4);
        assert_eq!(tree.groups[0].items.len(), 2);
        assert_eq!(tree.groups[1].items.len(), 2);
        assert_eq!(tree.groups[0].items[0].parts[0].cid, Some(999));
        super::super::paged::merge_collection_page(&mut tree, fixture(3, &[5], true), true)
            .unwrap();
        assert_eq!(tree.source.loaded_count, 5);
        assert!(!tree.source.has_more);
        assert_eq!(tree.groups.last().unwrap().title, "其他视频");
        assert!(
            tree.groups
                .iter()
                .all(|g| g.page.as_ref().unwrap().page_number == 3)
        );
    }
    #[test]
    fn recovered_section_metadata_moves_existing_items_without_losing_hydration() {
        let mut tree = fixture(1, &[1, 2], false);
        tree.groups[0].items[0].parts[0].cid = Some(999);
        super::super::paged::merge_collection_page(&mut tree, fixture(1, &[1, 2], true), false)
            .unwrap();
        assert_eq!(tree.source.loaded_count, 2);
        assert_eq!(
            tree.groups.iter().find(|g| g.title == "A").unwrap().items[0].parts[0].cid,
            Some(999)
        );
    }
    #[tokio::test]
    #[ignore = "public Bilibili API availability"]
    async fn live_collection_sections() {
        let resolver = CollectionResolver::new().unwrap();
        let ids = CollectionInputIds {
            mid: 736897,
            season_id: 7774115,
        };
        let tree = resolver
            .resolve_page(
                ids,
                PageRequest {
                    page_number: 1,
                    page_size: 1,
                },
            )
            .await
            .unwrap();
        assert!(
            tree.groups
                .iter()
                .filter(|g| g.kind == "collection_section")
                .count()
                >= 3
        );
        assert_eq!(
            tree.groups.iter().map(|g| g.items.len()).sum::<usize>(),
            tree.source.loaded_count
        );
        let target = tree
            .groups
            .iter()
            .find(|g| g.items.is_empty() && g.section_count.unwrap_or(0) > 0)
            .unwrap();
        let result = resolver
            .resolve_section(&tree, ids, &target.id.0)
            .await
            .unwrap();
        for (before, after) in tree.groups.iter().zip(&result.groups) {
            assert_eq!(
                before.page.as_ref().unwrap().page_number,
                after.page.as_ref().unwrap().page_number
            );
            if before.id == target.id {
                assert_eq!(Some(after.items.len()), target.section_count);
                assert!(after.items.iter().all(|item| item.parts[0].bvid.is_some()));
            } else {
                assert_eq!(before.items, after.items);
            }
        }
        assert_eq!(
            result.source.loaded_count,
            tree.source.loaded_count + target.section_count.unwrap()
        );
    }
}
