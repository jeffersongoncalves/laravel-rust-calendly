//! Calendly API v2 client for Laravel for Rust: current user, event types, scheduled events and
//! invitees, cancellations, available and busy times, webhook subscriptions and organization
//! members.

use std::fmt;
use std::time::Duration;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

/// Package config, read from `CALENDLY_*` env vars.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendlyConfig {
    /// Personal access token or OAuth token, `CALENDLY_TOKEN`.
    pub token: Option<String>,
    /// `CALENDLY_TIMEOUT` (seconds), default 8.
    pub timeout: Duration,
    pub base_url: String,
}

impl Default for CalendlyConfig {
    fn default() -> Self {
        Self {
            token: None,
            timeout: Duration::from_secs(8),
            base_url: "https://api.calendly.com".into(),
        }
    }
}

/// A failed call.
#[derive(Debug)]
pub enum CalendlyError {
    /// Calendly refused the call: its `message` (or `title`), the HTTP status and the whole body.
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for CalendlyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api { message, .. } => f.write_str(message),
            Self::Http(error) => write!(f, "Calendly request failed: {error}"),
        }
    }
}

impl std::error::Error for CalendlyError {}

pub type Result<T> = std::result::Result<T, CalendlyError>;

/// Extra query parameters (`count`, `page_token`, `status`, `sort`, `min_start_time`, ...).
pub type Params<'a> = &'a [(&'a str, String)];

/// Who a listing is for: a user URI or an organization URI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner<'a> {
    User(&'a str),
    Organization(&'a str),
}

impl Owner<'_> {
    fn pair(self) -> (&'static str, String) {
        match self {
            Owner::User(uri) => ("user", uri.to_owned()),
            Owner::Organization(uri) => ("organization", uri.to_owned()),
        }
    }
}

/// Calendly API v2 client.
#[derive(Debug, Clone, Default)]
pub struct Calendly {
    config: CalendlyConfig,
}

fn query<'a>(
    first: impl IntoIterator<Item = (&'a str, String)>,
    params: Params<'a>,
) -> Vec<(&'a str, String)> {
    first.into_iter().chain(params.iter().cloned()).collect()
}

#[allow(clippy::missing_errors_doc)]
impl Calendly {
    #[must_use]
    pub fn new(config: CalendlyConfig) -> Self {
        Self { config }
    }

    async fn send(&self, request: impl FnOnce(PendingRequest) -> PendingRequest) -> Result<Value> {
        let mut pending = PendingRequest::new()
            .base_url(self.config.base_url.trim_end_matches('/'))
            .timeout(self.config.timeout)
            .accept_json();
        if let Some(token) = self.config.token.as_ref().filter(|t| !t.is_empty()) {
            pending = pending.token(token);
        }
        let response = request(pending).send().await.map_err(CalendlyError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["message"]
                .as_str()
                .or_else(|| body["title"].as_str())
                .map_or_else(
                    || format!("Calendly API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(CalendlyError::Api {
                status,
                message,
                body,
            });
        }
        Ok(body)
    }

    pub async fn get(&self, path: &str, query: Params<'_>) -> Result<Value> {
        let query = query.to_vec();
        self.send(|r| r.get(path).query(query)).await
    }

    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        self.send(|r| r.post(path).json(body)).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(|r| r.delete(path)).await
    }

    /// The token's user.
    pub async fn me(&self) -> Result<Value> {
        self.get("/users/me", &[]).await
    }

    pub async fn event_types(&self, owner: Owner<'_>, params: Params<'_>) -> Result<Value> {
        self.get("/event_types", &query([owner.pair()], params))
            .await
    }

    pub async fn event_type(&self, uuid: &str) -> Result<Value> {
        self.get(&format!("/event_types/{uuid}"), &[]).await
    }

    /// Scheduled events.
    pub async fn events(&self, owner: Owner<'_>, params: Params<'_>) -> Result<Value> {
        self.get("/scheduled_events", &query([owner.pair()], params))
            .await
    }

    pub async fn event(&self, uuid: &str) -> Result<Value> {
        self.get(&format!("/scheduled_events/{uuid}"), &[]).await
    }

    pub async fn cancel_event(&self, uuid: &str, reason: Option<&str>) -> Result<Value> {
        let body = reason.map_or_else(|| json!({}), |reason| json!({ "reason": reason }));
        self.post(&format!("/scheduled_events/{uuid}/cancellation"), body)
            .await
    }

    pub async fn event_invitees(&self, uuid: &str, params: Params<'_>) -> Result<Value> {
        self.get(&format!("/scheduled_events/{uuid}/invitees"), params)
            .await
    }

    /// Open slots of an event type (URI) between two ISO 8601 times (at most 7 days apart).
    pub async fn available_times(
        &self,
        event_type: &str,
        start_time: &str,
        end_time: &str,
    ) -> Result<Value> {
        self.get(
            "/event_type_available_times",
            &[
                ("event_type", event_type.to_owned()),
                ("start_time", start_time.to_owned()),
                ("end_time", end_time.to_owned()),
            ],
        )
        .await
    }

    pub async fn user_busy_times(
        &self,
        user: &str,
        start_time: &str,
        end_time: &str,
    ) -> Result<Value> {
        self.get(
            "/user_busy_times",
            &[
                ("user", user.to_owned()),
                ("start_time", start_time.to_owned()),
                ("end_time", end_time.to_owned()),
            ],
        )
        .await
    }

    /// Webhook subscriptions; `scope` is `organization` or `user` (then pass `user` in `params`).
    pub async fn webhooks(
        &self,
        organization: &str,
        scope: &str,
        params: Params<'_>,
    ) -> Result<Value> {
        self.get(
            "/webhook_subscriptions",
            &query(
                [
                    ("organization", organization.to_owned()),
                    ("scope", scope.to_owned()),
                ],
                params,
            ),
        )
        .await
    }

    /// Subscribe `url` to `events` (`invitee.created`, `invitee.canceled`, ...); a `Some(user)`
    /// scopes it to that user.
    pub async fn create_webhook(
        &self,
        url: &str,
        events: &[&str],
        organization: &str,
        user: Option<&str>,
    ) -> Result<Value> {
        let mut body = json!({
            "url": url,
            "events": events,
            "organization": organization,
            "scope": if user.is_some() { "user" } else { "organization" },
        });
        if let Some(user) = user {
            body["user"] = json!(user);
        }
        self.post("/webhook_subscriptions", body).await
    }

    pub async fn delete_webhook(&self, uuid: &str) -> Result<()> {
        self.delete(&format!("/webhook_subscriptions/{uuid}"))
            .await
            .map(drop)
    }

    pub async fn organization_members(
        &self,
        organization: &str,
        params: Params<'_>,
    ) -> Result<Value> {
        self.get(
            "/organization_memberships",
            &query([("organization", organization.to_owned())], params),
        )
        .await
    }
}

/// Reads `CALENDLY_*` and registers a shared [`Calendly`] (`Inject<Calendly>`).
pub struct CalendlyServiceProvider;

impl ServiceProvider for CalendlyServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        let defaults = CalendlyConfig::default();
        config.set(CalendlyConfig {
            token: env
                .get::<String>("CALENDLY_TOKEN")
                .filter(|v| !v.is_empty()),
            timeout: env
                .get::<u64>("CALENDLY_TIMEOUT")
                .map_or(defaults.timeout, Duration::from_secs),
            ..defaults
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<CalendlyConfig>().clone();
        app.instance(Calendly::new(config));
    }
}
