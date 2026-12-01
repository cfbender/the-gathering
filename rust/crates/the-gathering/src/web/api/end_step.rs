//! End Step HTTP API handlers: member recap reads, share-card PNG rendering, and
//! administrator generation/expiry controls.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::Value;

use crate::end_step::{self, GenerateInput, UpdateInput};
use crate::error::{ApiError, ApiResult};
use crate::games::summary_image::RenderError;
use crate::state::AppState;
use crate::web::auth::AuthUser;
use crate::web::extract::{JsonBody, PathParam, QueryParams};

use super::data;

/// Optional query filter for viewing a specific player's End Step recap inside the active
/// playgroup.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct RecapQuery {
    /// Player id within the active playgroup.
    pub player_id: Option<i64>,
}

/// `GET /api/end-step/status`: lightweight check for whether the active playgroup has an
/// unexpired End Step recap.
pub async fn status(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> ApiResult<Json<Value>> {
    let Ok(playgroup_id) = user.playgroup() else {
        return Ok(data(end_step::to_json(&end_step::RecapStatus::inactive())?));
    };
    let summary = end_step::active_status(&state.pool, playgroup_id, user.id).await?;
    Ok(data(end_step::to_json(&summary)?))
}

/// `GET /api/end-step`: the active End Step recap for the user's active playgroup.
/// Returns 404 when no recap is active or once `expires_at` has passed.
pub async fn show(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    QueryParams(query): QueryParams<RecapQuery>,
) -> ApiResult<Json<Value>> {
    let playgroup_id = user.playgroup()?;
    let payload = end_step::active_recap(&state.pool, playgroup_id, user.id, query.player_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(data(end_step::to_json(&payload)?))
}

/// `GET /api/end-step/card`: renders the shareable PNG summary card for the active End Step
/// recap. Returns 404 when expired or unavailable.
pub async fn card(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    QueryParams(query): QueryParams<RecapQuery>,
) -> ApiResult<Response> {
    let playgroup_id = user.playgroup()?;
    let png =
        match end_step::render_share_card(&state, playgroup_id, user.id, query.player_id).await {
            Ok(Some(png)) => png,
            Ok(None) => return Err(ApiError::NotFound),
            Err(RenderError::RateLimited) => return Err(ApiError::TooManyRequests(60)),
            Err(RenderError::Database(error)) => return Err(error.into()),
            Err(error) => {
                tracing::warn!("end step share card render failed: {error}");
                return Err(ApiError::BadGateway);
            }
        };
    let mut response = (StatusCode::OK, png).into_response();
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("image/png"));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("inline; filename=\"end-step.png\""),
    );
    Ok(response)
}

/// `GET /api/admin/end-step`: lists all generated End Step snapshots (active and expired).
pub async fn admin_index(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    let rows = end_step::list_admin(&state.pool).await?;
    Ok(data(end_step::to_json(&rows)?))
}

/// `POST /api/admin/end-step`: runs the End Step snapshot job for a year.
pub async fn admin_create(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    JsonBody(input): JsonBody<GenerateInput>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let outcome = end_step::generate(&state.pool, user.id, &input).await?;
    Ok((StatusCode::CREATED, data(end_step::to_json(&outcome)?)))
}

/// `PATCH /api/admin/end-step/:id`: extends or immediately expires an End Step snapshot.
pub async fn admin_update(
    State(state): State<AppState>,
    PathParam(id): PathParam<i64>,
    JsonBody(input): JsonBody<UpdateInput>,
) -> ApiResult<Json<Value>> {
    let row = end_step::update_expiry(&state.pool, id, &input).await?;
    Ok(data(end_step::to_json(&row)?))
}

/// `DELETE /api/admin/end-step/:id`: deletes an End Step snapshot.
pub async fn admin_delete(
    State(state): State<AppState>,
    PathParam(id): PathParam<i64>,
) -> ApiResult<StatusCode> {
    end_step::delete(&state.pool, id).await?;
    Ok(StatusCode::NO_CONTENT)
}
