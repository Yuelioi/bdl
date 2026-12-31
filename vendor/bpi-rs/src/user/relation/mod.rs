//! B站用户关系子模块
//!
//! [查看 API 文档](https://github.com/SocialSisterYi/bilibili-API-collect/tree/master/docs/user)
pub mod followers;
pub mod following;
pub mod following_group;

mod action;
mod group;

pub use action::{
    ModifyRelationResponseData, RelationAction, RelationSource, UserModifyRelationParams,
};
pub use group::{
    CreateTagResponseData, UserGroupCreateParams, UserGroupDeleteParams, UserGroupMoveUsersParams,
    UserGroupUpdateParams, UserGroupUsersParams,
};

#[cfg(test)]
mod tests {
    use super::{followers, following};
    use crate::user::{UserFollower, UserFollowing};

    #[test]
    fn relation_lists_preserve_builtin_group_ids() -> serde_json::Result<()> {
        let mut fans: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../../../tests/contracts/user/relation-read/followers/responses/success.json"
        ))?;
        let mut follows: serde_json::Value = serde_json::from_slice(include_bytes!(
            "../../../tests/contracts/user/relation-read/followings/responses/success.json"
        ))?;
        let fan = &mut fans["data"]["list"][0];
        let follow = &mut follows["data"]["list"][0];
        let ids = [-10, 0, 42];
        fan["tag"] = serde_json::json!(ids);
        follow["tag"] = serde_json::json!(ids);
        for tags in [
            serde_json::from_value::<UserFollower>(fan.clone())?.tag,
            serde_json::from_value::<UserFollowing>(follow.clone())?.tag,
            serde_json::from_value::<followers::RelationListItem>(fan.take())?.tag,
            serde_json::from_value::<following::RelationListItem>(follow.take())?.tag,
        ] {
            assert_eq!(tags.as_deref(), Some(ids.as_slice()));
        }
        Ok(())
    }
}
