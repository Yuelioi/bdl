//! 根据实际返回的一段弹幕计算密度。此结果仅表示弹幕条数，不能当作平台播放热度。
use super::DanmakuSegment;
use std::{collections::BTreeMap, num::NonZeroU32};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DensityBucket {
    /// 从视频开头起算，单位为秒。区间含起点、不含终点。
    pub start_second: u32,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SegmentDensity {
    pub bucket_seconds: u32,
    /// 不包含负进度的异常条目。
    pub counted: usize,
    pub skipped: usize,
    /// 只列该分段含有弹幕的区间，按起点升序。缺少区间不代表全片无人观看。
    pub buckets: Vec<DensityBucket>,
}

impl DanmakuSegment {
    /// 使用视频绝对时间分桶，不会把其它分段、用户标识或弹幕文字带入结果。
    pub fn density(&self, bucket_seconds: NonZeroU32) -> SegmentDensity {
        let step = bucket_seconds.get();
        let mut counts = BTreeMap::new();
        let mut skipped = 0;
        for elem in &self.elems {
            let Ok(ms) = u32::try_from(elem.progress) else {
                skipped += 1;
                continue;
            };
            let start = (ms / 1000 / step) * step;
            *counts.entry(start).or_insert(0) += 1;
        }
        let buckets = counts
            .into_iter()
            .map(|(start_second, count)| DensityBucket {
                start_second,
                count,
            })
            .collect();
        SegmentDensity {
            bucket_seconds: step,
            counted: self.elems.len() - skipped,
            skipped,
            buckets,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_absolute_time_and_separates_boundaries() {
        let mut segment = DanmakuSegment::default();
        let step = NonZeroU32::new(5).unwrap();
        assert!(segment.density(step).buckets.is_empty());
        for progress in [365000, 360200, 364999, -1, 380000] {
            segment.elems.push(crate::danmaku::DanmakuElement {
                progress,
                ..Default::default()
            });
        }
        let d = segment.density(step);
        assert_eq!((d.counted, d.skipped), (4, 1));
        assert_eq!(
            d.buckets
                .iter()
                .map(|b| (b.start_second, b.count))
                .collect::<Vec<_>>(),
            [(360, 2), (365, 1), (380, 1)]
        );
    }
}
