# mgdsl_discord_roles

A Rust library for grouping Discord server roles into named categories. MGDS stands for Maxim Games Discord Server; the trailing `l` in `mgdsl` stands for library.

## Why

The Discord API lists a server's roles but does not provide a custom label such as “game role.” Previously, changing the list of game roles meant editing the bot's configuration. With two separator roles, an administrator can change the list directly in Discord by moving roles into or out of the range. The bot configuration does not need to change as long as the separator IDs stay the same.

For example, the roles could appear in this order from highest to lowest:

```text
--games_roles--
Minecraft
OpenTTD
Terraria
--games_roles_end--
```

The separator names are for administrators. The filter uses the IDs of the two separator roles, not their names.

The selection rules and their tests live in a separate crate so `mgdsb_role_chooser` can run in other communities without requiring `mgdsc`. If `mgdsc` later needs to expose the same list through an API, it can reuse the crate. The library selects roles and can fetch the role list through Serenity. The bot owns the buttons and role assignment.

## Filtering

Configure one filter per category:

- `Prefix` matches role names that start with a case-sensitive prefix.
- `DivisiveRoles` matches roles strictly between the configured upper and lower separator IDs. Neither separator is included in that category.

The result is a `HashMap<String, Vec<Role>>`. Roles in each category are ordered highest first using Serenity's role ordering. Empty categories are included, and a role can appear in more than one category. A missing separator, or a start separator at or below the end separator, causes the entire filter call to return an error.

## Usage

Add the Git dependency to a Serenity 0.12 project:

```toml
[dependencies]
mgdsl_discord_roles = { git = "https://github.com/mgds-org/mgdsl_discord_roles.git" }
serenity = "0.12.5"
```

### Use one HTTP client across servers

Create a Serenity `Http` client from the bot token once and share it across calls. Pass the guild ID and category rules from the current configuration on each call.

```rust
use std::collections::HashMap;

use mgdsl_discord_roles::{DiscordRolesFilterMethod, FilterError, fetch_roles, filter_roles};
use serenity::all::{GuildId, Http, Role};

async fn grouped_roles(
    http: &Http,
    guild_id: GuildId,
    categories: &HashMap<String, DiscordRolesFilterMethod>,
) -> Result<HashMap<String, Vec<Role>>, FilterError> {
    let roles = fetch_roles(http, guild_id).await.map_err(FilterError::Serenity)?;
    filter_roles(&roles, categories)
}
```

Call `filter_roles` directly when the full guild role map is already available.

### Configure a bot for one server

Create a `GuildRoleFilter` with the server ID and its rules, then reuse it with the bot's Serenity context. Replace the sample IDs with your guild and separator role IDs.

```rust
use std::collections::HashMap;

use mgdsl_discord_roles::{DiscordRolesFilterMethod, FilterError, GuildRoleFilter};
use serenity::all::{Context, GuildId, Role, RoleId};

fn game_role_filter() -> GuildRoleFilter {
    GuildRoleFilter::new(
        GuildId::new(1),
        HashMap::from([(
            "games".to_owned(),
            DiscordRolesFilterMethod::DivisiveRoles {
                start_role_id: RoleId::new(2),
                end_role_id: RoleId::new(3),
            },
        )]),
    )
}

async fn game_roles(ctx: &Context, filter: &GuildRoleFilter) -> Result<Vec<Role>, FilterError> {
    let mut categories = filter.get_filtered_roles(ctx).await?;
    Ok(categories.remove("games").unwrap_or_default())
}
```

Use `GuildRoleFilter::filter_roles` with roles you already have, or `get_all_roles` to fetch the unfiltered role map. In `get_filtered_roles`, a failed fetch is returned as `FilterError::Serenity`.
