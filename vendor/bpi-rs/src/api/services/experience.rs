//! 汇总当前经验明细中能确认的当日收支。记录并不等同于任务状态。
use crate::{BpiError, BpiResult, api::models::user::ExperienceLog};
use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, Utc};
use serde::Serialize;
use std::collections::BTreeMap;

/// 范围仅限平台返回的经验明细。即使完整，也不代表所有任务已结算。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExperienceCoverage {
    /// 返回的记录数匹配，时间均可用，并有当日记录。
    Complete,
    /// 能汇总部分记录，但列表不全或部分时间无法核实。
    Partial,
    /// 没有能确认属于当日的记录，不能断言经验变化为零。
    Unknown,
}

/// 只按明确的经验来源分组。未知原因不返回原文。
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ExperienceReason {
    Login,
    Watch,
    Share,
    Coin,
    Other,
}

impl ExperienceReason {
    fn classify(reason: &str) -> Self {
        match reason.trim() {
            "登录" | "登录奖励" | "每日登录" | "每日登录奖励" => Self::Login,
            "观看视频" | "每日观看视频" | "观看视频奖励" => Self::Watch,
            "分享视频" | "每日分享视频" | "分享视频奖励" => Self::Share,
            "投币" | "投币奖励" | "视频投币" | "投币获得经验" => Self::Coin,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ExperienceTotals {
    pub entries: usize,
    pub earned: u64,
    /// 扣减量，始终为非负数。
    pub deducted: u64,
    pub net: i64,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ExperienceSummary {
    /// 北京日期，UTC+08:00。
    pub date: NaiveDate,
    pub status: ExperienceCoverage,
    /// 只有可确认的当日记录才产生合计。净值可为零。
    pub totals: Option<ExperienceTotals>,
    pub by_reason: BTreeMap<ExperienceReason, ExperienceTotals>,
    /// 列表缺失或实际条数与平台声明不一致。
    pub incomplete_list: bool,
    /// 有记录的时间不可解析或日期晚于今天。
    pub unusable_time: bool,
}

// 分开累加，避免正负相抵掩盖溢出，或因服务器返回的顺序改变结果。
#[derive(Default)]
struct Tally {
    entries: usize,
    earned: u64,
    deducted: u64,
}

fn overflow() -> BpiError {
    BpiError::parse("经验合计超出可表示的范围")
}

impl Tally {
    fn add(&mut self, delta: i64) -> BpiResult<()> {
        let sum = if delta < 0 {
            &mut self.deducted
        } else {
            &mut self.earned
        };
        *sum = sum.checked_add(delta.unsigned_abs()).ok_or_else(overflow)?;
        self.entries += 1;
        Ok(())
    }

    fn finish(self) -> BpiResult<ExperienceTotals> {
        let net = i128::from(self.earned) - i128::from(self.deducted);
        Ok(ExperienceTotals {
            entries: self.entries,
            earned: self.earned,
            deducted: self.deducted,
            net: i64::try_from(net).map_err(|_| overflow())?,
        })
    }
}

impl ExperienceLog {
    /// 以指定时刻所在的北京时间自然日汇总，不发请求，不推断未列出的记录。
    pub fn summary_at(&self, now: DateTime<Utc>) -> BpiResult<ExperienceSummary> {
        let beijing = FixedOffset::east_opt(8 * 3600).expect("UTC+08:00");
        let date = now.with_timezone(&beijing).date_naive();
        let rows = self.list.as_deref().unwrap_or_default();
        let incomplete_list =
            self.list.is_none() || u64::try_from(rows.len()).ok() != Some(self.count);
        let mut unusable_time = false;
        let mut total = Tally::default();
        let mut groups = BTreeMap::<ExperienceReason, Tally>::new();
        for row in rows {
            let Ok(time) = NaiveDateTime::parse_from_str(&row.time, "%Y-%m-%d %H:%M:%S") else {
                unusable_time = true;
                continue;
            };
            if time.date() != date {
                unusable_time |= time.date() > date;
                continue;
            }
            total.add(row.delta)?;
            groups
                .entry(ExperienceReason::classify(&row.reason))
                .or_default()
                .add(row.delta)?;
        }
        let status = if total.entries == 0 {
            ExperienceCoverage::Unknown
        } else if incomplete_list || unusable_time {
            ExperienceCoverage::Partial
        } else {
            ExperienceCoverage::Complete
        };
        Ok(ExperienceSummary {
            date,
            status,
            totals: (total.entries != 0).then(|| total.finish()).transpose()?,
            by_reason: groups
                .into_iter()
                .map(|(reason, sum)| Ok((reason, sum.finish()?)))
                .collect::<BpiResult<_>>()?,
            incomplete_list,
            unusable_time,
        })
    }
}

#[cfg(feature = "user")]
impl crate::user::UserClient<'_> {
    /// 只读查询一次本人经验明细，按收到回执时的北京时间汇总。
    /// 不查每日任务，账号改变时丢弃结果。
    pub async fn today_experience(&self) -> BpiResult<ExperienceSummary> {
        let session = self.client.session();
        let log = self
            .client
            .typed(crate::api::typed::user::EXP_LOG)
            .read()
            .await?;
        session.ensure_current()?;
        log.summary_at(Utc::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::typed::user::EXP_LOG;
    use chrono::TimeZone;
    use serde_json::{Value, json};

    fn midnight() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 31, 16, 0, 0).unwrap()
    }

    fn summary(count: u64, rows: Value) -> BpiResult<ExperienceSummary> {
        let body = json!({"code":0, "data":{"count":count, "list":rows}});
        EXP_LOG
            .decode(&serde_json::to_vec(&body)?)?
            .summary_at(midnight())
    }

    fn row(delta: i64, reason: &str) -> Value {
        json!({"time":"2027-01-01 00:00:00", "delta":delta, "reason":reason})
    }

    #[test]
    fn uses_beijing_midnight_and_retains_real_zero_without_disclosing_text() -> BpiResult<()> {
        let rows = json!([
            row(5, "每日登录"),
            {"time":"2026-12-31 23:59:59", "delta":100, "reason":"观看视频"},
            row(10, "投币"), row(-12, "unclassified-private-note"), row(-3, "投币"),
        ]);
        let result = summary(5, rows)?;
        assert_eq!(result.date.to_string(), "2027-01-01");
        assert_eq!(result.status, ExperienceCoverage::Complete);
        assert_eq!(
            result.totals,
            Some(ExperienceTotals {
                entries: 4,
                earned: 15,
                deducted: 15,
                net: 0
            })
        );
        assert_eq!(result.by_reason[&ExperienceReason::Coin].net, 7);
        assert_eq!(result.by_reason[&ExperienceReason::Other].net, -12);
        assert!(!result.by_reason.contains_key(&ExperienceReason::Watch));
        let output = serde_json::to_string(&result)?;
        assert!(!output.contains("private-note") && !output.contains("00:00:00"));
        Ok(())
    }

    #[test]
    fn absent_or_unusable_today_rows_are_unknown_not_zero() -> BpiResult<()> {
        for rows in [
            Value::Null,
            json!([]),
            json!([{"time":"2026-12-31 23:59:59","delta":10,"reason":"分享视频"}]),
            json!([{"time":"not a date","delta":10,"reason":"登录奖励"}]),
        ] {
            let result = summary(0, rows)?;
            assert_eq!(result.status, ExperienceCoverage::Unknown);
            assert!(result.totals.is_none() && result.by_reason.is_empty());
        }
        let confirmed = summary(1, json!([row(0, "观看视频")]))?;
        assert_eq!(confirmed.totals.unwrap().net, 0);
        assert_eq!(confirmed.status, ExperienceCoverage::Complete);
        Ok(())
    }

    #[test]
    fn count_mismatch_and_bad_times_preserve_only_confirmed_totals() -> BpiResult<()> {
        for count in [0, 2] {
            let result = summary(count, json!([row(10, "分享视频")]))?;
            assert_eq!(result.status, ExperienceCoverage::Partial);
            assert!(result.incomplete_list && !result.unusable_time);
            assert_eq!(result.by_reason[&ExperienceReason::Share].earned, 10);
        }
        for time in ["2027-01-01 25:00:00", "2027-01-02 00:00:00"] {
            let result = summary(
                2,
                json!([
                    {"time":time,"delta":10,"reason":"观看视频"}, row(-1, "调整"),
                ]),
            )?;
            assert_eq!(result.status, ExperienceCoverage::Partial);
            assert!(result.unusable_time && !result.incomplete_list);
            assert_eq!(result.totals.unwrap().net, -1);
        }
        Ok(())
    }

    #[test]
    fn signed_extremes_are_exact_or_fail_instead_of_wrapping() -> BpiResult<()> {
        let result = summary(1, json!([row(i64::MIN, "调整")]))?.totals.unwrap();
        assert_eq!(result.deducted, 1_u64 << 63);
        assert_eq!(result.net, i64::MIN);
        let result = summary(
            3,
            json!([row(i64::MAX, "调整"), row(1, "调整"), row(-1, "调整")]),
        )?;
        assert_eq!(result.totals.unwrap().net, i64::MAX);
        assert!(summary(2, json!([row(i64::MAX, "调整"), row(1, "调整")])).is_err());
        assert!(summary(2, json!([row(i64::MIN, "调整"), row(i64::MIN, "调整")])).is_err());
        Ok(())
    }

    #[cfg(feature = "user")]
    #[test]
    fn anonymous_experience_stops_before_transport() -> BpiResult<()> {
        // 不启动 I/O 驱动，访客必须在任何网络操作前停止。
        let client = crate::BpiClient::new()?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        assert!(matches!(
            runtime.block_on(client.user().today_experience()),
            Err(BpiError::Auth { .. })
        ));
        Ok(())
    }
}
