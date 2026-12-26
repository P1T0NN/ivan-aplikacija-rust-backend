use crate::{
    errors::{AppError, FieldError},
    utils::snake_to_camel_case::snake_to_camel_case,
};

// garde names each failing field by its Rust name ("page_size"), but the client sends and reads JSON in
// camelCase ("pageSize"), so the field name is converted before it goes into the response.
impl From<garde::Report> for AppError {
    fn from(report: garde::Report) -> Self {
        Self::Validation(
            report
                .iter()
                .map(|(path, error)| FieldError::new(snake_to_camel_case(&path.to_string()), error.message()))
                .collect(),
        )
    }
}
