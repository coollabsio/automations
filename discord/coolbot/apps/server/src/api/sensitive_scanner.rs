use std::{collections::BTreeMap, sync::Arc};

use axum::{Json, extract::State, response::IntoResponse};
use serde_json::{Value, json};

use crate::{
    bot::{State as BotState, sensitive},
    database::sensitive_detections,
};

pub async fn snapshot(State(state): State<Arc<BotState>>) -> Result<Json<Value>, ApiError> {
    let detections = sensitive_detections::list(&state.database).await?;
    let queue = sensitive::snapshot();
    let mut category_counts = BTreeMap::<String, usize>::new();
    let mut daily = BTreeMap::<i64, usize>::new();
    let mut dm_failures = 0;
    let items = detections.iter().map(|detection| {
        let categories = serde_json::from_str::<Vec<String>>(&detection.categories_json).unwrap_or_default();
        let sources = serde_json::from_str::<Vec<String>>(&detection.sources_json).unwrap_or_default();
        for category in &categories { *category_counts.entry(category.clone()).or_default() += 1; }
        *daily.entry(detection.detected_at / 86_400 * 86_400).or_default() += 1;
        if !detection.dm_delivered { dm_failures += 1; }
        json!({ "messageId": detection.message_id.to_string(), "channelId": detection.channel_id.to_string(), "userId": detection.user_id.to_string(), "user": detection.user_name, "avatarUrl": detection.avatar_url, "categories": categories, "sources": sources, "dmDelivered": detection.dm_delivered, "messageUrl": detection.message_url, "detectedAt": detection.detected_at, "updatedAt": detection.updated_at })
    }).collect::<Vec<_>>();
    Ok(Json(json!({
        "summary": { "enabled": state.config.sensitive_scanner.enabled, "flagged": detections.len(), "dmFailures": dm_failures, "processed": queue.processed, "queued": queue.queued, "processing": queue.processing, "dropped": queue.dropped },
        "categories": category_counts.into_iter().map(|(category, count)| json!({ "category": category, "count": count })).collect::<Vec<_>>(),
        "history": daily.into_iter().map(|(timestamp, count)| json!({ "timestamp": timestamp * 1000, "value": count })).collect::<Vec<_>>(),
        "items": items,
        "configuration": { "enabled": state.config.sensitive_scanner.enabled, "detections": state.config.sensitive_scanner.detections, "categoryIds": state.config.sensitive_scanner.category_ids()?.into_iter().map(|id| id.to_string()).collect::<Vec<_>>(), "ocrWorkers": state.config.sensitive_scanner.ocr_workers, "queueCapacity": state.config.sensitive_scanner.queue_capacity, "maxAttachments": state.config.sensitive_scanner.max_attachments_per_message, "maxImageBytes": state.config.sensitive_scanner.max_image_bytes, "maxTextFileBytes": state.config.sensitive_scanner.max_text_file_bytes, "maxImagePixels": state.config.sensitive_scanner.max_image_pixels }
    })))
}

pub struct ApiError(anyhow::Error);
impl<E: Into<anyhow::Error>> From<E> for ApiError {
    fn from(error: E) -> Self {
        Self(error.into())
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            axum::http::StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": self.0.to_string() })),
        )
            .into_response()
    }
}
