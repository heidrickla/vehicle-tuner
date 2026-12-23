//! The HTTP side: the pages, which are built into the program, and a small JSON API.
//!
//! On this computer alone, the Host header is held to its own names, so a web page elsewhere
//! cannot reach the API through a name of its own. Bound to anything wider, every API call needs
//! the access key. A change needs a header a form or a plain link cannot send.

use crate::app::App;
use crate::sim::Fault;
use axum::body::Body;
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const KEY_HEADER: &str = "x-vt-key";
pub const CHANGE_HEADER: &str = "x-vt-dash";

#[derive(Clone)]
pub enum Access {
    /// Bound to a loopback address.
    ThisComputer,
    /// Bound wider: the key every API call carries.
    Key(Arc<str>),
}

pub fn router(app: Arc<App>, access: Access) -> Router {
    let api = Router::new()
        .route("/overview", get(overview))
        .route("/vehicle/{id}", get(page))
        .route("/live", get(live))
        .route("/connect", post(connect))
        .route("/disconnect", post(disconnect))
        .route("/read", post(read))
        .route("/fault", post(fault))
        .route("/plan", post(plan))
        .route("/restore", post(restore))
        .route("/write", post(write))
        .with_state(app)
        .layer(from_fn_with_state(access.clone(), key));
    Router::new()
        .route(
            "/",
            get(|| file("text/html", include_str!("../web/index.html"))),
        )
        .route(
            "/app.css",
            get(|| file("text/css", include_str!("../web/app.css"))),
        )
        .route(
            "/app.js",
            get(|| file("text/javascript", include_str!("../web/app.js"))),
        )
        .route(
            "/charts.js",
            get(|| file("text/javascript", include_str!("../web/charts.js"))),
        )
        .route(
            "/icon.svg",
            get(|| file("image/svg+xml", include_str!("../web/icon.svg"))),
        )
        .route(
            "/manifest.webmanifest",
            get(|| {
                file(
                    "application/manifest+json",
                    include_str!("../web/manifest.webmanifest"),
                )
            }),
        )
        .nest("/api", api)
        .layer(from_fn_with_state(access, host))
}

async fn file(kind: &'static str, text: &'static str) -> Response {
    let mut r = Response::new(Body::from(text));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    if kind == "text/html" || kind == "text/css" || kind == "text/javascript" {
        h.insert(header::CONTENT_TYPE, with_charset(kind));
    }
    r
}

fn with_charset(kind: &str) -> HeaderValue {
    HeaderValue::from_str(&format!("{kind}; charset=utf-8"))
        .unwrap_or_else(|_| HeaderValue::from_static("text/plain"))
}

fn refuse(status: StatusCode, why: &str) -> Response {
    #[derive(Serialize)]
    struct Refused<'a> {
        error: &'a str,
    }
    (status, Json(Refused { error: why })).into_response()
}

async fn host(State(access): State<Access>, request: Request, next: Next) -> Response {
    if matches!(access, Access::ThisComputer) && !names_this_computer(request.headers()) {
        return refuse(
            StatusCode::FORBIDDEN,
            "The dashboard answers only on this computer's own address.",
        );
    }
    let mut r = next.run(request).await;
    let h = r.headers_mut();
    for (name, value) in [
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'self'; img-src 'self' data:; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::CACHE_CONTROL, "no-store"),
    ] {
        h.insert(name, HeaderValue::from_static(value));
    }
    r
}

fn names_this_computer(headers: &HeaderMap) -> bool {
    let host = headers
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .unwrap_or_default();
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    name.eq_ignore_ascii_case("localhost") || name == "127.0.0.1" || name == "::1"
}

async fn key(State(access): State<Access>, request: Request, next: Next) -> Response {
    let h = request.headers();
    if let Access::Key(key) = &access {
        let given = h.get(KEY_HEADER).map(HeaderValue::as_bytes);
        if !given.is_some_and(|g| same(g, key.as_bytes())) {
            return refuse(
                StatusCode::UNAUTHORIZED,
                "Open the link the dashboard printed when it started; it holds the access key.",
            );
        }
    }
    if request.method() == Method::POST && !h.contains_key(CHANGE_HEADER) {
        return refuse(StatusCode::FORBIDDEN, "Not from the dashboard's own page.");
    }
    next.run(request).await
}

/// Compares every byte, so the time taken tells nothing about how much of a key was right.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

type Answer<T> = Result<Json<T>, Response>;

fn answer<T: Serialize>(r: Result<T, String>) -> Answer<T> {
    r.map(Json).map_err(|e| refuse(StatusCode::CONFLICT, &e))
}

#[derive(Serialize)]
struct Done {}

fn done(r: Result<(), String>) -> Answer<Done> {
    answer(r.map(|()| Done {}))
}

async fn overview(State(app): State<Arc<App>>) -> Json<crate::app::Overview> {
    Json(app.overview())
}

async fn page(State(app): State<Arc<App>>, Path(id): Path<String>) -> Answer<crate::app::Page> {
    answer(app.page(&id))
}

async fn live(State(app): State<Arc<App>>) -> Json<crate::app::LiveState> {
    Json(app.live())
}

#[derive(Deserialize)]
struct Connect {
    vehicle: String,
    #[serde(default)]
    simulated: bool,
    #[serde(default)]
    reset: bool,
    #[serde(default)]
    address: Option<String>,
}

async fn connect(State(app): State<Arc<App>>, Json(c): Json<Connect>) -> Answer<Done> {
    done(app.connect(&c.vehicle, c.simulated, c.reset, c.address.as_deref()))
}

async fn disconnect(State(app): State<Arc<App>>) -> Answer<Done> {
    let _: Json<Done> = done(app.disconnect())?;
    // Usually over within one round of live values; a long read is left to end on its own.
    for _ in 0..40 {
        if app.disconnected() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    done(Ok(()))
}

async fn read(State(app): State<Arc<App>>) -> Answer<Done> {
    done(app.read())
}

#[derive(Deserialize)]
struct SetFault {
    fault: Fault,
}

async fn fault(State(app): State<Arc<App>>, Json(f): Json<SetFault>) -> Answer<Done> {
    done(app.fault(f.fault))
}

#[derive(Deserialize)]
struct Choose {
    vehicle: String,
    setting: String,
    choice: String,
}

async fn plan(State(app): State<Arc<App>>, Json(c): Json<Choose>) -> Answer<crate::app::PlanView> {
    answer(app.plan(&c.vehicle, &c.setting, &c.choice))
}

#[derive(Deserialize)]
struct Restore {
    vehicle: String,
    change: String,
}

async fn restore(
    State(app): State<Arc<App>>,
    Json(r): Json<Restore>,
) -> Answer<crate::app::PlanView> {
    answer(app.restore(&r.vehicle, &r.change))
}

#[derive(Deserialize)]
struct Confirm {
    plan: String,
}

async fn write(State(app): State<Arc<App>>, Json(c): Json<Confirm>) -> Answer<Done> {
    done(app.write(&c.plan))
}
