![Laravel Rust Calendly](banners/laravel-rust-calendly.png)

# Laravel Rust Calendly

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-calendly?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-calendly/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-calendly/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-calendly/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-calendly?style=flat-square)](LICENSE.md)

[Calendly API v2](https://developer.calendly.com/api-docs) client for [Laravel for Rust](https://laravel.com/rust): current user, event types, scheduled events and invitees, cancellations, available and busy times, webhook subscriptions and organization members.

Rust port of [jeffersongoncalves/laravel-calendly](https://github.com/jeffersongoncalves/laravel-calendly). The PHP package logs and returns `null` on failure; here a failed call is an `Err` carrying Calendly's status and message.

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-calendly = { git = "https://github.com/jeffersongoncalves/laravel-rust-calendly" }
```

```rust
providers.add(laravel_rust_calendly::CalendlyServiceProvider);
```

| Env | Default | |
|---|---|---|
| `CALENDLY_TOKEN` | unset | Personal access token or OAuth token (bearer) |
| `CALENDLY_TIMEOUT` | `8` | Seconds |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_calendly::{Calendly, Owner};

async fn bookings(calendly: Inject<Calendly>) -> laravel::Result<()> {
    let me = calendly.me().await?;
    let org = me["resource"]["current_organization"].as_str().unwrap_or_default();
    let events = calendly
        .events(Owner::Organization(org), &[("status", "active".into()), ("count", "50".into())])
        .await?;
    calendly.cancel_event("EVENT_UUID", Some("Rescheduling")).await?;
    calendly
        .create_webhook("https://example.com/calendly", &["invitee.created", "invitee.canceled"], org, None)
        .await?;
    Ok(())
}
```

| Call | |
|---|---|
| `me()` | |
| `event_types(owner, params)`, `event_type(uuid)` | `Owner::User(uri)` or `Owner::Organization(uri)` |
| `events(owner, params)`, `event(uuid)`, `cancel_event(uuid, reason)`, `event_invitees(uuid, params)` | |
| `available_times(event_type, start, end)`, `user_busy_times(user, start, end)` | ISO 8601 times |
| `webhooks(org, scope, params)`, `create_webhook(url, events, org, user)`, `delete_webhook(uuid)` | `Some(user)` = user scope |
| `organization_members(org, params)` | |

Every call returns the API's JSON as `serde_json::Value`; `get/post/delete` reach any other endpoint.

## Errors

`Result<Value, CalendlyError>`: `Api { status, message, body }` with Calendly's `message` or `title`, `Http(..)`. The PHP package's "user or organization" check is the `Owner` type here.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).
