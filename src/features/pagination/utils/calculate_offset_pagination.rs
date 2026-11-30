use crate::{
    errors::AppResult,
    features::pagination::{
        pagination_config::PAGINATION_CONFIG, pagination_errors::PaginationError,
    },
};

/// Returns the SQL limit and offset for a one-based page number.
pub fn calculate_offset_pagination(
    page: i32, 
    page_size: i32
) -> AppResult<(i64, i64)> {
    let invalid_page = page < 1;
    
    let page_sizes = i32::from(PAGINATION_CONFIG.min_page_size)..=PAGINATION_CONFIG.max_page_size;
    
    let invalid_page_size = !page_sizes.contains(&page_size);
    if invalid_page || invalid_page_size {
        return Err(PaginationError::InvalidFields {
            invalid_page,
            invalid_page_size,
        }
        .into());
    }

    let limit = i64::from(page_size);
    let offset = (i64::from(page) - 1) * limit;

    Ok((limit, offset))
}

