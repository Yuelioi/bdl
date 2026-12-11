use std::time::Duration;

use bpi_rs::transport::observer::RequestObserver;
use url::Url;

use crate::error::{BdlError, BdlResult};
use crate::input::{ClassifiedInput, classify_input};
use crate::resolver::http_guard::HttpGuard;
use crate::settings::ProxyMode;

const MAX_REDIRECTS: usize = 5;
const SHORT_LINK_HOSTS: &str = include_str!("short-link-hosts.txt");

pub(crate) fn is_short_link_host(host: &str) -> bool {
    SHORT_LINK_HOSTS
        .lines()
        .any(|entry| host.eq_ignore_ascii_case(entry))
}

pub(crate) async fn expand(
    input: &str,
    proxy_mode: ProxyMode,
    proxy_url: Option<&str>,
    http_guard: Option<&HttpGuard>,
) -> BdlResult<ClassifiedInput> {
    let builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never());
    let client = proxy_mode
        .configure_client(builder, proxy_url)?
        .build()
        .map_err(|error| crate::error::bpi_error(error))?;
    let mut url = Url::parse(input).map_err(|_| short_link_error("invalid short link"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(short_link_error("invalid short link scheme"));
    }
    url.set_scheme("https")
        .map_err(|_| short_link_error("invalid short link scheme"))?;
    for redirects in 0..=MAX_REDIRECTS {
        validate_redirect_target(&url)?;
        if !url.host_str().is_some_and(is_short_link_host) {
            return classify_input(url.as_str())
                .map_err(|_| short_link_error("short link did not resolve to a supported source"));
        }
        if redirects == MAX_REDIRECTS {
            break;
        }
        let mut permit = if let Some(guard) = http_guard {
            Some(
                guard
                    .before()
                    .await
                    .map_err(|error| crate::error::bpi_error(error))?,
            )
        } else {
            None
        };
        let response = client
            .get(url.clone())
            .send()
            .await
            .map_err(|error| crate::error::bpi_error(error))?;
        if let Some(permit) = &mut permit {
            permit
                .observe(response.status().as_u16(), response.headers(), &[])
                .map_err(|error| crate::error::bpi_error(error))?;
        }
        if !response.status().is_redirection() {
            return Err(short_link_error(
                "short link requires an HTTP redirect; verification pages are not followed",
            ));
        }
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| short_link_error("short link has no valid redirect target"))?;
        url = url
            .join(location)
            .map_err(|_| short_link_error("invalid redirect URL"))?;
    }
    Err(short_link_error("short link exceeded five redirects"))
}

fn validate_redirect_target(url: &Url) -> BdlResult<()> {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
        || !url.host_str().is_some_and(|host| {
            is_short_link_host(host)
                || matches!(
                    host,
                    "bilibili.com" | "www.bilibili.com" | "m.bilibili.com" | "space.bilibili.com"
                )
        })
    {
        return Err(short_link_error(
            "short link redirected outside supported Bilibili HTTPS hosts",
        ));
    }
    Ok(())
}

fn short_link_error(message: &str) -> BdlError {
    BdlError::Planning {
        message: message.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_link_redirect_policy_rejects_external_hosts_credentials_and_downgrades() {
        for target in [
            "https://www.bilibili.com/video/BV1ZA411g7Sb",
            "https://b23.tv/abc",
            "https://bili2233.cn/abc",
            "https://space.bilibili.com/123",
        ] {
            validate_redirect_target(&Url::parse(target).unwrap()).unwrap();
        }
        for target in [
            "http://www.bilibili.com/video/x",
            "https://www.bilibili.com.evil.example/x",
            "https://bili2233.cn.example/x",
            "https://user:secret@b23.tv/abc",
            "https://b23.tv:444/abc",
            "https://127.0.0.1/x",
        ] {
            assert!(validate_redirect_target(&Url::parse(target).unwrap()).is_err());
        }
    }
}
