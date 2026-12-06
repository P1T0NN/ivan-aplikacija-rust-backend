use crate::errors::{AppError, FieldError};

impl From<garde::Report> for AppError {
    fn from(report: garde::Report) -> Self {
        Self::Validation(
            report
                .iter()
                .map(|(path, error)| FieldError::new(path.to_string(), error.message()))
                .collect(),
        )
    }
}
