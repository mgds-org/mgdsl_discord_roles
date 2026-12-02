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

Call `get_filtered_roles` with the bot's Serenity context to fetch and filter the guild's role list. Replace the sample IDs with your guild and separator role IDs.

```rust
use std::collections::HashMap;

use mgdsl_discord_roles::{DiscordRolesFilterMethod, FilterError, MgdslDiscordRoles};
use serenity::all::{Context, GuildId, Role, RoleId};

async fn game_roles(ctx: &Context) -> Result<Vec<Role>, FilterError> {
    let filter = MgdslDiscordRoles::new(
        GuildId::new(1),
        HashMap::from([(
            "games".to_owned(),
            DiscordRolesFilterMethod::DivisiveRoles {
                start_role_id: RoleId::new(2),
                end_role_id: RoleId::new(3),
            },
        )]),
    );
    let mut categories = filter.get_filtered_roles(ctx).await?;
    Ok(categories.remove("games").unwrap_or_default())
}
```

Use `filter_roles` if you already have a `HashMap<RoleId, Role>` and do not want an API request. Use `get_all_roles` to fetch the unfiltered role map. In `get_filtered_roles`, a failed fetch is returned as `FilterError::Serenity`.
