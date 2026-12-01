//! QuoteMap server: a small JSON API plus the embedded front-end.
//!
//!   cargo run --release            # http://127.0.0.1:8787
//!   QUOTEMAP_ADDR=0.0.0.0:3000 cargo run --release

use axum::{
    extract::{Json, Query},
    http::{header, StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use quotemap::{
    catalog,
    geo::{BBox, LatLng},
    quote::{self, QuoteError, QuoteRequest, DEFAULT_ROAD_FACTOR, MAX_CANDIDATES},
    world,
};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(RustEmbed)]
#[folder = "static/"]
struct Assets;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

struct ApiError(StatusCode, String);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<QuoteError> for ApiError {
    fn from(e: QuoteError) -> Self {
        ApiError(StatusCode::BAD_REQUEST, e.0)
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "ok": true, "name": "quotemap", "version": env!("CARGO_PKG_VERSION") }))
}

async fn catalog_handler() -> Json<serde_json::Value> {
    Json(json!({ "materials": catalog::MATERIALS }))
}

#[derive(Deserialize)]
struct ViewQuery {
    south: f64,
    west: f64,
    north: f64,
    east: f64,
}

#[derive(Serialize)]
struct StorePin {
    id: String,
    name: String,
    kind: world::StoreKind,
    kind_label: &'static str,
    lat: f64,
    lng: f64,
    delivers: bool,
}

/// Stores inside the visible map area, for free browsing.
async fn stores_in_view(Query(q): Query<ViewQuery>) -> ApiResult<serde_json::Value> {
    let bbox = BBox { south: q.south, west: q.west, north: q.north, east: q.east };
    if !bbox.is_valid() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "The map area is not valid.".into()));
    }
    if world::cell_count(bbox) > world::MAX_CELLS {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "Zoom in to browse stores in this area.".into(),
        ));
    }
    let mut stores: Vec<StorePin> = world::stores_in_bbox(bbox)
        .into_iter()
        .map(|s| StorePin {
            delivers: s.delivery.delivers,
            id: s.id,
            name: s.name,
            kind: s.kind,
            kind_label: s.kind_label,
            lat: s.lat,
            lng: s.lng,
        })
        .collect();
    let truncated = stores.len() > 600;
    stores.truncate(600);
    Ok(Json(json!({ "stores": stores, "truncated": truncated })))
}

fn default_radius() -> f64 {
    10.0
}

fn default_limit() -> usize {
    MAX_CANDIDATES
}

#[derive(Deserialize)]
struct NearQuery {
    lat: f64,
    lng: f64,
    #[serde(default = "default_radius")]
    radius_km: f64,
    #[serde(default = "default_limit")]
    limit: usize,
    road_factor: Option<f64>,
}

/// The nearest stores to a pinned site, with their full listings.
async fn stores_near(Query(q): Query<NearQuery>) -> ApiResult<serde_json::Value> {
    let site = LatLng::new(q.lat, q.lng);
    if !site.is_valid() {
        return Err(ApiError(StatusCode::BAD_REQUEST, "The site location is not valid.".into()));
    }
    let radius = if q.radius_km.is_finite() { q.radius_km.clamp(1.0, 40.0) } else { 10.0 };
    let factor = q.road_factor.filter(|f| f.is_finite()).unwrap_or(DEFAULT_ROAD_FACTOR).clamp(1.0, 2.5);
    let (stores, total) = world::stores_near(site, radius, factor, q.limit.clamp(1, 40));
    Ok(Json(json!({
        "stores": stores,
        "total_in_radius": total,
        "radius_km": radius,
        "road_factor": factor,
    })))
}

async fn quote_handler(Json(req): Json<QuoteRequest>) -> ApiResult<quote::QuoteResponse> {
    Ok(Json(quote::solve(&req)?))
}

// ---------------------------------------------------------------------------
// Static files (embedded in the binary; read from disk in debug builds)
// ---------------------------------------------------------------------------

async fn static_handler(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    match Assets::get(path) {
        Some(file) => {
            // Fonts and vendored libraries never change under the same name; our own
            // HTML, CSS and JS must be re-checked so an update is seen straight away.
            let immutable = path.starts_with("fonts/") || path.starts_with("vendor/");
            let cache = if cfg!(debug_assertions) || !immutable {
                "no-cache"
            } else {
                "public, max-age=604800"
            };
            (
                [
                    (header::CONTENT_TYPE, file.metadata.mimetype().to_string()),
                    (header::CACHE_CONTROL, cache.to_string()),
                ],
                file.data.into_owned(),
            )
                .into_response()
        }
        None => (StatusCode::NOT_FOUND, "Not found").into_response(),
    }
}

fn app() -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route("/api/catalog", get(catalog_handler))
        .route("/api/stores", get(stores_in_view))
        .route("/api/stores/near", get(stores_near))
        .route("/api/quote", post(quote_handler))
        .fallback(static_handler)
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    println!("\nShutting down.");
}

#[tokio::main]
async fn main() {
    let addr = std::env::var("QUOTEMAP_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".to_string());
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Could not listen on {addr}: {e}");
            eprintln!("Pick another address, for example: QUOTEMAP_ADDR=127.0.0.1:3000 cargo run --release");
            std::process::exit(1);
        }
    };
    println!("QuoteMap is running at http://{addr}  (Ctrl+C to stop)");
    axum::serve(listener, app())
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server error");
}
