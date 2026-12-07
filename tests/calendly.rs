use laravel::config::Env;
use laravel::http::client;
use laravel::testing::prelude::*;
use laravel_rust_calendly::{Calendly, CalendlyConfig, CalendlyError, Owner};
use serde_json::{Value, json};

const ORG: &str = "https://api.calendly.com/organizations/O1";

fn calendly() -> Calendly {
    Calendly::new(CalendlyConfig {
        token: Some("tok".into()),
        ..CalendlyConfig::default()
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[tokio::test]
async fn calls_the_api() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "collection": [] }));
            let calendly = calendly();
            calendly
                .events(Owner::Organization(ORG), &[("status", "active".into())])
                .await?;
            calendly.cancel_event("E1", Some("Sick")).await?;
            calendly
                .create_webhook("https://app.test/hook", &["invitee.created"], ORG, None)
                .await?;
            calendly.delete_webhook("W1").await?;

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://api.calendly.com/scheduled_events?organization=https%3A%2F%2Fapi.calendly.com%2Forganizations%2FO1&status=active"
            );
            assert_eq!(sent[0].header("authorization"), Some("Bearer tok"));
            assert_eq!(sent[1].url(), "https://api.calendly.com/scheduled_events/E1/cancellation");
            assert_eq!(sent[1].json::<Value>().unwrap(), json!({ "reason": "Sick" }));
            assert_eq!(
                sent[2].json::<Value>().unwrap(),
                json!({ "url": "https://app.test/hook", "events": ["invitee.created"], "organization": ORG, "scope": "organization" })
            );
            assert_eq!(sent[3].method(), "DELETE");
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn reports_errors() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(404)
                    .json(json!({ "title": "Resource Not Found", "message": "The server could not find the requested resource." })),
            );
            match calendly().event("nope").await {
                Err(CalendlyError::Api { status, message, .. }) => {
                    assert_eq!((status, message.as_str()), (404, "The server could not find the requested resource."));
                }
                other => panic!("{other:?}"),
            }
            Ok::<(), laravel::Error>(())
        })
        .await
        .unwrap();
}
