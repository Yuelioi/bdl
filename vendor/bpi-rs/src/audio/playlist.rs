//! 移动网页的公开歌单。歌单说明和本次可见的曲目由同一个请求返回。
//! 只建模曲目元数据，不获取音频文件或申请播放许可。

use super::AudioClient;
use crate::{BilibiliRequest, BpiError, BpiResult};
use serde::Deserialize;
use std::num::NonZeroU64;

const PLAYLISTS: &str = "https://api.bilibili.com/audio/music-service-c/h5/menus";

/// 歌单和按展示顺序排列的曲目。上游菜单字段的原始拼写为 menusRespones。
#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct AudioPlaylist {
    #[serde(rename = "menusRespones")]
    pub menu: PlaylistInfo,
    #[serde(rename = "songsList")]
    pub songs: Vec<PlaylistSong>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PlaylistInfo {
    pub menu_id: u64,
    pub title: String,
    pub cover_url: String,
    pub intro: Option<String>,
    /// 页面标注的总曲目数。实际可见数量请读取 songs.len()。
    pub song_num: u64,
    pub uid: u64,
    pub uname: Option<String>,
    pub ctime: i64,
    pub play_num: Option<u64>,
    pub collect_num: Option<u64>,
    pub comment_num: Option<u64>,
    pub is_off: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[non_exhaustive]
pub struct PlaylistSong {
    pub song_id: u64,
    pub title: String,
    pub duration: u64,
    pub status: i64,
    pub mid: u64,
    pub author: Option<String>,
    pub uploader_name: Option<String>,
    pub intro: Option<String>,
    pub cover_url: Option<String>,
    pub ctime: i64,
    pub mtime: Option<i64>,
    pub album_id: Option<u64>,
    pub is_off: Option<i64>,
    pub is_pay: Option<i64>,
    pub play_num: Option<u64>,
    pub comment_num: Option<u64>,
    /// 关联视频的稿件编号在此协议中为字符串。
    pub avid: Option<String>,
    pub bvid: Option<String>,
    pub cid: Option<u64>,
}

impl AudioClient<'_> {
    /// 获取歌单和可见曲目。传入歌单编号，例如 am10627 的 10627。
    pub async fn playlist(&self, menu_id: u64) -> BpiResult<AudioPlaylist> {
        let id = NonZeroU64::new(menu_id)
            .ok_or_else(|| BpiError::invalid_parameter("menu_id", "歌单编号必须大于零"))?;
        self.client
            .get(&format!("{PLAYLISTS}/{id}"))
            .send_bpi_payload("audio.playlist")
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ApiEnvelope, BpiClient};

    #[test]
    fn playlist_rejects_a_zero_id_before_request() -> BpiResult<()> {
        let client = BpiClient::new()?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("test runtime");
        assert!(matches!(
            runtime.block_on(client.audio().playlist(0)),
            Err(BpiError::InvalidParameter {
                field: "menu_id",
                ..
            })
        ));
        Ok(())
    }

    #[test]
    fn playlist_preserves_the_displayed_count_and_visible_rows() -> BpiResult<()> {
        let data = ApiEnvelope::<AudioPlaylist>::from_slice(
            br#"{"code":0,"data":{
            "menusRespones":{"menuId":1,"title":"menu","coverUrl":"","songNum":3,"uid":1,"ctime":0},
            "songsList":[{"song_id":18446744073709551615,"title":"song","duration":1,
                 "mid":2,"status":-1,"ctime":0,"avid":"12"}]
        }}"#,
        )?
        .into_payload()?;
        assert_eq!(data.menu.song_num, 3);
        assert_eq!(data.songs.len(), 1);
        assert_eq!(
            (data.songs[0].song_id, data.songs[0].status),
            (u64::MAX, -1)
        );
        assert_eq!(data.songs[0].avid.as_deref(), Some("12"));
        Ok(())
    }
}
