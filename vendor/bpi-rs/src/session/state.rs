//! 同一次请求的账号、CSRF 与 Cookie 必须来自同一个不可变快照。
use super::{
    Account,
    cookie::{CookiePair, format_cookie_pairs, parse_cookie_header},
};
use crate::{BpiClient, BpiError, BpiResult};
use reqwest::{
    RequestBuilder, Url,
    header::{COOKIE, HeaderValue},
};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct Session {
    pub(crate) account: Option<Account>,
    pub(crate) cookie: Option<HeaderValue>,
    signed_in: bool,
}

impl Session {
    pub(crate) fn from_account(account: Account) -> BpiResult<Self> {
        account.validate_complete()?;
        Self::from_pairs(account.cookie_pairs())
    }

    pub(crate) fn from_cookie(raw: &str) -> BpiResult<Self> {
        Self::from_pairs(parse_cookie_header(raw)?)
    }

    pub(crate) fn from_pairs(pairs: Vec<CookiePair>) -> BpiResult<Self> {
        let mut names = std::collections::HashSet::new();
        for (key, value) in &pairs {
            if !names.insert(key.to_ascii_lowercase())
                || key.contains([';', '='])
                || value.contains(';')
            {
                return Err(BpiError::invalid_parameter(
                    "cookie",
                    "Cookie 名称重复或包含非法分隔符",
                ));
            }
        }
        let mut header = HeaderValue::from_str(&format_cookie_pairs(&pairs))
            .map_err(|_| BpiError::invalid_parameter("cookie", "Cookie 包含无效字符"))?;
        header.set_sensitive(true);
        let account = Account::from_cookie_pairs(&pairs);
        Ok(Self {
            account: account.is_complete().then_some(account),
            cookie: Some(header),
            signed_in: pairs
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case("SESSDATA") && !v.is_empty()),
        })
    }

    pub(crate) fn authorize(&self, url: &str, builder: RequestBuilder) -> RequestBuilder {
        let Some(cookie) = &self.cookie else {
            return builder;
        };
        let trusted = Url::parse(url).is_ok_and(|parsed| {
            parsed.scheme() == "https"
                && parsed
                    .host_str()
                    .is_some_and(|host| host == "bilibili.com" || host.ends_with(".bilibili.com"))
        });
        if trusted {
            builder.header(COOKIE, cookie.clone())
        } else {
            builder
        }
    }
}

/// 一次操作使用的会话。获取时只短暂持锁，网络等待期间允许切换账号。
pub struct RequestSession<'a> {
    pub(crate) client: &'a BpiClient,
    pub(crate) state: Arc<Session>,
}

impl RequestSession<'_> {
    pub fn get_account(&self) -> Option<&Account> {
        self.state.account.as_ref()
    }

    pub fn csrf(&self) -> BpiResult<String> {
        self.get_account()
            .ok_or_else(BpiError::auth_required)?
            .csrf()
            .map(str::to_owned)
    }

    pub fn has_login_cookies(&self) -> bool {
        self.state.signed_in
    }

    /// 多步写入前再次检查，切换到相同 CSRF 的账号也会终止。
    pub fn ensure_current(&self) -> BpiResult<()> {
        if Arc::ptr_eq(&self.state, &self.client.session().state) {
            Ok(())
        } else {
            Err(BpiError::auth("登录状态已变化，请重新读取后再操作"))
        }
    }

    pub fn get(&self, url: &str) -> RequestBuilder {
        self.client.request(&self.state, reqwest::Method::GET, url)
    }

    pub fn post(&self, url: &str) -> RequestBuilder {
        self.client.request(&self.state, reqwest::Method::POST, url)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookie_requires_https_and_a_complete_dns_label() -> BpiResult<()> {
        let client = BpiClient::builder().cookie("SESSDATA=test").build()?;
        for (url, expected) in [
            ("https://bilibili.com", true),
            ("https://API.BILIBILI.COM/x", true),
            ("https://otherbilibili.com", false),
            ("https://bilibili.com.example.org", false),
            ("http://api.bilibili.com", false),
            ("https://bilibili.com@example.org", false),
        ] {
            for builder in [client.get(url), client.post(url)] {
                let req = builder.build()?;
                assert_eq!(req.headers().contains_key(COOKIE), expected);
                if expected {
                    assert!(req.headers()[COOKIE].is_sensitive());
                }
            }
        }
        Ok(())
    }

    #[test]
    fn replacement_does_not_mix_csrf_and_cookie_or_revalidate_stale_sessions() -> BpiResult<()> {
        let client = BpiClient::builder()
            .cookie("DedeUserID=1; SESSDATA=a; bili_jct=first; buvid3=device")
            .build()?;
        let first = client.session();
        client.set_account_from_cookie_str(
            "DedeUserID=2; SESSDATA=b; bili_jct=second; buvid3=device",
        )?;
        let req = first.post("https://api.bilibili.com").build()?;
        assert_eq!(first.csrf()?, "first");
        assert!(
            req.headers()[COOKIE]
                .to_str()
                .unwrap()
                .contains("SESSDATA=a")
        );
        assert_eq!(client.csrf()?, "second");
        assert!(first.ensure_current().is_err());
        client.set_account_from_cookie_str(
            "DedeUserID=1; SESSDATA=a; bili_jct=first; buvid3=device",
        )?;
        assert!(first.ensure_current().is_err());
        client.clear_account();
        assert!(
            !client
                .get("https://api.bilibili.com")
                .build()?
                .headers()
                .contains_key(COOKIE)
        );
        Ok(())
    }

    #[cfg(feature = "login")]
    #[test]
    fn completed_login_cannot_replace_a_newer_account() -> BpiResult<()> {
        let client = BpiClient::new()?;
        let pending = client.session();
        client.set_account_from_cookie_str(
            "DedeUserID=2; SESSDATA=b; bili_jct=second; buvid3=device",
        )?;
        assert!(
            client
                .replace_if_current(&pending, Session::default())
                .is_err()
        );
        assert_eq!(client.csrf()?, "second");
        client.replace_if_current(&client.session(), Session::default())?;
        assert!(!client.has_login_cookies());
        Ok(())
    }

    #[test]
    fn ambiguous_cookie_does_not_replace_account() -> BpiResult<()> {
        let client = BpiClient::new()?;
        let session = client.session();
        assert!(
            client
                .set_account_from_cookie_str(
                    "DedeUserID=1; SESSDATA=a; SESSDATA=b; bili_jct=test; buvid3=device"
                )
                .is_err()
        );
        session.ensure_current()
    }
}
