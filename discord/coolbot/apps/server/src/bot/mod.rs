pub(crate) mod automation;
pub(crate) mod commands;
mod contributor_role;
pub(crate) mod developer_review;
mod doc_search;
mod events;
mod honeypot;
pub(crate) mod incomplete_post;
mod metrics;
pub(crate) mod modmail;
mod move_to_community;
mod onboarding;
pub(crate) mod orbit;
mod paging;
mod post_owner;
mod post_recovery;
mod presence;
mod private_details;
mod self_roles;
pub(crate) mod sensitive;
pub(crate) mod solved_workflow;
mod startup;
pub(crate) mod suggest_solved;
mod support_index;
mod support_note;
mod support_post;
mod tag_automation;
mod verification;

use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc, Mutex, OnceLock, RwLock,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

use anyhow::{Context, Result};
use serenity::{
    Client,
    all::{GatewayIntents, GuildId, MessageId, UserId},
    gateway::ShardManager,
};
use sqlx::SqlitePool;
use tokio::sync::broadcast;
use tracing::info;

use crate::config::{Config, DashboardAuthSecrets, Environment, Settings};

pub use metrics::StatsSnapshot;

pub struct State {
    pub(crate) config: Config,
    pub(crate) database: SqlitePool,
    pub(crate) dashboard_auth: DashboardAuthSecrets,
    pub(crate) environment: Environment,
    pub(crate) trusted_proxy_hops: usize,
    pub(crate) guild_id: GuildId,
    guild_name: RwLock<Option<String>>,
    dashboard_context: OnceLock<serenity::all::Context>,
    modmail_context: OnceLock<serenity::all::Context>,
    modmail_user_id: OnceLock<UserId>,
    command_updates: broadcast::Sender<()>,
    contributor_updates: broadcast::Sender<()>,
    documentation_updates: broadcast::Sender<()>,
    member_updates: broadcast::Sender<()>,
    modmail_updates: broadcast::Sender<()>,
    honeypot_updates: broadcast::Sender<()>,
    log_updates: broadcast::Sender<()>,
    paging_updates: broadcast::Sender<()>,
    post_updates: broadcast::Sender<()>,
    sensitive_updates: broadcast::Sender<()>,
    self_role_updates: broadcast::Sender<()>,
    verification_updates: broadcast::Sender<()>,
    automation_updates: broadcast::Sender<()>,
    access_updates: broadcast::Sender<()>,
    current_members: AtomicU64,
    registered_commands: RwLock<HashSet<String>>,
    initialized: AtomicBool,
    incomplete_worker_started: AtomicBool,
    pub(crate) contributor_worker_started: AtomicBool,
    metrics: metrics::Metrics,
    metrics_worker_started: AtomicBool,
    pub(crate) modmail_lock: tokio::sync::Mutex<()>,
    pub(crate) modmail_presence_reconciler_started: AtomicBool,
    closure_worker_started: AtomicBool,
    documentation_worker_started: AtomicBool,
    document_selections: Mutex<HashMap<u64, crate::database::documentation::Entry>>,
    presence_reconciler_started: AtomicBool,
    paging: crate::config::PagingSecrets,
    paging_worker_started: AtomicBool,
    recovery_worker_started: AtomicBool,
    started_at: Instant,
    reconnects: AtomicU64,
    shard_manager: OnceLock<Arc<ShardManager>>,
    session_started_at: RwLock<Instant>,
    support_moves: Mutex<HashSet<MessageId>>,
    tag_automation_lock: tokio::sync::Mutex<()>,
    webhook_lock: tokio::sync::Mutex<()>,
    user_id: OnceLock<UserId>,
    pub(crate) autoresponses: RwLock<Vec<automation::Autoresponse>>,
    pub(crate) moderation_rules: RwLock<Vec<automation::Moderation>>,
    pub(crate) orbit: Option<orbit::Client>,
}

pub struct Handler {
    state: Arc<State>,
}

pub async fn run(settings: Settings, database: SqlitePool) -> Result<()> {
    let (command_updates, _) = broadcast::channel(32);
    let (contributor_updates, _) = broadcast::channel(32);
    let (documentation_updates, _) = broadcast::channel(32);
    let (member_updates, _) = broadcast::channel(32);
    let (modmail_updates, _) = broadcast::channel(32);
    let (honeypot_updates, _) = broadcast::channel(32);
    let (log_updates, _) = broadcast::channel(32);
    let (paging_updates, _) = broadcast::channel(32);
    let (post_updates, _) = broadcast::channel(32);
    let (sensitive_updates, _) = broadcast::channel(32);
    let (self_role_updates, _) = broadcast::channel(32);
    let (verification_updates, _) = broadcast::channel(32);
    let (automation_updates, _) = broadcast::channel(32);
    let (access_updates, _) = broadcast::channel(32);
    let state = Arc::new(State {
        database: database.clone(),
        dashboard_auth: settings.dashboard_auth,
        guild_id: settings.config.discord.guild_id()?,
        guild_name: RwLock::new(None),
        dashboard_context: OnceLock::new(),
        modmail_context: OnceLock::new(),
        modmail_user_id: OnceLock::new(),
        command_updates,
        contributor_updates,
        documentation_updates,
        member_updates,
        modmail_updates,
        honeypot_updates,
        log_updates,
        paging_updates,
        post_updates,
        sensitive_updates,
        self_role_updates,
        verification_updates,
        automation_updates,
        access_updates,
        current_members: AtomicU64::new(0),
        registered_commands: RwLock::new(HashSet::new()),
        config: settings.config,
        environment: settings.environment,
        trusted_proxy_hops: settings.trusted_proxy_hops,
        initialized: AtomicBool::new(false),
        incomplete_worker_started: AtomicBool::new(false),
        contributor_worker_started: AtomicBool::new(false),
        metrics: metrics::Metrics::new(database.clone()),
        metrics_worker_started: AtomicBool::new(false),
        modmail_lock: tokio::sync::Mutex::new(()),
        modmail_presence_reconciler_started: AtomicBool::new(false),
        closure_worker_started: AtomicBool::new(false),
        documentation_worker_started: AtomicBool::new(false),
        document_selections: Mutex::new(HashMap::new()),
        paging: settings.paging,
        paging_worker_started: AtomicBool::new(false),
        presence_reconciler_started: AtomicBool::new(false),
        recovery_worker_started: AtomicBool::new(false),
        started_at: Instant::now(),
        reconnects: AtomicU64::new(0),
        shard_manager: OnceLock::new(),
        session_started_at: RwLock::new(Instant::now()),
        support_moves: Mutex::new(HashSet::new()),
        tag_automation_lock: tokio::sync::Mutex::new(()),
        webhook_lock: tokio::sync::Mutex::new(()),
        user_id: OnceLock::new(),
        autoresponses: RwLock::new(Vec::new()),
        moderation_rules: RwLock::new(Vec::new()),
        orbit: settings.orbit.map(orbit::Client::new),
    });
    crate::database::cleanup::start(state.database.clone());
    let handler = Handler {
        state: Arc::clone(&state),
    };
    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;
    let mut client = Client::builder(&settings.coolbot_token, intents)
        .event_handler(handler)
        .await
        .context("failed to create Discord client")?;
    let mut modmail = Client::builder(
        &settings.modmail_token,
        GatewayIntents::GUILDS | GatewayIntents::DIRECT_MESSAGES,
    )
    .event_handler(modmail::Handler::new(Arc::clone(&state)))
    .await
    .context("failed to create Modmail Discord client")?;
    state
        .shard_manager
        .set(Arc::clone(&client.shard_manager))
        .map_err(|_| anyhow::anyhow!("Discord shard manager was already initialized"))?;

    info!(guild_id = %state.guild_id, "Starting Discord gateway client");
    tokio::select! {
        result = crate::api::serve(Arc::clone(&state)) => result.context("dashboard API stopped unexpectedly"),
        result = client.start() => result.context("Discord gateway client stopped unexpectedly"),
        result = modmail.start() => result.context("Modmail gateway client stopped unexpectedly"),
    }
}

impl State {
    pub(crate) fn access_events(&self) -> broadcast::Receiver<()> {
        self.access_updates.subscribe()
    }

    pub(crate) fn notify_access_update(&self) {
        let _ = self.access_updates.send(());
    }

    pub(crate) fn self_role_events(&self) -> broadcast::Receiver<()> {
        self.self_role_updates.subscribe()
    }

    pub(crate) fn notify_self_role_update(&self) {
        let _ = self.self_role_updates.send(());
    }

    pub(crate) fn automation_events(&self) -> broadcast::Receiver<()> {
        self.automation_updates.subscribe()
    }
    pub(crate) fn notify_message_automation_update(&self) {
        let _ = self.automation_updates.send(());
    }
    pub(crate) fn notify_moderation_update(&self) {
        let _ = self.automation_updates.send(());
    }
    pub(crate) fn set_guild_name(&self, name: String) {
        *self.guild_name.write().expect("guild name lock poisoned") = Some(name);
    }

    pub(crate) fn guild_name(&self) -> String {
        self.guild_name
            .read()
            .expect("guild name lock poisoned")
            .clone()
            .unwrap_or_else(|| "the Discord server".to_owned())
    }

    pub(crate) fn modmail_context(&self) -> anyhow::Result<&serenity::all::Context> {
        self.modmail_context
            .get()
            .context("Modmail gateway context is unavailable")
    }

    pub(crate) fn set_modmail_context(&self, context: serenity::all::Context) {
        let _ = self.modmail_context.set(context);
    }

    pub(crate) fn set_modmail_user_id(&self, user_id: UserId) {
        let _ = self.modmail_user_id.set(user_id);
    }

    pub(crate) fn modmail_user_id(&self) -> anyhow::Result<UserId> {
        self.modmail_user_id
            .get()
            .copied()
            .context("Modmail user is unavailable")
    }

    pub(crate) fn modmail_events(&self) -> broadcast::Receiver<()> {
        self.modmail_updates.subscribe()
    }

    pub(crate) fn notify_modmail_update(&self) {
        let _ = self.modmail_updates.send(());
    }
    pub(crate) fn dashboard_context(&self) -> anyhow::Result<&serenity::all::Context> {
        self.dashboard_context
            .get()
            .context("Discord gateway context is unavailable")
    }

    pub(crate) fn set_dashboard_context(&self, context: serenity::all::Context) {
        let _ = self.dashboard_context.set(context);
    }
    pub(crate) fn registered_commands(&self) -> HashSet<String> {
        self.registered_commands
            .read()
            .expect("registered commands lock poisoned")
            .clone()
    }

    pub(crate) fn set_registered_commands(&self, commands: HashSet<String>) {
        *self
            .registered_commands
            .write()
            .expect("registered commands lock poisoned") = commands;
        let _ = self.command_updates.send(());
    }

    pub(crate) fn command_events(&self) -> broadcast::Receiver<()> {
        self.command_updates.subscribe()
    }

    pub(crate) fn contributor_events(&self) -> broadcast::Receiver<()> {
        self.contributor_updates.subscribe()
    }
    pub(crate) fn notify_contributor_update(&self) {
        let _ = self.contributor_updates.send(());
    }

    pub(crate) async fn sync_contributors(&self) -> anyhow::Result<usize> {
        contributor_role::sync(self).await
    }

    pub(crate) fn notify_command_update(&self) {
        let _ = self.command_updates.send(());
    }

    pub(crate) fn sensitive_events(&self) -> broadcast::Receiver<()> {
        self.sensitive_updates.subscribe()
    }

    pub(crate) fn notify_sensitive_update(&self) {
        let _ = self.sensitive_updates.send(());
    }

    pub(crate) fn documentation_events(&self) -> broadcast::Receiver<()> {
        self.documentation_updates.subscribe()
    }

    pub(crate) fn notify_documentation_update(&self) {
        let _ = self.documentation_updates.send(());
    }

    pub(crate) async fn sync_documentation(
        &self,
        product: &str,
        trigger: &str,
    ) -> anyhow::Result<()> {
        doc_search::sync_documentation(self, product, trigger).await?;
        Ok(())
    }

    pub(crate) fn current_members(&self) -> u64 {
        self.current_members.load(Ordering::Acquire)
    }

    pub(crate) fn set_current_members(&self, count: u64) {
        self.current_members.store(count, Ordering::Release);
    }

    pub(crate) fn member_joined(&self) -> u64 {
        self.current_members.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub(crate) fn member_left(&self) -> u64 {
        self.current_members
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |count| {
                count.checked_sub(1)
            })
            .map_or(0, |previous| previous - 1)
    }

    pub(crate) fn member_events(&self) -> broadcast::Receiver<()> {
        self.member_updates.subscribe()
    }

    pub(crate) fn notify_member_update(&self) {
        let _ = self.member_updates.send(());
    }

    pub(crate) fn honeypot_events(&self) -> broadcast::Receiver<()> {
        self.honeypot_updates.subscribe()
    }

    pub(crate) fn notify_honeypot_update(&self) {
        let _ = self.honeypot_updates.send(());
    }

    pub(crate) fn log_events(&self) -> broadcast::Receiver<()> {
        self.log_updates.subscribe()
    }

    pub(crate) fn notify_log_update(&self) {
        let _ = self.log_updates.send(());
    }

    pub(crate) async fn record_log(
        &self,
        entry: crate::database::activity_logs::NewEntry<'_>,
    ) -> anyhow::Result<()> {
        crate::database::activity_logs::record(&self.database, entry).await?;
        self.notify_log_update();
        Ok(())
    }

    pub(crate) fn paging_events(&self) -> broadcast::Receiver<()> {
        self.paging_updates.subscribe()
    }

    pub(crate) fn notify_paging_update(&self) {
        let _ = self.paging_updates.send(());
    }

    pub(crate) fn post_events(&self) -> broadcast::Receiver<()> {
        self.post_updates.subscribe()
    }

    pub(crate) fn notify_post_update(&self) {
        let _ = self.post_updates.send(());
    }

    pub(crate) fn verification_events(&self) -> broadcast::Receiver<()> {
        self.verification_updates.subscribe()
    }
    pub(crate) fn notify_verification_update(&self) {
        let _ = self.verification_updates.send(());
    }

    pub(crate) fn intent_access_verified(&self) -> bool {
        self.initialized.load(Ordering::Acquire)
    }

    pub async fn stats_snapshot(&self, hours: f64) -> anyhow::Result<StatsSnapshot> {
        self.metrics.snapshot(self, hours).await
    }

    pub fn stats_events(&self) -> tokio::sync::broadcast::Receiver<()> {
        self.metrics.subscribe()
    }
}
