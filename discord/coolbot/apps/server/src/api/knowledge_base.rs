use std::sync::Arc;

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{bot::State as BotState, database::documentation};

#[derive(Deserialize)]
#[serde(default)]
pub struct Parameters {
    query: String,
    product: String,
    status: String,
    page: u32,
    page_size: u32,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            query: String::new(),
            product: "all".into(),
            status: "all".into(),
            page: 1,
            page_size: 10,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page<T> {
    items: Vec<T>,
    page: u32,
    page_size: u32,
    total: i64,
}
#[derive(Serialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    product: String,
    name: String,
    link: String,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    id: String,
    product: String,
    status: String,
    entry_count: i64,
    triggered_by: String,
    detail: Option<String>,
    synced_at: i64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Configuration {
    product: String,
    index_url: String,
    sync_minutes: u64,
    entry_count: i64,
    last_synced_at: Option<i64>,
}

pub async fn entries(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<Page<Entry>>, (StatusCode, String)> {
    let (page, page_size, offset) = paging(&parameters);
    let pattern = format!("%{}%", parameters.query.trim());
    let items = sqlx::query_as::<_, Entry>("SELECT product, name, link FROM documentation_entries WHERE (? = 'all' OR product = ?) AND (? = '%%' OR name LIKE ? OR link LIKE ?) ORDER BY name LIMIT ? OFFSET ?")
        .bind(&parameters.product).bind(&parameters.product).bind(&pattern).bind(&pattern).bind(&pattern).bind(page_size as i64).bind(offset).fetch_all(&state.database).await.map_err(internal_error)?;
    let total = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM documentation_entries WHERE (? = 'all' OR product = ?) AND (? = '%%' OR name LIKE ? OR link LIKE ?)")
        .bind(&parameters.product).bind(&parameters.product).bind(&pattern).bind(&pattern).bind(&pattern).fetch_one(&state.database).await.map_err(internal_error)?;
    Ok(Json(Page {
        items,
        page,
        page_size,
        total,
    }))
}

pub async fn history(
    State(state): State<Arc<BotState>>,
    Query(parameters): Query<Parameters>,
) -> Result<Json<Page<History>>, (StatusCode, String)> {
    let (page, page_size, offset) = paging(&parameters);
    let status = match parameters.status.as_str() {
        "updated" | "unchanged" | "failed" => parameters.status.as_str(),
        _ => "all",
    };
    let (items, total) = documentation::history(
        &state.database,
        &parameters.query,
        status,
        page_size as i64,
        offset,
    )
    .await
    .map_err(internal_error)?;
    Ok(Json(Page {
        items: items
            .into_iter()
            .map(|item| History {
                id: item.id.to_string(),
                product: item.product,
                status: item.status,
                entry_count: item.entry_count,
                triggered_by: item.triggered_by,
                detail: item.detail,
                synced_at: item.synced_at,
            })
            .collect(),
        page,
        page_size,
        total,
    }))
}

pub async fn configuration(
    State(state): State<Arc<BotState>>,
) -> Result<Json<Vec<Configuration>>, (StatusCode, String)> {
    let mut items = Vec::new();
    for (product, config) in &state.config.products {
        let Some(docs) = &config.documentation else {
            continue;
        };
        let entry_count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM documentation_entries WHERE product = ?",
        )
        .bind(product)
        .fetch_one(&state.database)
        .await
        .map_err(internal_error)?;
        let last_synced_at = sqlx::query_scalar::<_, i64>(
            "SELECT synced_at FROM documentation_sync WHERE product = ?",
        )
        .bind(product)
        .fetch_optional(&state.database)
        .await
        .map_err(internal_error)?;
        items.push(Configuration {
            product: product.clone(),
            index_url: docs.index_url.clone(),
            sync_minutes: docs.sync_minutes,
            entry_count,
            last_synced_at,
        });
    }
    Ok(Json(items))
}

pub async fn sync(
    State(state): State<Arc<BotState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let products: Vec<String> = state
        .config
        .products
        .iter()
        .filter(|(_, product)| product.documentation.is_some())
        .map(|(name, _)| name.clone())
        .collect();
    for product in &products {
        state
            .sync_documentation(product, "Dashboard")
            .await
            .map_err(internal_error)?;
    }
    Ok(Json(
        serde_json::json!({ "message": "Documentation synchronized.", "products": products.len() }),
    ))
}

fn paging(parameters: &Parameters) -> (u32, u32, i64) {
    let page = parameters.page.max(1);
    let page_size = parameters.page_size.clamp(5, 20);
    (page, page_size, ((page - 1) * page_size) as i64)
}
fn internal_error(error: impl std::fmt::Display) -> (StatusCode, String) {
    (StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
}
