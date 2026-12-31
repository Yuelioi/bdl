use crate::BilibiliRequest;
use crate::BpiError;
use crate::BpiResult;
use crate::login::LoginClient;
use crate::session::state::Session;

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct SMSSendData {
    captcha_key: String, // 短信登录 token
}
private_debug!(SMSSendData);

#[derive(Deserialize, Serialize)]
struct SMSLoginData {
    is_new: bool, // 是否为新用户
    status: i32,  // 0:成功
    url: String,  // 跳转url
}
private_debug!(SMSLoginData);

/// 发送 Web SMS 登录验证码的参数。
#[derive(Clone, PartialEq, Eq)]
pub struct LoginSmsCodeParams {
    cid: u32,
    tel: String,
    source: String,
    token: String,
    challenge: String,
    validate: String,
    seccode: String,
}
private_debug!(LoginSmsCodeParams);

impl LoginSmsCodeParams {
    /// 创建 SMS 验证码请求参数。
    pub fn new(
        cid: u32,
        tel: impl Into<String>,
        token: impl Into<String>,
        challenge: impl Into<String>,
        validate: impl Into<String>,
        seccode: impl Into<String>,
    ) -> BpiResult<Self> {
        let params = Self {
            cid,
            tel: tel.into(),
            source: "main_web".to_string(),
            token: token.into(),
            challenge: challenge.into(),
            validate: validate.into(),
            seccode: seccode.into(),
        };
        params.validate()?;
        Ok(params)
    }

    /// 设置 Bilibili 登录 source 标记。默认值为 `main_web`。
    pub fn source(mut self, source: impl Into<String>) -> BpiResult<Self> {
        self.source = source.into();
        self.validate()?;
        Ok(self)
    }

    fn validate(&self) -> BpiResult<()> {
        if self.cid == 0 {
            return Err(BpiError::invalid_parameter("cid", "cid must be non-zero"));
        }
        validate_required("tel", &self.tel)?;
        validate_required("source", &self.source)?;
        validate_required("token", &self.token)?;
        validate_required("challenge", &self.challenge)?;
        validate_required("validate", &self.validate)?;
        validate_required("seccode", &self.seccode)?;
        Ok(())
    }

    fn form_pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("cid", self.cid.to_string()),
            ("tel", self.tel.clone()),
            ("source", self.source.clone()),
            ("token", self.token.clone()),
            ("challenge", self.challenge.clone()),
            ("validate", self.validate.clone()),
            ("seccode", self.seccode.clone()),
        ]
    }
}

fn validate_required(field: &'static str, value: &str) -> BpiResult<()> {
    if value.trim().is_empty() {
        return Err(BpiError::invalid_parameter(field, "value cannot be blank"));
    }

    Ok(())
}

impl<'a> LoginClient<'a> {
    /// 发送短信验证码（Web端）
    pub async fn send_sms_code(&self, params: LoginSmsCodeParams) -> BpiResult<SMSSendData> {
        self.client
            .post("https://passport.bilibili.com/x/passport-login/web/sms/send")
            .form(&params.form_pairs())
            .send_bpi_payload("login.sms.send")
            .await
    }

    /// 短信登录。仅在平台确认成功且回执包含完整登录信息时替换当前会话。
    ///
    /// * `cid` - 国际冠字码
    /// * `tel` - 手机号码
    /// * `captcha_key` - 短信登录 token(基于send_sms_code)
    /// * `code` - 短信验证码 5min过期
    pub async fn login_with_sms(
        &self,
        cid: u32,
        tel: impl ToString,
        captcha_key: &str,
        code: &str,
    ) -> BpiResult<()> {
        let tel = tel.to_string();
        if cid == 0 {
            return Err(BpiError::invalid_parameter("cid", "国际冠字码不能为 0"));
        }
        validate_required("tel", &tel)?;
        validate_required("captcha_key", captcha_key)?;
        validate_required("code", code)?;
        let form = vec![
            ("cid", cid.to_string()),
            ("tel", tel),
            ("code", code.to_string()),
            ("source", "main_web".to_string()),
            ("captcha_key", captcha_key.to_string()),
            ("go_url", "https://www.bilibili.com".to_string()),
            ("keep", true.to_string()),
        ];

        let session = self.client.session();
        let request = session
            .post("https://passport.bilibili.com/x/passport-login/web/login/sms")
            .form(&form);
        let response = crate::transport::ReqwestTransport::send_checked(request).await?;
        let cookies = response
            .cookies()
            .map(|cookie| (cookie.name().to_owned(), cookie.value().to_owned()))
            .collect();
        let data: SMSLoginData = crate::protocol::Receipt::Standard
            .envelope(&response.bytes().await?)?
            .into_payload()?;
        if data.status != 0 {
            return Err(BpiError::auth("短信登录尚未完成"));
        }
        let next = Session::from_pairs(cookies)?;
        if next.account.is_none() {
            return Err(BpiError::auth("登录回执未提供完整账号，未替换当前会话"));
        }
        self.client.replace_if_current(&session, next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn login_sms_code_params_rejects_blank_token() {
        let err = LoginSmsCodeParams::new(
            86,
            "13800138000",
            " ",
            "challenge",
            "validate",
            "validate|jordan",
        )
        .unwrap_err();

        assert!(matches!(
            err,
            BpiError::InvalidParameter { field: "token", .. }
        ));
    }
}
