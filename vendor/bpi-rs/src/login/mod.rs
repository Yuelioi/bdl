//! 登录相关

// 登录链接、手机号码、验证码和会话材料只允许调用方显式读取。
macro_rules! private_debug {
    ($name:ident) => {
        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }
    };
}

pub mod client;
pub mod cookie_refresh;
pub mod exit;

pub mod login_action;
pub mod login_info;
pub mod login_notice;
pub mod member_center;
pub mod model;
pub mod params;

pub use client::LoginClient;
pub use exit::LogoutWebParams;
pub use login_action::LoginSmsCodeParams;
pub use member_center::sign::LoginUserSignParams;
pub use model::{
    LoginAccountInfo, LoginCoinBalance, LoginDailyReward, LoginNav, LoginStats, LoginTodayCoinExp,
    LoginVipInfo, LoginWbiImg,
};
pub use params::{LoginLogParams, LoginNoticeParams, LoginQrPollParams};
