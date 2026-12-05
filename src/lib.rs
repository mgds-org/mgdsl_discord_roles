mod roles;

use std::collections::HashMap;

use serenity::{
    Error,
    all::{Context, GuildId, Role, RoleId},
};

pub use roles::{DiscordRolesFilterMethod, FilterError, fetch_roles, filter_roles};

/// Fetches and groups roles for one configured Discord server.
pub struct GuildRoleFilter {
    guild_id: GuildId,
    categories: HashMap<String, DiscordRolesFilterMethod>,
}

impl GuildRoleFilter {
    pub fn new(guild_id: GuildId, categories: HashMap<String, DiscordRolesFilterMethod>) -> Self {
        Self {
            guild_id,
            categories,
        }
    }

    /// Fetches all roles for the configured Discord server.
    pub async fn get_all_roles(&self, ctx: &Context) -> Result<HashMap<RoleId, Role>, Error> {
        fetch_roles(&ctx.http, self.guild_id).await
    }

    /// Fetches the server's role list once and filters it into the configured categories.
    pub async fn get_filtered_roles(
        &self,
        ctx: &Context,
    ) -> Result<HashMap<String, Vec<Role>>, FilterError> {
        let roles = self
            .get_all_roles(ctx)
            .await
            .map_err(FilterError::Serenity)?;
        self.filter_roles(&roles)
    }

    /// Groups already loaded roles using the configured categories.
    pub fn filter_roles(
        &self,
        roles: &HashMap<RoleId, Role>,
    ) -> Result<HashMap<String, Vec<Role>>, FilterError> {
        filter_roles(roles, &self.categories)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: u64, name: &str, position: u16) -> (RoleId, Role) {
        let mut role = Role::default();
        role.id = RoleId::new(id);
        role.name = name.to_owned();
        role.position = position;
        (role.id, role)
    }

    fn divisive_roles(start: u64, end: u64) -> DiscordRolesFilterMethod {
        DiscordRolesFilterMethod::DivisiveRoles {
            start_role_id: RoleId::new(start),
            end_role_id: RoleId::new(end),
        }
    }

    #[test]
    fn collects_mixed_categories_in_discord_hierarchy_order() {
        let roles = HashMap::from([
            role(20, "Game: Survival", 5),
            role(50, "Game: Creative", 5),
            role(10, "Regions start", 5),
            role(30, "game: Adventure", 5),
            role(40, "Regions end", 5),
            role(60, "Game: Hardcore", 6),
            role(70, "Unrelated", 4),
        ]);
        let filter = GuildRoleFilter::new(
            GuildId::new(1),
            HashMap::from([
                (
                    "games".to_owned(),
                    DiscordRolesFilterMethod::Prefix("Game: ".to_owned()),
                ),
                ("regions".to_owned(), divisive_roles(10, 40)),
                (
                    "missing".to_owned(),
                    DiscordRolesFilterMethod::Prefix("Unknown: ".to_owned()),
                ),
                ("adjacent".to_owned(), divisive_roles(40, 50)),
            ]),
        );

        let categories = filter.filter_roles(&roles).unwrap();
        let role_ids = |category: &str| -> Vec<u64> {
            categories[category]
                .iter()
                .map(|role| role.id.get())
                .collect()
        };

        assert_eq!(role_ids("games"), [60, 20, 50]);
        assert_eq!(role_ids("regions"), [20, 30]);
        assert!(categories["missing"].is_empty());
        assert!(categories["adjacent"].is_empty());
    }

    #[test]
    fn reports_missing_start_or_end_separator() {
        let roles = HashMap::from([role(10, "Separator", 1)]);

        for (start, end) in [(20, 10), (10, 20)] {
            let categories = HashMap::from([("regions".to_owned(), divisive_roles(start, end))]);

            assert!(matches!(
                filter_roles(&roles, &categories),
                Err(FilterError::MissingSeparator { category, role_id })
                    if category == "regions" && role_id == RoleId::new(20)
            ));
        }
    }

    #[test]
    fn rejects_equal_or_reversed_separators() {
        let roles = HashMap::from([role(10, "Upper", 2), role(20, "Lower", 1)]);

        for (start, end) in [(10, 10), (20, 10)] {
            let categories = HashMap::from([("regions".to_owned(), divisive_roles(start, end))]);

            assert!(matches!(
                filter_roles(&roles, &categories),
                Err(FilterError::InvalidSeparatorOrder { category, start_role_id, end_role_id })
                    if category == "regions"
                        && start_role_id == RoleId::new(start)
                        && end_role_id == RoleId::new(end)
            ));
        }
    }
}
