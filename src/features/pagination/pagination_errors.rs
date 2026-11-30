use crate::errors::{AppError, FieldError};

use super::pagination_config::PAGINATION_CONFIG;

#[derive(Debug, thiserror::Error)]
pub enum PaginationError {
    #[error("invalid pagination parameters")]
    InvalidFields {
        invalid_page: bool,
        invalid_page_size: bool,
    },
}

impl From<PaginationError> for AppError {
    fn from(error: PaginationError) -> Self {
        match error {
            PaginationError::InvalidFields {
                invalid_page,
                invalid_page_size,
            } => {
                let mut fields = Vec::new();
                if invalid_page {
                    fields.push(FieldError::new("page", "must be at least 1"));
                }
                if invalid_page_size {
                    fields.push(FieldError::new(
                        "page_size",
                        format!(
                            "must be between {} and {}",
                            PAGINATION_CONFIG.min_page_size, PAGINATION_CONFIG.max_page_size,
                        ),
                    ));
                }
                Self::Validation(fields)
            }
        }
    }
}
