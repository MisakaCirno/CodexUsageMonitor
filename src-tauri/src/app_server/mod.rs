mod protocol;
mod quota;

pub(crate) use protocol::{AccountReadResult, AccountUsageReadResult};
pub(crate) use quota::{AppServerQuotaSnapshot, APP_SERVER_QUOTA_ADAPTER_VERSION};

use protocol::{
    AccountReadParams, ClientInfo, InitializeParams, RateLimitsReadResult, ACCOUNT_READ_METHOD,
    ACCOUNT_USAGE_READ_METHOD, RATE_LIMITS_READ_METHOD,
};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};
#[cfg(windows)]
use std::fs;
use std::{
    collections::HashMap,
    env,
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex as StdMutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::{Child, ChildStdin, Command},
    sync::{oneshot, Mutex as AsyncMutex},
    task::JoinHandle,
    time::timeout,
};

const CODEX_EXECUTABLE_ENV: &str = "CODEX_USAGE_MONITOR_CODEX_EXECUTABLE";
const CODEX_HOME_ENV: &str = "CODEX_HOME";
const CODEX_EXECUTABLE_NAME: &str = if cfg!(windows) { "codex.exe" } else { "codex" };
const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
const APP_SERVER_CLIENT_NAME: &str = "codex_usage_monitor";
const APP_SERVER_CLIENT_TITLE: &str = "Codex Usage Monitor";

type PendingSender = oneshot::Sender<Result<Value, AppServerError>>;
type PendingResponses = Arc<StdMutex<HashMap<u64, PendingSender>>>;

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AppServerHealthState {
    Idle,
    Starting,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerHealth {
    pub state: AppServerHealthState,
    pub executable: String,
    pub pid: Option<u32>,
    pub connected_at_ms: Option<i64>,
    pub request_count: u64,
    pub restart_count: u32,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerMethodProbe {
    pub method: String,
    pub success: bool,
    pub duration_ms: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerAccountProbeSummary {
    pub account_type: Option<String>,
    pub plan_type: Option<String>,
    pub credential_source: Option<String>,
    pub has_email: bool,
    pub requires_openai_auth: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerRateLimitsProbeSummary {
    pub bucket_count: usize,
    pub primary_limit_id: Option<String>,
    pub primary_limit_name: Option<String>,
    pub window_count: usize,
    pub windows_with_usage: usize,
    pub windows_with_duration: usize,
    pub windows_with_reset_time: usize,
    pub has_plan_type: bool,
    pub reset_credit_count: Option<u64>,
    pub reset_credit_details_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerUsageProbeSummary {
    pub has_summary: bool,
    pub populated_summary_field_count: usize,
    pub daily_bucket_count: Option<usize>,
    pub daily_buckets_have_dates: bool,
    pub daily_buckets_have_tokens: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppServerProbeReport {
    pub health: AppServerHealth,
    pub methods: Vec<AppServerMethodProbe>,
    pub account: Option<AppServerAccountProbeSummary>,
    pub rate_limits: Option<AppServerRateLimitsProbeSummary>,
    pub usage: Option<AppServerUsageProbeSummary>,
}

#[derive(Debug, Clone)]
enum AppServerError {
    Spawn(std::io::ErrorKind),
    Io,
    Disconnected,
    Timeout { method: String, timeout_ms: u64 },
    InvalidMessage,
    InvalidPayload { method: String },
    UnsupportedAuthLayout,
    Rpc { code: Option<i64> },
}

impl AppServerError {
    fn should_restart(&self) -> bool {
        matches!(
            self,
            Self::Io | Self::Disconnected | Self::Timeout { .. } | Self::InvalidMessage
        )
    }

    fn public_message(&self) -> String {
        match self {
            Self::Spawn(kind) => {
                format!("Unable to start the Codex app-server process ({kind:?}).")
            }
            Self::Io => "Codex app-server stdio failed.".to_string(),
            Self::Disconnected => "Codex app-server disconnected.".to_string(),
            Self::Timeout { method, timeout_ms } => {
                format!("Codex app-server method '{method}' timed out after {timeout_ms} ms.")
            }
            Self::InvalidMessage => {
                "Codex app-server returned an invalid protocol message.".to_string()
            }
            Self::InvalidPayload { method } => {
                format!("Codex app-server method '{method}' returned an incompatible payload.")
            }
            Self::UnsupportedAuthLayout => {
                "Codex app-server requires the selected credential file to be named auth.json."
                    .to_string()
            }
            Self::Rpc { code: Some(code) } => {
                format!("Codex app-server RPC request failed with code {code}.")
            }
            Self::Rpc { code: None } => "Codex app-server RPC request failed.".to_string(),
        }
    }
}

impl fmt::Display for AppServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.public_message())
    }
}

impl std::error::Error for AppServerError {}

struct AppServerConnection {
    auth_path: PathBuf,
    child: StdMutex<Child>,
    stdin: AsyncMutex<ChildStdin>,
    pending: PendingResponses,
    next_id: AtomicU64,
    alive: Arc<AtomicBool>,
    connected_at_ms: i64,
    request_count: AtomicU64,
    reader_task: JoinHandle<()>,
}

fn app_server_command(executable: &Path, auth_path: &Path) -> Result<Command, AppServerError> {
    let auth_home = auth_path
        .file_name()
        .filter(|name| *name == std::ffi::OsStr::new("auth.json"))
        .and_then(|_| auth_path.parent())
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or(AppServerError::UnsupportedAuthLayout)?;
    let mut command = Command::new(executable);
    command
        .arg("app-server")
        .env(CODEX_HOME_ENV, auth_home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    Ok(command)
}

impl AppServerConnection {
    async fn spawn(
        executable: &Path,
        auth_path: &Path,
        request_timeout: Duration,
    ) -> Result<Arc<Self>, AppServerError> {
        let mut command = app_server_command(executable, auth_path)?;
        let mut child = command
            .spawn()
            .map_err(|error| AppServerError::Spawn(error.kind()))?;
        let stdin = child.stdin.take().ok_or(AppServerError::Io)?;
        let stdout = child.stdout.take().ok_or(AppServerError::Io)?;
        let pending = PendingResponses::default();
        let alive = Arc::new(AtomicBool::new(true));
        let reader_task = spawn_stdout_reader(stdout, Arc::clone(&pending), Arc::clone(&alive));

        let connection = Arc::new(Self {
            auth_path: auth_path.to_path_buf(),
            child: StdMutex::new(child),
            stdin: AsyncMutex::new(stdin),
            pending,
            next_id: AtomicU64::new(1),
            alive,
            connected_at_ms: epoch_ms(),
            request_count: AtomicU64::new(0),
            reader_task,
        });

        let initialize_params = serde_json::to_value(InitializeParams {
            client_info: ClientInfo {
                name: APP_SERVER_CLIENT_NAME.to_string(),
                title: APP_SERVER_CLIENT_TITLE.to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
        })
        .map_err(|_| AppServerError::InvalidMessage)?;
        connection
            .request_value("initialize", Some(initialize_params), request_timeout)
            .await?;
        connection.notify("initialized", Some(json!({}))).await?;

        Ok(connection)
    }

    fn pid(&self) -> Option<u32> {
        self.child.lock().ok().and_then(|child| child.id())
    }

    fn is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    fn shutdown(&self) {
        self.alive.store(false, Ordering::Release);
        if let Ok(mut child) = self.child.lock() {
            let _ = child.start_kill();
        }
        fail_all_pending(&self.pending, AppServerError::Disconnected);
    }

    async fn request_value(
        &self,
        method: &str,
        params: Option<Value>,
        request_timeout: Duration,
    ) -> Result<Value, AppServerError> {
        if !self.is_alive() {
            return Err(AppServerError::Disconnected);
        }

        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (sender, receiver) = oneshot::channel();
        self.pending
            .lock()
            .map_err(|_| AppServerError::Disconnected)?
            .insert(id, sender);

        let mut message = json!({
            "method": method,
            "id": id,
        });
        if let Some(params) = params {
            message["params"] = params;
        }

        if let Err(error) = self.write_message(&message).await {
            remove_pending(&self.pending, id);
            self.alive.store(false, Ordering::Release);
            return Err(error);
        }
        self.request_count.fetch_add(1, Ordering::Relaxed);

        let timeout_ms = request_timeout.as_millis().min(u128::from(u64::MAX)) as u64;
        match timeout(request_timeout, receiver).await {
            Ok(Ok(result)) => result,
            Ok(Err(_)) => Err(AppServerError::Disconnected),
            Err(_) => {
                remove_pending(&self.pending, id);
                Err(AppServerError::Timeout {
                    method: method.to_string(),
                    timeout_ms,
                })
            }
        }
    }

    async fn notify(&self, method: &str, params: Option<Value>) -> Result<(), AppServerError> {
        let mut message = json!({ "method": method });
        if let Some(params) = params {
            message["params"] = params;
        }
        self.write_message(&message).await
    }

    async fn write_message(&self, message: &Value) -> Result<(), AppServerError> {
        let mut encoded =
            serde_json::to_vec(message).map_err(|_| AppServerError::InvalidMessage)?;
        encoded.push(b'\n');
        let mut stdin = self.stdin.lock().await;
        stdin
            .write_all(&encoded)
            .await
            .map_err(|_| AppServerError::Io)?;
        stdin.flush().await.map_err(|_| AppServerError::Io)
    }
}

impl Drop for AppServerConnection {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Release);
        self.reader_task.abort();
        if let Ok(mut child) = self.child.lock() {
            let _ = child.start_kill();
        }
        fail_all_pending(&self.pending, AppServerError::Disconnected);
    }
}

struct AppServerManagerState {
    connection: Option<Arc<AppServerConnection>>,
    phase: AppServerHealthState,
    restart_count: u32,
    last_error: Option<String>,
}

impl Default for AppServerManagerState {
    fn default() -> Self {
        Self {
            connection: None,
            phase: AppServerHealthState::Idle,
            restart_count: 0,
            last_error: None,
        }
    }
}

pub(crate) struct AppServerManager {
    executable: PathBuf,
    request_timeout: Duration,
    state: AsyncMutex<AppServerManagerState>,
}

impl Default for AppServerManager {
    fn default() -> Self {
        Self::new(resolve_codex_executable(), DEFAULT_REQUEST_TIMEOUT)
    }
}

impl AppServerManager {
    fn new(executable: PathBuf, request_timeout: Duration) -> Self {
        Self {
            executable,
            request_timeout,
            state: AsyncMutex::new(AppServerManagerState::default()),
        }
    }

    async fn connection(
        &self,
        auth_path: &Path,
    ) -> Result<Arc<AppServerConnection>, AppServerError> {
        let mut state = self.state.lock().await;
        if let Some(connection) = state.connection.as_ref() {
            if connection.is_alive() && connection.auth_path == auth_path {
                return Ok(Arc::clone(connection));
            }
            connection.shutdown();
            state.connection = None;
            state.restart_count = state.restart_count.saturating_add(1);
        }

        state.phase = AppServerHealthState::Starting;
        match AppServerConnection::spawn(&self.executable, auth_path, self.request_timeout).await {
            Ok(connection) => {
                state.phase = AppServerHealthState::Ready;
                state.last_error = None;
                state.connection = Some(Arc::clone(&connection));
                Ok(connection)
            }
            Err(error) => {
                state.phase = AppServerHealthState::Unavailable;
                state.last_error = Some(error.public_message());
                Err(error)
            }
        }
    }

    async fn invalidate_connection(
        &self,
        connection: &Arc<AppServerConnection>,
        error: &AppServerError,
    ) {
        let mut state = self.state.lock().await;
        let is_current = state
            .connection
            .as_ref()
            .is_some_and(|current| Arc::ptr_eq(current, connection));
        if !is_current {
            return;
        }

        connection.shutdown();
        state.connection = None;
        state.phase = AppServerHealthState::Unavailable;
        state.restart_count = state.restart_count.saturating_add(1);
        state.last_error = Some(error.public_message());
    }

    async fn request_value(
        &self,
        auth_path: &Path,
        method: &str,
        params: Option<Value>,
    ) -> Result<Value, AppServerError> {
        let connection = self.connection(auth_path).await?;
        let first_result = connection
            .request_value(method, params.clone(), self.request_timeout)
            .await;
        let Err(first_error) = first_result else {
            return first_result;
        };
        if !first_error.should_restart() {
            return Err(first_error);
        }

        self.invalidate_connection(&connection, &first_error).await;
        let restarted = self.connection(auth_path).await?;
        let second_result = restarted
            .request_value(method, params, self.request_timeout)
            .await;
        if let Err(error) = &second_result {
            if error.should_restart() {
                self.invalidate_connection(&restarted, error).await;
            }
        }
        second_result
    }

    async fn request<T: DeserializeOwned>(
        &self,
        auth_path: &Path,
        method: &str,
        params: Option<Value>,
    ) -> Result<T, AppServerError> {
        let value = self.request_value(auth_path, method, params).await?;
        serde_json::from_value(value).map_err(|_| AppServerError::InvalidPayload {
            method: method.to_string(),
        })
    }

    async fn account_read(&self, auth_path: &Path) -> Result<AccountReadResult, AppServerError> {
        let params = serde_json::to_value(AccountReadParams {
            refresh_token: false,
        })
        .map_err(|_| AppServerError::InvalidMessage)?;
        self.request(auth_path, ACCOUNT_READ_METHOD, Some(params))
            .await
    }

    pub(crate) async fn read_account(&self, auth_path: &Path) -> Result<AccountReadResult, String> {
        self.account_read(auth_path)
            .await
            .map_err(|error| error.public_message())
    }

    async fn rate_limits_read(
        &self,
        auth_path: &Path,
    ) -> Result<RateLimitsReadResult, AppServerError> {
        self.request(auth_path, RATE_LIMITS_READ_METHOD, None).await
    }

    pub(crate) async fn read_quota_snapshot(
        &self,
        auth_path: &Path,
    ) -> Result<AppServerQuotaSnapshot, String> {
        let result = self
            .rate_limits_read(auth_path)
            .await
            .map_err(|error| error.public_message())?;
        quota::adapt_rate_limits(result)
    }

    async fn account_usage_read(
        &self,
        auth_path: &Path,
    ) -> Result<AccountUsageReadResult, AppServerError> {
        self.request(auth_path, ACCOUNT_USAGE_READ_METHOD, None)
            .await
    }

    pub(crate) async fn read_account_usage(
        &self,
        auth_path: &Path,
    ) -> Result<AccountUsageReadResult, String> {
        self.account_usage_read(auth_path)
            .await
            .map_err(|error| error.public_message())
    }

    pub(crate) async fn health(&self) -> AppServerHealth {
        let state = self.state.lock().await;
        let connection = state.connection.as_ref();
        let phase = if connection.is_some_and(|connection| !connection.is_alive()) {
            AppServerHealthState::Unavailable
        } else {
            state.phase
        };

        AppServerHealth {
            state: phase,
            executable: executable_label(&self.executable),
            pid: connection.and_then(|connection| connection.pid()),
            connected_at_ms: connection.map(|connection| connection.connected_at_ms),
            request_count: connection
                .map(|connection| connection.request_count.load(Ordering::Relaxed))
                .unwrap_or(0),
            restart_count: state.restart_count,
            last_error: state.last_error.clone(),
        }
    }

    pub(crate) async fn probe_core_capabilities(&self, auth_path: &Path) -> AppServerProbeReport {
        let account_started = Instant::now();
        let account_result = self.account_read(auth_path).await;
        let account_probe = method_probe(ACCOUNT_READ_METHOD, account_started, &account_result);
        let account = account_result.ok().map(account_probe_summary);

        let rate_limits_started = Instant::now();
        let rate_limits_result = self.rate_limits_read(auth_path).await;
        let rate_limits_probe = method_probe(
            RATE_LIMITS_READ_METHOD,
            rate_limits_started,
            &rate_limits_result,
        );
        let rate_limits = rate_limits_result.ok().map(rate_limits_probe_summary);

        let usage_started = Instant::now();
        let usage_result = self.account_usage_read(auth_path).await;
        let usage_probe = method_probe(ACCOUNT_USAGE_READ_METHOD, usage_started, &usage_result);
        let usage = usage_result.ok().map(usage_probe_summary);

        AppServerProbeReport {
            health: self.health().await,
            methods: vec![account_probe, rate_limits_probe, usage_probe],
            account,
            rate_limits,
            usage,
        }
    }

    #[allow(dead_code)]
    pub(crate) async fn shutdown(&self) {
        let connection = {
            let mut state = self.state.lock().await;
            state.phase = AppServerHealthState::Idle;
            state.last_error = None;
            state.connection.take()
        };
        if let Some(connection) = connection {
            connection.shutdown();
        }
    }
}

fn spawn_stdout_reader(
    stdout: tokio::process::ChildStdout,
    pending: PendingResponses,
    alive: Arc<AtomicBool>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        loop {
            match lines.next_line().await {
                Ok(Some(line)) => {
                    if let Err(error) = dispatch_server_line(&line, &pending) {
                        alive.store(false, Ordering::Release);
                        fail_all_pending(&pending, error);
                        return;
                    }
                }
                Ok(None) | Err(_) => {
                    alive.store(false, Ordering::Release);
                    fail_all_pending(&pending, AppServerError::Disconnected);
                    return;
                }
            }
        }
    })
}

fn dispatch_server_line(line: &str, pending: &PendingResponses) -> Result<bool, AppServerError> {
    let message: Value = serde_json::from_str(line).map_err(|_| AppServerError::InvalidMessage)?;
    if message.get("method").is_some() {
        return Ok(false);
    }

    let Some(id) = message.get("id").and_then(Value::as_u64) else {
        return Ok(false);
    };
    let sender = pending
        .lock()
        .map_err(|_| AppServerError::Disconnected)?
        .remove(&id);
    let Some(sender) = sender else {
        return Ok(false);
    };

    let result = if let Some(error) = message.get("error") {
        Err(AppServerError::Rpc {
            code: error.get("code").and_then(Value::as_i64),
        })
    } else if message.get("result").is_some() {
        Ok(message.get("result").cloned().unwrap_or(Value::Null))
    } else {
        Err(AppServerError::InvalidMessage)
    };
    let _ = sender.send(result);
    Ok(true)
}

fn remove_pending(pending: &PendingResponses, id: u64) {
    if let Ok(mut pending) = pending.lock() {
        pending.remove(&id);
    }
}

fn fail_all_pending(pending: &PendingResponses, error: AppServerError) {
    let Ok(mut pending) = pending.lock() else {
        return;
    };
    for (_, sender) in pending.drain() {
        let _ = sender.send(Err(error.clone()));
    }
}

fn method_probe<T>(
    method: &str,
    started: Instant,
    result: &Result<T, AppServerError>,
) -> AppServerMethodProbe {
    AppServerMethodProbe {
        method: method.to_string(),
        success: result.is_ok(),
        duration_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
        error: result.as_ref().err().map(AppServerError::public_message),
    }
}

fn account_probe_summary(result: AccountReadResult) -> AppServerAccountProbeSummary {
    let account = result.account;
    AppServerAccountProbeSummary {
        account_type: account
            .as_ref()
            .and_then(|account| account.account_type.clone()),
        plan_type: account
            .as_ref()
            .and_then(|account| account.plan_type.clone()),
        credential_source: account
            .as_ref()
            .and_then(|account| account.credential_source.clone()),
        has_email: account
            .as_ref()
            .and_then(|account| account.email.as_ref())
            .is_some(),
        requires_openai_auth: result.requires_openai_auth,
    }
}

fn rate_limits_probe_summary(result: RateLimitsReadResult) -> AppServerRateLimitsProbeSummary {
    let primary_bucket = result.rate_limits.as_ref().or_else(|| {
        result
            .rate_limits_by_limit_id
            .get("codex")
            .or_else(|| result.rate_limits_by_limit_id.values().next())
    });
    let buckets = if result.rate_limits_by_limit_id.is_empty() {
        result.rate_limits.iter().collect::<Vec<_>>()
    } else {
        result.rate_limits_by_limit_id.values().collect::<Vec<_>>()
    };
    let windows = buckets
        .iter()
        .flat_map(|bucket| [bucket.primary.as_ref(), bucket.secondary.as_ref()])
        .flatten()
        .collect::<Vec<_>>();
    let has_plan_type = buckets.iter().any(|bucket| bucket.plan_type.is_some());
    let reset_credit_count = result
        .rate_limit_reset_credits
        .as_ref()
        .and_then(|credits| credits.available_count);
    let reset_credit_details_count = result
        .rate_limit_reset_credits
        .as_ref()
        .and_then(|credits| credits.credits.as_ref().map(Vec::len));

    AppServerRateLimitsProbeSummary {
        bucket_count: buckets.len(),
        primary_limit_id: primary_bucket.and_then(|bucket| bucket.limit_id.clone()),
        primary_limit_name: primary_bucket.and_then(|bucket| bucket.limit_name.clone()),
        window_count: windows.len(),
        windows_with_usage: windows
            .iter()
            .filter(|window| window.used_percent.is_some())
            .count(),
        windows_with_duration: windows
            .iter()
            .filter(|window| window.window_duration_mins.is_some())
            .count(),
        windows_with_reset_time: windows
            .iter()
            .filter(|window| window.resets_at.is_some())
            .count(),
        has_plan_type,
        reset_credit_count,
        reset_credit_details_count,
    }
}

fn usage_probe_summary(result: AccountUsageReadResult) -> AppServerUsageProbeSummary {
    let populated_summary_field_count = result
        .summary
        .as_ref()
        .map(|summary| {
            [
                summary.lifetime_tokens,
                summary.peak_daily_tokens,
                summary.longest_running_turn_sec,
                summary.current_streak_days,
                summary.longest_streak_days,
            ]
            .into_iter()
            .filter(Option::is_some)
            .count()
        })
        .unwrap_or(0);
    let daily_bucket_count = result.daily_usage_buckets.as_ref().map(Vec::len);
    let daily_buckets_have_dates = result
        .daily_usage_buckets
        .as_ref()
        .is_some_and(|buckets| buckets.iter().all(|bucket| !bucket.start_date.is_empty()));
    let daily_buckets_have_tokens = result
        .daily_usage_buckets
        .as_ref()
        .is_some_and(|buckets| buckets.iter().any(|bucket| bucket.tokens > 0));

    AppServerUsageProbeSummary {
        has_summary: result.summary.is_some(),
        populated_summary_field_count,
        daily_bucket_count,
        daily_buckets_have_dates,
        daily_buckets_have_tokens,
    }
}

fn executable_label(executable: &Path) -> String {
    executable
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("codex")
        .to_string()
}

fn resolve_codex_executable() -> PathBuf {
    resolve_codex_executable_from(
        env::var_os(CODEX_EXECUTABLE_ENV),
        env::var_os("PATH"),
        env::var_os("LOCALAPPDATA"),
    )
}

fn resolve_codex_executable_from(
    explicit: Option<OsString>,
    path_value: Option<OsString>,
    local_app_data: Option<OsString>,
) -> PathBuf {
    if let Some(explicit) = explicit.filter(|value| !value.is_empty()) {
        return PathBuf::from(explicit);
    }
    if let Some(executable) = executable_on_path(path_value) {
        return executable;
    }
    #[cfg(windows)]
    if let Some(executable) = codex_desktop_executable(local_app_data) {
        return executable;
    }
    #[cfg(not(windows))]
    let _ = local_app_data;

    PathBuf::from(CODEX_EXECUTABLE_NAME)
}

fn executable_on_path(path_value: Option<OsString>) -> Option<PathBuf> {
    let path_value = path_value?;
    env::split_paths(&path_value)
        .map(|directory| directory.join(CODEX_EXECUTABLE_NAME))
        .find(|candidate| candidate.is_file())
}

#[cfg(windows)]
fn codex_desktop_executable(local_app_data: Option<OsString>) -> Option<PathBuf> {
    let bin_root = PathBuf::from(local_app_data?)
        .join("OpenAI")
        .join("Codex")
        .join("bin");
    let mut candidates = Vec::new();
    let direct = bin_root.join(CODEX_EXECUTABLE_NAME);
    if direct.is_file() {
        candidates.push(direct);
    }
    if let Ok(entries) = fs::read_dir(&bin_root) {
        for entry in entries.flatten() {
            let candidate = entry.path().join(CODEX_EXECUTABLE_NAME);
            if candidate.is_file() {
                candidates.push(candidate);
            }
        }
    }

    candidates.into_iter().max_by(|left, right| {
        executable_modified_at(left)
            .cmp(&executable_modified_at(right))
            .then_with(|| left.cmp(right))
    })
}

#[cfg(windows)]
fn executable_modified_at(path: &Path) -> SystemTime {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .unwrap_or(UNIX_EPOCH)
}

fn epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn dispatches_result_to_matching_request() {
        let pending = PendingResponses::default();
        let (sender, receiver) = oneshot::channel();
        pending.lock().expect("pending").insert(7, sender);

        assert!(
            dispatch_server_line(r#"{"id":7,"result":{"ok":true}}"#, &pending).expect("dispatch")
        );
        assert_eq!(
            receiver.await.expect("response").expect("result"),
            json!({ "ok": true })
        );
    }

    #[tokio::test]
    async fn dispatches_rpc_error_without_exposing_unbounded_text() {
        let pending = PendingResponses::default();
        let (sender, receiver) = oneshot::channel();
        pending.lock().expect("pending").insert(8, sender);

        assert!(dispatch_server_line(
            r#"{"id":8,"error":{"code":-32000,"message":"Not authenticated"}}"#,
            &pending,
        )
        .expect("dispatch"));
        let error = receiver.await.expect("response").expect_err("rpc error");

        assert_eq!(
            error.public_message(),
            "Codex app-server RPC request failed with code -32000."
        );
    }

    #[test]
    fn ignores_notifications_and_server_requests() {
        let pending = PendingResponses::default();

        assert!(!dispatch_server_line(
            r#"{"method":"account/updated","params":{"authMode":"chatgpt"}}"#,
            &pending,
        )
        .expect("notification"));
        assert!(!dispatch_server_line(
            r#"{"id":99,"method":"attestation/generate","params":{}}"#,
            &pending,
        )
        .expect("server request"));
    }

    #[test]
    fn executable_health_label_does_not_expose_parent_directories() {
        let path = Path::new(r"C:\Users\example\bin\codex.exe");

        assert_eq!(executable_label(path), "codex.exe");
    }

    #[test]
    fn explicit_executable_override_wins_over_discovery() {
        let resolved = resolve_codex_executable_from(
            Some(OsString::from(r"C:\custom\codex.exe")),
            Some(OsString::from(r"C:\path")),
            Some(OsString::from(r"C:\local")),
        );

        assert_eq!(resolved, PathBuf::from(r"C:\custom\codex.exe"));
    }

    #[test]
    fn app_server_command_binds_the_requested_auth_home() {
        let auth_path = Path::new(r"C:\codex-accounts\active\auth.json");
        let command = app_server_command(Path::new(CODEX_EXECUTABLE_NAME), auth_path)
            .expect("supported auth layout");
        let configured_auth_home = command
            .as_std()
            .get_envs()
            .find(|(key, _)| key == &std::ffi::OsStr::new(CODEX_HOME_ENV))
            .and_then(|(_, value)| value)
            .map(PathBuf::from);

        assert_eq!(configured_auth_home.as_deref(), auth_path.parent());
        assert_eq!(
            command.as_std().get_args().collect::<Vec<_>>(),
            vec![std::ffi::OsStr::new("app-server")]
        );
    }

    #[test]
    fn app_server_command_rejects_nonstandard_auth_file_names() {
        let error = app_server_command(
            Path::new(CODEX_EXECUTABLE_NAME),
            Path::new(r"C:\codex-accounts\active\alternate.json"),
        )
        .expect_err("nonstandard auth layout must not select a different account");

        assert!(matches!(error, AppServerError::UnsupportedAuthLayout));
    }

    #[test]
    fn restart_policy_recovers_from_timeouts_and_protocol_corruption() {
        assert!(AppServerError::Timeout {
            method: "account/read".to_string(),
            timeout_ms: 8_000,
        }
        .should_restart());
        assert!(AppServerError::InvalidMessage.should_restart());
        assert!(!AppServerError::InvalidPayload {
            method: "account/read".to_string(),
        }
        .should_restart());
    }

    #[cfg(windows)]
    #[test]
    fn path_executable_wins_over_codex_desktop_fallback() {
        let fixture_root = temp_discovery_root("path-priority");
        let path_directory = fixture_root.join("path-bin");
        let path_executable = path_directory.join(CODEX_EXECUTABLE_NAME);
        let desktop_executable = fixture_root
            .join("local")
            .join("OpenAI")
            .join("Codex")
            .join("bin")
            .join(CODEX_EXECUTABLE_NAME);
        fs::create_dir_all(&path_directory).expect("create PATH fixture");
        fs::create_dir_all(desktop_executable.parent().expect("desktop parent"))
            .expect("create desktop fixture");
        fs::write(&path_executable, b"path").expect("write PATH executable");
        fs::write(&desktop_executable, b"desktop").expect("write desktop executable");
        let path_value = env::join_paths([path_directory]).expect("join PATH fixture");

        let resolved = resolve_codex_executable_from(
            None,
            Some(path_value),
            Some(fixture_root.join("local").into_os_string()),
        );

        assert_eq!(resolved, path_executable);
        let _ = fs::remove_dir_all(fixture_root);
    }

    #[cfg(windows)]
    #[test]
    fn discovers_codex_desktop_direct_executable() {
        let fixture_root = temp_discovery_root("direct");
        let executable = fixture_root
            .join("OpenAI")
            .join("Codex")
            .join("bin")
            .join(CODEX_EXECUTABLE_NAME);
        fs::create_dir_all(executable.parent().expect("executable parent"))
            .expect("create discovery fixture");
        fs::write(&executable, b"fixture").expect("write discovery fixture");

        let resolved = codex_desktop_executable(Some(fixture_root.clone().into_os_string()));

        assert_eq!(resolved.as_deref(), Some(executable.as_path()));
        let _ = fs::remove_dir_all(fixture_root);
    }

    #[cfg(windows)]
    #[test]
    fn discovers_codex_desktop_versioned_executable() {
        let local_app_data = temp_discovery_root("versioned");
        let executable = local_app_data
            .join("OpenAI")
            .join("Codex")
            .join("bin")
            .join("release-hash")
            .join(CODEX_EXECUTABLE_NAME);
        fs::create_dir_all(executable.parent().expect("executable parent"))
            .expect("create discovery fixture");
        fs::write(&executable, b"fixture").expect("write discovery fixture");

        let resolved = codex_desktop_executable(Some(local_app_data.clone().into_os_string()));

        assert_eq!(resolved.as_deref(), Some(executable.as_path()));
        let _ = fs::remove_dir_all(local_app_data);
    }

    #[cfg(windows)]
    fn temp_discovery_root(label: &str) -> PathBuf {
        env::temp_dir().join(format!(
            "codex-monitor-app-server-discovery-{label}-{}-{}",
            std::process::id(),
            epoch_ms()
        ))
    }

    #[tokio::test]
    #[ignore = "requires an installed Codex app-server and local Codex authentication"]
    async fn live_probe_matches_the_typed_core_contract() {
        let manager = AppServerManager::default();

        let auth_path =
            crate::settings::resolve_codex_auth_path(&crate::settings::AppSettings::default());
        let report = manager.probe_core_capabilities(&auth_path).await;

        assert_eq!(
            report.health.state,
            AppServerHealthState::Ready,
            "app-server probe via {} failed: {:?}",
            manager.executable.display(),
            report.health
        );
        assert!(report
            .methods
            .iter()
            .find(|probe| probe.method == ACCOUNT_READ_METHOD)
            .is_some_and(|probe| probe.success));
        assert!(report
            .methods
            .iter()
            .find(|probe| probe.method == RATE_LIMITS_READ_METHOD)
            .is_some_and(|probe| probe.success));
        assert!(report
            .methods
            .iter()
            .find(|probe| probe.method == ACCOUNT_USAGE_READ_METHOD)
            .is_some_and(|probe| probe.success));
        assert!(report.rate_limits.is_some());
        assert!(report.usage.is_some());

        let quota = manager
            .read_quota_snapshot(&auth_path)
            .await
            .expect("typed quota snapshot");
        assert!(!quota.windows.is_empty());

        let account = manager
            .read_account(&auth_path)
            .await
            .expect("typed account result");
        assert!(account.account.is_some() || account.requires_openai_auth.is_some());

        let activity = manager
            .read_account_usage(&auth_path)
            .await
            .expect("typed account-usage result");
        assert!(activity.summary.is_some() || activity.daily_usage_buckets.is_some());

        manager.shutdown().await;
    }
}
