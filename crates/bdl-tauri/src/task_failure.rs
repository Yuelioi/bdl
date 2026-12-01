pub(crate) fn should_refresh_media_url(code: bdl_core::public_error::ErrorCode) -> bool {
    use bdl_core::public_error::ErrorCode;
    matches!(
        code,
        ErrorCode::DownloadUrlExpired | ErrorCode::DownloadForbidden
    )
}

#[cfg(test)]
mod tests {
    use super::should_refresh_media_url;
    use bdl_core::public_error::ErrorCode;

    #[test]
    fn classifies_refreshable_expired_media_errors() {
        assert!(should_refresh_media_url(ErrorCode::DownloadUrlExpired));
        assert!(should_refresh_media_url(ErrorCode::DownloadForbidden));
        for code in [
            ErrorCode::SourceForbidden,
            ErrorCode::SourceVerificationRequired,
            ErrorCode::NetworkTimeout,
            ErrorCode::SourceRateLimited,
            ErrorCode::FileDiskFull,
        ] {
            assert!(!should_refresh_media_url(code));
        }
    }
}
