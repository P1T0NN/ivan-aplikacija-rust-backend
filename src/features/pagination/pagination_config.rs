use crate::features::pagination::pagination_types::PaginationConfig;

pub const PAGINATION_CONFIG: PaginationConfig = PaginationConfig {
    max_page_size: 15,
    min_page_size: 1,
    cursor_count_limit: 100
};