use std::{collections::BTreeMap, path::PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serenity::all::{ChannelId, ForumTagId, GuildId, OnlineStatus, RoleId, UserId};

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub discord: DiscordConfig,
    pub coolbot: CoolbotConfig,
    #[serde(default)]
    pub emojis: BTreeMap<String, Option<String>>,
    pub logging: LoggingConfig,
    pub commands: CommandConfig,
    pub database: DatabaseConfig,
    pub authorization: AuthorizationConfig,
    #[serde(default)]
    pub dashboard_auth: DashboardAuthConfig,
    pub private_details: PrivateDetailsConfig,
    pub paging: PagingConfig,
    pub honeypot: HoneypotConfig,
    pub modmail: ModmailConfig,
    pub sensitive_scanner: SensitiveScannerConfig,
    #[serde(default)]
    pub automated_messages: AutomatedMessagesConfig,
    #[serde(default)]
    pub moderation: ModerationConfig,
    pub contributors: ContributorConfig,
    pub verification: VerificationConfig,
    #[serde(default)]
    pub self_roles: SelfRolesConfig,
    pub products: BTreeMap<String, ProductConfig>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CoolbotConfig {
    pub presence: PresenceConfig,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct DashboardAuthConfig {
    pub enabled: bool,
    pub redirect_uri: Option<String>,
    allowed_user_ids: Vec<String>,
    pub idle_hours: u64,
    pub max_days: u64,
}

impl Default for DashboardAuthConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            redirect_uri: None,
            allowed_user_ids: Vec::new(),
            idle_hours: 720,
            max_days: 90,
        }
    }
}

impl DashboardAuthConfig {
    pub fn allowed_user_ids(&self) -> Result<Vec<UserId>> {
        self.allowed_user_ids
            .iter()
            .map(|id| parse_id(id, "dashboard_auth.allowed_user_ids").map(UserId::new))
            .collect()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct SelfRolesConfig {
    pub enabled: bool,
    channel_id: Option<String>,
    pub groups: BTreeMap<String, SelfRoleGroupConfig>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SelfRoleGroupConfig {
    pub label: String,
    pub roles: BTreeMap<String, SelfRoleConfig>,
    #[serde(default)]
    pub contributor_claim: Option<SelfRoleContributorClaimConfig>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SelfRoleContributorClaimConfig {
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SelfRoleConfig {
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub access_summary: Option<SelfRoleAccessSummary>,
    role_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SelfRoleAccessSummary {
    #[serde(rename = "type")]
    pub kind: SelfRoleAccessSummaryType,
    pub value: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SelfRoleAccessSummaryType {
    ChannelAccess,
    Notifications,
}

impl SelfRolesConfig {
    pub fn channel_id(&self) -> Result<Option<ChannelId>> {
        self.channel_id
            .as_deref()
            .map(|id| parse_id(id, "self_roles.channel_id").map(ChannelId::new))
            .transpose()
    }
}

impl SelfRoleConfig {
    pub fn role_id(&self) -> Result<RoleId> {
        parse_id(&self.role_id, "self_roles.groups.*.roles.*.role_id").map(RoleId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct AutomatedMessagesConfig {
    pub enabled: bool,
}
impl Default for AutomatedMessagesConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct ModerationConfig {
    pub enabled: bool,
    pub timeout_hours: u64,
    pub cleanup_minutes: u64,
    report_channel_id: Option<String>,
    report_role_id: Option<String>,
}
impl Default for ModerationConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_hours: 12,
            cleanup_minutes: 5,
            report_channel_id: None,
            report_role_id: None,
        }
    }
}
impl ModerationConfig {
    pub fn report_channel_id(&self) -> Result<Option<ChannelId>> {
        self.report_channel_id
            .as_deref()
            .map(|id| parse_id(id, "moderation.report_channel_id").map(ChannelId::new))
            .transpose()
    }
    pub fn report_role_id(&self) -> Result<Option<RoleId>> {
        self.report_role_id
            .as_deref()
            .map(|id| parse_id(id, "moderation.report_role_id").map(RoleId::new))
            .transpose()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct SensitiveScannerConfig {
    pub enabled: bool,
    pub detections: SensitiveDetectionConfig,
    category_ids: Vec<String>,
    #[serde(default)]
    ignored_user_ids: Vec<String>,
    pub ocr_workers: usize,
    pub queue_capacity: usize,
    pub max_attachments_per_message: usize,
    pub max_image_bytes: usize,
    pub max_text_file_bytes: usize,
    pub max_image_pixels: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct SensitiveDetectionConfig {
    pub email_addresses: bool,
    pub public_ip_addresses: bool,
    pub credential_urls: bool,
    pub private_keys: bool,
    pub api_tokens: bool,
    pub assigned_secrets: bool,
}

impl SensitiveScannerConfig {
    pub fn category_ids(&self) -> Result<Vec<ChannelId>> {
        self.category_ids
            .iter()
            .map(|id| parse_id(id, "sensitive_scanner.category_ids").map(ChannelId::new))
            .collect()
    }

    pub fn ignored_user_ids(&self) -> Result<Vec<UserId>> {
        self.ignored_user_ids
            .iter()
            .map(|id| parse_id(id, "sensitive_scanner.ignored_user_ids").map(UserId::new))
            .collect()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ModmailConfig {
    pub enabled: bool,
    pub presence: PresenceConfig,
    forum_channel_id: String,
    authorized_role_id: String,
    unanswered_tag_id: String,
    waiting_for_reply_tag_id: String,
    solved_tag_id: String,
    needs_attention_tag_id: String,
}

impl ModmailConfig {
    pub fn forum_channel_id(&self) -> Result<ChannelId> {
        parse_id(&self.forum_channel_id, "modmail.forum_channel_id").map(ChannelId::new)
    }

    pub fn authorized_role_id(&self) -> Result<RoleId> {
        parse_id(&self.authorized_role_id, "modmail.authorized_role_id").map(RoleId::new)
    }

    pub fn unanswered_tag_id(&self) -> Result<ForumTagId> {
        parse_id(&self.unanswered_tag_id, "modmail.unanswered_tag_id").map(ForumTagId::new)
    }
    pub fn waiting_for_reply_tag_id(&self) -> Result<ForumTagId> {
        parse_id(
            &self.waiting_for_reply_tag_id,
            "modmail.waiting_for_reply_tag_id",
        )
        .map(ForumTagId::new)
    }
    pub fn solved_tag_id(&self) -> Result<ForumTagId> {
        parse_id(&self.solved_tag_id, "modmail.solved_tag_id").map(ForumTagId::new)
    }
    pub fn needs_attention_tag_id(&self) -> Result<ForumTagId> {
        parse_id(
            &self.needs_attention_tag_id,
            "modmail.needs_attention_tag_id",
        )
        .map(ForumTagId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct VerificationConfig {
    pub enabled: bool,
    channel_id: Option<String>,
    onboarding_channel_id: Option<String>,
    role_id: String,
}

impl VerificationConfig {
    pub fn channel_id(&self) -> Result<Option<ChannelId>> {
        self.channel_id
            .as_deref()
            .map(|id| parse_id(id, "verification.channel_id").map(ChannelId::new))
            .transpose()
    }
    pub fn role_id(&self) -> Result<RoleId> {
        parse_id(&self.role_id, "verification.role_id").map(RoleId::new)
    }
    pub fn onboarding_channel_id(&self) -> Result<Option<ChannelId>> {
        self.onboarding_channel_id
            .as_deref()
            .map(|id| parse_id(id, "verification.onboarding_channel_id").map(ChannelId::new))
            .transpose()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ContributorConfig {
    pub enabled: bool,
    role_id: String,
    pub repositories: Vec<String>,
    pub sync_hours: u64,
    pub verification_expiry_minutes: u64,
}

impl ContributorConfig {
    pub fn role_id(&self) -> Result<RoleId> {
        parse_id(&self.role_id, "contributors.role_id").map(RoleId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct HoneypotConfig {
    pub enabled: bool,
    channel_id: String,
    pub action: HoneypotAction,
    pub dm_enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoneypotAction {
    Kick,
}

impl HoneypotConfig {
    pub fn channel_id(&self) -> Result<ChannelId> {
        parse_id(&self.channel_id, "honeypot.channel_id").map(ChannelId::new)
    }
}

impl HoneypotAction {
    pub fn name(self) -> &'static str {
        match self {
            Self::Kick => "kick",
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct PagingConfig {
    pub enabled: bool,
    pub base_url: String,
    pub duplicate_cooldown_minutes: u64,
    pub response_timeout_hours: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PrivateDetailsConfig {
    channel_id: String,
}

impl PrivateDetailsConfig {
    pub fn channel_id(&self) -> Result<ChannelId> {
        parse_id(&self.channel_id, "private_details.channel_id").map(ChannelId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiscordConfig {
    guild_id: String,
}

impl DiscordConfig {
    pub fn guild_id(&self) -> Result<GuildId> {
        parse_id(&self.guild_id, "discord.guild_id").map(GuildId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct PresenceConfig {
    pub status: PresenceStatus,
    pub activity: ActivityConfig,
    pub reconcile_minutes: u64,
}

impl PresenceConfig {
    pub fn online_status(&self) -> OnlineStatus {
        match self.status {
            PresenceStatus::Online => OnlineStatus::Online,
            PresenceStatus::Idle => OnlineStatus::Idle,
            PresenceStatus::DoNotDisturb => OnlineStatus::DoNotDisturb,
            PresenceStatus::Invisible => OnlineStatus::Invisible,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresenceStatus {
    Online,
    Idle,
    DoNotDisturb,
    Invisible,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ActivityConfig {
    #[serde(rename = "type")]
    pub kind: ActivityType,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityType {
    Playing,
    Watching,
    Listening,
    Competing,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LoggingConfig {
    startup_thread_id: String,
    post_create_thread_id: String,
    info_thread_id: String,
    error_thread_id: String,
}

impl LoggingConfig {
    pub fn startup_thread_id(&self) -> Result<ChannelId> {
        parse_id(&self.startup_thread_id, "logging.startup_thread_id").map(ChannelId::new)
    }

    pub fn error_thread_id(&self) -> Result<ChannelId> {
        parse_id(&self.error_thread_id, "logging.error_thread_id").map(ChannelId::new)
    }

    pub fn post_create_thread_id(&self) -> Result<ChannelId> {
        parse_id(&self.post_create_thread_id, "logging.post_create_thread_id").map(ChannelId::new)
    }

    pub fn info_thread_id(&self) -> Result<ChannelId> {
        parse_id(&self.info_thread_id, "logging.info_thread_id").map(ChannelId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct CommandConfig {
    pub sync: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DatabaseConfig {
    pub path: PathBuf,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AuthorizationConfig {
    authorized_role_id: String,
}

impl AuthorizationConfig {
    pub fn authorized_role_id(&self) -> Result<RoleId> {
        parse_id(&self.authorized_role_id, "authorization.authorized_role_id").map(RoleId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ProductConfig {
    pub forums: BTreeMap<String, ForumConfig>,
    pub developer_review: Option<DeveloperReviewConfig>,
    pub documentation: Option<DocumentationConfig>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DocumentationConfig {
    pub index_url: String,
    pub sync_minutes: u64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DeveloperReviewConfig {
    station_channel_id: String,
    pub user_types: BTreeMap<String, DeveloperReviewUserType>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DeveloperReviewUserType {
    pub label: String,
    alert_role_id: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ForumConfig {
    channel_id: String,
    solved_tag_id: String,
    remove_when_solved_tag_ids: Vec<String>,
    pub tag_automation: TagAutomationConfig,
    ignored_post_ids: Vec<String>,
    developer_review_tag_id: Option<String>,
}

impl DeveloperReviewConfig {
    pub fn station_channel_id(&self) -> Result<ChannelId> {
        parse_id(
            &self.station_channel_id,
            "products.*.developer_review.station_channel_id",
        )
        .map(ChannelId::new)
    }
}

impl DeveloperReviewUserType {
    pub fn alert_role_id(&self) -> Result<RoleId> {
        parse_id(
            &self.alert_role_id,
            "products.*.developer_review.user_types.*.alert_role_id",
        )
        .map(RoleId::new)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct TagAutomationConfig {
    unanswered_tag_id: String,
    not_solved_tag_id: String,
    waiting_for_reply_tag_id: String,
}

impl TagAutomationConfig {
    pub fn unanswered_tag_id(&self) -> Result<ForumTagId> {
        parse_id(
            &self.unanswered_tag_id,
            "products.*.forums.*.tag_automation.unanswered_tag_id",
        )
        .map(ForumTagId::new)
    }

    pub fn not_solved_tag_id(&self) -> Result<ForumTagId> {
        parse_id(
            &self.not_solved_tag_id,
            "products.*.forums.*.tag_automation.not_solved_tag_id",
        )
        .map(ForumTagId::new)
    }

    pub fn waiting_for_reply_tag_id(&self) -> Result<ForumTagId> {
        parse_id(
            &self.waiting_for_reply_tag_id,
            "products.*.forums.*.tag_automation.waiting_for_reply_tag_id",
        )
        .map(ForumTagId::new)
    }
}

impl ForumConfig {
    pub fn channel_id(&self) -> Result<ChannelId> {
        parse_id(&self.channel_id, "products.*.forums.*.channel_id").map(ChannelId::new)
    }

    pub fn solved_tag_id(&self) -> Result<ForumTagId> {
        parse_id(&self.solved_tag_id, "products.*.forums.*.solved_tag_id").map(ForumTagId::new)
    }

    pub fn remove_when_solved_tag_ids(&self) -> Result<Vec<ForumTagId>> {
        self.remove_when_solved_tag_ids
            .iter()
            .map(|id| {
                parse_id(id, "products.*.forums.*.remove_when_solved_tag_ids").map(ForumTagId::new)
            })
            .collect()
    }

    pub fn ignores_post(&self, post_id: ChannelId) -> bool {
        self.ignored_post_ids
            .iter()
            .filter_map(|id| id.parse::<u64>().ok())
            .any(|id| id == post_id.get())
    }

    pub fn developer_review_tag_id(&self) -> Result<Option<ForumTagId>> {
        self.developer_review_tag_id
            .as_deref()
            .map(|id| {
                parse_id(id, "products.*.forums.*.developer_review_tag_id").map(ForumTagId::new)
            })
            .transpose()
    }
}

impl Config {
    pub fn validate(&self) -> Result<()> {
        self.discord.guild_id()?;
        for (name, id) in &self.emojis {
            if name.trim().is_empty() {
                bail!("emoji names cannot be empty");
            }
            if let Some(id) = id {
                parse_id(id, &format!("emojis.{name}"))?;
            }
        }
        self.logging.startup_thread_id()?;
        self.logging.post_create_thread_id()?;
        self.logging.info_thread_id()?;
        self.logging.error_thread_id()?;
        self.authorization.authorized_role_id()?;
        if self.dashboard_auth.enabled {
            if self.dashboard_auth.allowed_user_ids.is_empty() {
                bail!(
                    "dashboard_auth.allowed_user_ids cannot be empty when authentication is enabled"
                );
            }
            self.dashboard_auth.allowed_user_ids()?;
            let redirect_uri = self.dashboard_auth.redirect_uri.as_deref().context(
                "dashboard_auth.redirect_uri is required when authentication is enabled",
            )?;
            validate_http_url(redirect_uri, "dashboard_auth.redirect_uri")?;
            if self.dashboard_auth.idle_hours == 0 || self.dashboard_auth.max_days == 0 {
                bail!("dashboard authentication session lifetimes must be greater than zero");
            }
        }
        self.private_details.channel_id()?;
        self.modmail.forum_channel_id()?;
        self.modmail.authorized_role_id()?;
        self.modmail.unanswered_tag_id()?;
        self.modmail.waiting_for_reply_tag_id()?;
        self.modmail.solved_tag_id()?;
        self.modmail.needs_attention_tag_id()?;
        validate_presence(&self.modmail.presence, "modmail.presence")?;
        self.sensitive_scanner.category_ids()?;
        self.sensitive_scanner.ignored_user_ids()?;
        if self.sensitive_scanner.enabled
            && (self.sensitive_scanner.category_ids.is_empty()
                || self.sensitive_scanner.ocr_workers == 0
                || self.sensitive_scanner.queue_capacity == 0
                || self.sensitive_scanner.max_attachments_per_message == 0
                || self.sensitive_scanner.max_image_bytes == 0
                || self.sensitive_scanner.max_text_file_bytes == 0
                || self.sensitive_scanner.max_image_pixels == 0)
        {
            bail!("enabled sensitive_scanner limits and category_ids must not be empty or zero");
        }
        self.contributors.role_id()?;
        self.verification.role_id()?;
        if self.verification.enabled && self.verification.channel_id()?.is_none() {
            bail!("verification.channel_id is required when verification is enabled");
        }
        if self.self_roles.enabled {
            if self.self_roles.channel_id()?.is_none() {
                bail!("self_roles.channel_id is required when self roles are enabled");
            }
            if self.self_roles.groups.is_empty() || self.self_roles.groups.len() > 25 {
                bail!("self_roles.groups must contain between 1 and 25 groups when enabled");
            }
            for (group_key, group) in &self.self_roles.groups {
                if !valid_component_key(group_key)
                    || group.label.trim().is_empty()
                    || group.label.chars().count() > 80
                {
                    bail!(
                        "self_roles group keys must contain only letters, numbers, underscores, or hyphens and labels may contain at most 80 characters"
                    );
                }
                if group.roles.is_empty() || group.roles.len() > 24 {
                    bail!(
                        "self_roles.groups.{group_key}.roles must contain between 1 and 24 roles"
                    );
                }
                if group.contributor_claim.as_ref().is_some_and(|claim| {
                    claim.label.trim().is_empty()
                        || claim.label.chars().count() > 100
                        || claim.description.trim().is_empty()
                        || claim.description.chars().count() > 200
                }) {
                    bail!(
                        "self role contributor claim labels and descriptions must contain between 1 and 100 or 200 characters respectively"
                    );
                }
                for (role_key, role) in &group.roles {
                    if !valid_component_key(role_key)
                        || role.label.trim().is_empty()
                        || role.label.chars().count() > 100
                    {
                        bail!(
                            "self role keys must contain only letters, numbers, underscores, or hyphens and labels may contain at most 100 characters"
                        );
                    }
                    if role
                        .description
                        .as_deref()
                        .is_some_and(|value| value.trim().is_empty() || value.chars().count() > 200)
                    {
                        bail!("self role descriptions must contain between 1 and 200 characters");
                    }
                    if role.access_summary.as_ref().is_some_and(|summary| {
                        summary.value.trim().is_empty() || summary.value.chars().count() > 100
                    }) {
                        bail!(
                            "self role access summary values must contain between 1 and 100 characters"
                        );
                    }
                    role.role_id()?;
                }
            }
        }
        if self.contributors.enabled && self.contributors.repositories.is_empty() {
            bail!("contributors.repositories must not be empty when enabled");
        }
        if self.contributors.sync_hours == 0 || self.contributors.verification_expiry_minutes == 0 {
            bail!("contributors sync and verification intervals must be greater than zero");
        }
        if self.contributors.repositories.iter().any(|repository| {
            repository
                .split_once('/')
                .is_none_or(|(owner, name)| owner.is_empty() || name.is_empty())
        }) {
            bail!("contributors.repositories entries must use owner/repository format");
        }
        validate_http_url(&self.paging.base_url, "paging.base_url")?;
        if self.paging.duplicate_cooldown_minutes == 0 {
            bail!("paging.duplicate_cooldown_minutes must be greater than zero");
        }
        if self.paging.response_timeout_hours != 12 {
            bail!("paging.response_timeout_hours must be 12 to match ntfy.sh retention");
        }

        validate_presence(&self.coolbot.presence, "coolbot.presence")?;
        if self.products.is_empty() {
            bail!("products must contain at least one product");
        }
        let forum_count = self
            .products
            .values()
            .map(|product| product.forums.len())
            .sum::<usize>();
        if forum_count > 25 {
            bail!("products may contain at most 25 forums for the destination selector");
        }
        for (product_name, product) in &self.products {
            if product.forums.is_empty() {
                bail!("products.{product_name}.forums must contain at least one forum");
            }
            if let Some(review) = &product.developer_review {
                review.station_channel_id()?;
                if review.user_types.is_empty() {
                    bail!("products.{product_name}.developer_review.user_types must not be empty");
                }
                if review.user_types.len() > 25 {
                    bail!(
                        "products.{product_name}.developer_review.user_types may contain at most 25 entries"
                    );
                }
                for (key, user_type) in &review.user_types {
                    if user_type.label.trim().is_empty() {
                        bail!(
                            "products.{product_name}.developer_review.user_types.{key}.label cannot be empty"
                        );
                    }
                    user_type.alert_role_id()?;
                }
            }
            if let Some(documentation) = &product.documentation {
                validate_http_url(
                    &documentation.index_url,
                    &format!("products.{product_name}.documentation.index_url"),
                )?;
                if documentation.sync_minutes == 0 {
                    bail!(
                        "products.{product_name}.documentation.sync_minutes must be greater than zero"
                    );
                }
            }
            for forum in product.forums.values() {
                forum.channel_id()?;
                forum.solved_tag_id()?;
                forum.remove_when_solved_tag_ids()?;
                forum.tag_automation.unanswered_tag_id()?;
                forum.tag_automation.not_solved_tag_id()?;
                forum.tag_automation.waiting_for_reply_tag_id()?;
                forum.developer_review_tag_id()?;
                for post_id in &forum.ignored_post_ids {
                    parse_id(post_id, "products.*.forums.*.ignored_post_ids")?;
                }
            }
        }

        Ok(())
    }

    pub fn forum_for_channel(&self, channel_id: ChannelId) -> Option<&ForumConfig> {
        self.products
            .values()
            .flat_map(|product| product.forums.values())
            .find(|forum| forum.channel_id().is_ok_and(|id| id == channel_id))
    }

    pub fn forum_identity(&self, channel_id: ChannelId) -> Option<(&str, &str, &ForumConfig)> {
        self.products.iter().find_map(|(product_name, product)| {
            product.forums.iter().find_map(|(forum_name, forum)| {
                forum
                    .channel_id()
                    .is_ok_and(|id| id == channel_id)
                    .then_some((product_name.as_str(), forum_name.as_str(), forum))
            })
        })
    }

    pub fn developer_review_for_channel(
        &self,
        channel_id: ChannelId,
    ) -> Option<(&str, &ProductConfig, &ForumConfig)> {
        self.products.iter().find_map(|(name, product)| {
            product
                .forums
                .values()
                .find(|forum| forum.channel_id().is_ok_and(|id| id == channel_id))
                .map(|forum| (name.as_str(), product, forum))
        })
    }

    pub fn forum_choices(&self) -> Result<Vec<(String, ChannelId)>> {
        self.products
            .iter()
            .flat_map(|(product, config)| {
                config.forums.iter().map(move |(forum, config)| {
                    Ok((
                        format!("{} — {}", display_name(product), display_name(forum)),
                        config.channel_id()?,
                    ))
                })
            })
            .collect()
    }

    pub fn forum_label(&self, channel_id: ChannelId) -> Option<String> {
        self.products.iter().find_map(|(product, config)| {
            config.forums.iter().find_map(|(forum, config)| {
                config
                    .channel_id()
                    .is_ok_and(|id| id == channel_id)
                    .then(|| format!("{} — {}", display_name(product), display_name(forum)))
            })
        })
    }
}

fn validate_presence(presence: &PresenceConfig, path: &str) -> Result<()> {
    if presence.activity.text.trim().is_empty() {
        bail!("{path}.activity.text cannot be empty");
    }
    if presence.reconcile_minutes == 0 {
        bail!("{path}.reconcile_minutes must be greater than zero");
    }
    Ok(())
}

fn display_name(value: &str) -> String {
    value
        .split(['_', '-'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().collect::<String>() + chars.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn valid_component_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn parse_id(value: &str, field: &str) -> Result<u64> {
    let id = value
        .parse::<u64>()
        .with_context(|| format!("{field} must be a Discord snowflake string"))?;
    if id == 0 {
        bail!("{field} cannot be zero");
    }
    Ok(id)
}

fn validate_http_url(value: &str, field: &str) -> Result<()> {
    if !(value.starts_with("https://") || value.starts_with("http://")) {
        bail!("{field} must use http or https");
    }
    Ok(())
}
