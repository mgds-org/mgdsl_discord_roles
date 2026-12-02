use std::{collections::HashMap, fmt};

use serenity::{
    Error,
    all::{Context, GuildId, Role, RoleId},
};

/// Selects the roles for one category.
pub enum DiscordRolesFilterMethod {
    /// Selects roles whose names start with the given case-sensitive prefix.
    Prefix(String),
    /// Selects roles strictly between the upper and lower separator roles.
    DivisiveRoles {
        start_role_id: RoleId,
        end_role_id: RoleId,
    },
}

#[derive(Debug)]
pub enum FilterError {
    Serenity(Error),
    MissingSeparator {
        category: String,
        role_id: RoleId,
    },
    InvalidSeparatorOrder {
        category: String,
        start_role_id: RoleId,
        end_role_id: RoleId,
    },
}

impl fmt::Display for FilterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Serenity(error) => write!(f, "failed to fetch Discord roles: {error}"),
            Self::MissingSeparator { category, role_id } => {
                write!(
                    f,
                    "separator role {role_id} is missing for category {category:?}"
                )
            }
            Self::InvalidSeparatorOrder {
                category,
                start_role_id,
                end_role_id,
            } => write!(
                f,
                "start role {start_role_id} must be above end role {end_role_id} for category {category:?}"
            ),
        }
    }
}

impl std::error::Error for FilterError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Serenity(error) => Some(error),
            _ => None,
        }
    }
}

pub struct MgdslDiscordRoles {
    guild_id: GuildId,
    categories: HashMap<String, DiscordRolesFilterMethod>,
}

impl MgdslDiscordRoles {
    pub fn new(guild_id: GuildId, categories: HashMap<String, DiscordRolesFilterMethod>) -> Self {
        Self {
            guild_id,
            categories,
        }
    }

    /// Fetches all roles for the configured Discord server.
    pub async fn get_all_roles(&self, ctx: &Context) -> Result<HashMap<RoleId, Role>, Error> {
        self.guild_id.roles(&ctx.http).await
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

    /// Groups already loaded roles by category, highest role first in each category.
    ///
    /// The result includes empty categories. A role may appear in multiple categories.
    ///
    /// # Errors
    ///
    /// Returns an error if a separator is missing or the start separator is at or below the end.
    pub fn filter_roles(
        &self,
        roles: &HashMap<RoleId, Role>,
    ) -> Result<HashMap<String, Vec<Role>>, FilterError> {
        let mut ordered_roles: Vec<_> = roles.values().collect();
        ordered_roles.sort_unstable_by(|left, right| Role::cmp(right, left));

        let mut filtered_roles = HashMap::with_capacity(self.categories.len());
        for (category, method) in &self.categories {
            let matches = match method {
                DiscordRolesFilterMethod::Prefix(prefix) => {
                    Self::filter_roles_by_prefix(&ordered_roles, prefix)
                }
                DiscordRolesFilterMethod::DivisiveRoles {
                    start_role_id,
                    end_role_id,
                } => Self::filter_roles_with_divisive(
                    &ordered_roles,
                    category,
                    *start_role_id,
                    *end_role_id,
                )?,
            };
            filtered_roles.insert(category.clone(), matches);
        }
        Ok(filtered_roles)
    }

    fn filter_roles_by_prefix(roles: &[&Role], prefix: &str) -> Vec<Role> {
        roles
            .iter()
            .copied()
            .filter(|role| role.name.starts_with(prefix))
            .cloned()
            .collect()
    }

    fn filter_roles_with_divisive(
        roles: &[&Role],
        category: &str,
        start_role_id: RoleId,
        end_role_id: RoleId,
    ) -> Result<Vec<Role>, FilterError> {
        let separator_index = |role_id| {
            roles
                .iter()
                .position(|role| role.id == role_id)
                .ok_or_else(|| FilterError::MissingSeparator {
                    category: category.to_owned(),
                    role_id,
                })
        };

        let start = separator_index(start_role_id)?;
        let end = separator_index(end_role_id)?;
        if start >= end {
            return Err(FilterError::InvalidSeparatorOrder {
                category: category.to_owned(),
                start_role_id,
                end_role_id,
            });
        }

        Ok(roles[start + 1..end].iter().copied().cloned().collect())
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
        let filter = MgdslDiscordRoles::new(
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
            let filter = MgdslDiscordRoles::new(
                GuildId::new(1),
                HashMap::from([("regions".to_owned(), divisive_roles(start, end))]),
            );

            assert!(matches!(
                filter.filter_roles(&roles),
                Err(FilterError::MissingSeparator { category, role_id })
                    if category == "regions" && role_id == RoleId::new(20)
            ));
        }
    }

    #[test]
    fn rejects_equal_or_reversed_separators() {
        let roles = HashMap::from([role(10, "Upper", 2), role(20, "Lower", 1)]);

        for (start, end) in [(10, 10), (20, 10)] {
            let filter = MgdslDiscordRoles::new(
                GuildId::new(1),
                HashMap::from([("regions".to_owned(), divisive_roles(start, end))]),
            );

            assert!(matches!(
                filter.filter_roles(&roles),
                Err(FilterError::InvalidSeparatorOrder { category, start_role_id, end_role_id })
                    if category == "regions"
                        && start_role_id == RoleId::new(start)
                        && end_role_id == RoleId::new(end)
            ));
        }
    }
}
