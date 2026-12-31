use crate::{BpiError, BpiResult};

const XOR_CODE: i64 = 23_442_827_791_579;
const MAX_CODE: i64 = 2_251_799_813_685_247;
const CHARTS: &[u8; 58] = b"FcwAPNKTMug3GV5Lj7EJnHpWsx4tb8haYeviqBz6rkCy12mUSDQX9RdoZf";
const RADIX: i64 = 58;

fn invalid_bvid() -> BpiError {
    BpiError::invalid_parameter("bvid", "BV 号格式或范围无效")
}

/// 将 12 位 BV 号转换为正整数 AV 号。拒绝未知字符和超出编码范围的输入。
pub fn bvid_to_avid(bvid: &str) -> BpiResult<i64> {
    let mut bytes: [u8; 12] = bvid.as_bytes().try_into().map_err(|_| invalid_bvid())?;
    if !bytes.starts_with(b"BV1") {
        return Err(invalid_bvid());
    }
    bytes.swap(3, 9);
    bytes.swap(4, 7);
    // 固定 9 位，最大值 58^9 - 1，未超过 i64 上限。
    let mut value = 0;
    for c in &bytes[3..] {
        let digit = CHARTS
            .iter()
            .position(|v| v == c)
            .ok_or_else(invalid_bvid)?;
        value = value * RADIX + i64::try_from(digit).map_err(|_| invalid_bvid())?;
    }
    let aid = (value & MAX_CODE) ^ XOR_CODE;
    if value & !MAX_CODE != MAX_CODE + 1 || aid == 0 {
        return Err(invalid_bvid());
    }
    Ok(aid)
}

/// 仅可编码 1 至 2^51 - 1 的 AV 号。
pub fn avid_to_bvid(avid: i64) -> BpiResult<String> {
    let invalid = || BpiError::invalid_parameter("avid", "AV 号超出 BV 编码范围");
    if !(1..=MAX_CODE).contains(&avid) {
        return Err(invalid());
    }
    let mut bytes = *b"BV1.........";
    let mut value = (avid | (MAX_CODE + 1)) ^ XOR_CODE;
    for byte in bytes[3..].iter_mut().rev() {
        let index = usize::try_from(value % RADIX).map_err(|_| invalid())?;
        *byte = CHARTS[index];
        value /= RADIX;
    }
    bytes.swap(3, 9);
    bytes.swap(4, 7);
    String::from_utf8(bytes.to_vec()).map_err(|_| invalid())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn test_bvid_to_avid() -> BpiResult<()> {
        assert_eq!(bvid_to_avid("BV1bx411c7ux")?, 10000);
        assert_eq!(bvid_to_avid("BV1bx411c7us")?, 10001);
        Ok(())
    }

    #[test]
    fn test_avid_to_bvid() -> BpiResult<()> {
        assert_eq!(avid_to_bvid(10000)?, "BV1bx411c7ux");
        assert_eq!(avid_to_bvid(10001)?, "BV1bx411c7us");
        Ok(())
    }

    #[test]
    fn conversions_check_range_before_indexing_or_multiplying() -> BpiResult<()> {
        for aid in [1, 1_i64 << 32, MAX_CODE] {
            assert_eq!(bvid_to_avid(&avid_to_bvid(aid)?)?, aid);
        }
        for aid in [-1, 0, MAX_CODE + 1, i64::MAX] {
            assert!(avid_to_bvid(aid).is_err());
        }
        for id in [
            "",
            "BV1",
            "BV1bx411c7u!",
            "BV1FFFFFFFFF",
            "AV1bx411c7ux",
            "BV1bx411c7ux12345",
        ] {
            assert!(bvid_to_avid(id).is_err());
        }
        Ok(())
    }
}
