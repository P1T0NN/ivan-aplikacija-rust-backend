use crate::features::sales::{
    sales_config::MAX_SALE_FIELD_ANSWER_LENGTH,
    sales_types::{SaleField, SaleFieldType},
};

// Checks what the seller typed into one custom field. Spaces around it are cut off.
// Ok(Some(answer)) if it can be saved, Ok(None) if an optional field was left blank (nothing is saved),
// Err(message) if a required field is blank, or the answer is too long or doesn't match the field's type.
pub fn check_sale_field_answer(field: &SaleField, typed: &str) -> Result<Option<String>, String> {
    let answer = typed.trim();

    if answer.is_empty() {
        return match field.is_optional {
            true => Ok(None),
            false => Err("this field is required".to_string()),
        };
    }

    if answer.chars().count() > MAX_SALE_FIELD_ANSWER_LENGTH {
        return Err(format!("use at most {MAX_SALE_FIELD_ANSWER_LENGTH} characters"));
    }

    match field.field_type {
        SaleFieldType::Number if !answer.chars().all(|character| character.is_ascii_digit()) => {
            Err("use only digits".to_string())
        }
        SaleFieldType::Text if answer.chars().any(|character| character.is_ascii_digit()) => {
            Err("don't use digits".to_string())
        }
        SaleFieldType::Number | SaleFieldType::Text | SaleFieldType::Any => Ok(Some(answer.to_string())),
    }
}
