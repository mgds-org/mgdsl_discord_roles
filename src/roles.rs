use std::{collections::HashMap, fmt};

use serenity::{
    Error,
    http::Http,
    model::{
        guild::Role,
        id::{GuildId, RoleId},
    },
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

/// Fetches all roles for a Discord server through the supplied HTTP client.
pub async fn fetch_roles(http: &Http, guild_id: GuildId) -> Result<HashMap<RoleId, Role>, Error> {
    guild_id.roles(http).await
}

/// Groups already loaded roles by category, highest role first in each category.
///
/// The result includes empty categories. A role may appear in multiple categories.
///
/// # Errors
///
/// Returns an error if a separator is missing or the start separator is at or below the end.
pub fn filter_roles(
    roles: &HashMap<RoleId, Role>,
    categories: &HashMap<String, DiscordRolesFilterMethod>,
) -> Result<HashMap<String, Vec<Role>>, FilterError> {
    let mut ordered_roles: Vec<_> = roles.values().collect();
    ordered_roles.sort_unstable_by(|left, right| Role::cmp(right, left));

    let mut filtered_roles = HashMap::with_capacity(categories.len());
    for (category, method) in categories {
        let matches = match method {
            DiscordRolesFilterMethod::Prefix(prefix) => {
                filter_roles_by_prefix(&ordered_roles, prefix)
            }
            DiscordRolesFilterMethod::DivisiveRoles {
                start_role_id,
                end_role_id,
            } => {
                filter_roles_with_divisive(&ordered_roles, category, *start_role_id, *end_role_id)?
            }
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
