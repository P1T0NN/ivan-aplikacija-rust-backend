use axum::{Json, extract::State};

use crate::{
    errors::AppResult,
    features::{
        pagination::{
            pagination_config::PAGINATION_CONFIG,
            utils::{
                calculate_next_offset_page::calculate_next_offset_page,
                calculate_offset_pagination::calculate_offset_pagination,
            },
        },
        user::{
            queries::fetch_users::fetch_users,
            user_types::{FetchUsersRequest, FetchUsersResponse},
        },
        validation::validation_types::ValidatedJson,
    },
    state::AppState,
};

pub async fn fetch_users_endpoint(
    State(state): State<AppState>,
    ValidatedJson(payload): ValidatedJson<FetchUsersRequest>,
) -> AppResult<Json<FetchUsersResponse>> {
    let page_size = PAGINATION_CONFIG.max_page_size;
    
    let (limit, offset) = match calculate_offset_pagination(payload.page, page_size) {
        Ok((limit, offset)) => (limit, offset),
        Err(error) => return Err(error.into()),
    };

    match fetch_users(&state.db, limit, offset).await {
        Ok((users, total)) => Ok(Json(FetchUsersResponse {
            users,
            total,
            page_size: limit,
            // The next page depends on the total returned by the database query.
            next_page: calculate_next_offset_page(payload.page, page_size, total),
        })),
        // NOTE FOR ME: No compiler error at Err(error) like this because AppResult holds the error,
        // even tho we defined it like AppResult<Json<FetchUsersResponse>> . So this is valid
        Err(error) => return Err(error.into()),
    }
}
