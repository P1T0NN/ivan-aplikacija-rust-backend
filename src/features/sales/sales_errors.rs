use crate::{
    errors::{AppError, FieldError},
    features::{
        organizations::organizations_errors::OrganizationError,
        sales::sales_config::{MAX_SALE_FIELDS, MAX_SALES_PERIOD_IN_DAYS},
        teams::teams_errors::TeamError,
    },
};

#[derive(Debug, thiserror::Error)]
pub enum SaleError {
    /// No team was sent although the caller is in at least one team of the organization.
    #[error("pick the team this sale is for")]
    TeamRequired,
    /// The caller is not in the team (or it doesn't exist, they can't tell which).
    #[error("pick one of your teams in this organization")]
    InvalidTeam,
    #[error("the amount must be more than 0 and at most 100,000,000.00")]
    InvalidAmount,
    /// `to` is not after `from`.
    #[error("the end of the period must be after its start")]
    InvalidPeriod,
    /// `from` and `to` are more than MAX_SALES_PERIOD_IN_DAYS apart.
    #[error("the period can be at most {MAX_SALES_PERIOD_IN_DAYS} days")]
    PeriodTooLong,
    /// An earlier period to compare with was sent without its start.
    #[error("the previous period needs a start too")]
    PreviousFromRequired,
    /// An earlier period to compare with was sent without its end.
    #[error("the previous period needs an end too")]
    PreviousToRequired,
    /// `previousTo` is not after `previousFrom`.
    #[error("the end of the previous period must be after its start")]
    InvalidPreviousPeriod,
    /// `previousFrom` and `previousTo` are more than MAX_SALES_PERIOD_IN_DAYS apart.
    #[error("the previous period can be at most {MAX_SALES_PERIOD_IN_DAYS} days")]
    PreviousPeriodTooLong,
    /// There is no time zone with this name.
    #[error("unknown time zone")]
    InvalidTimeZone,
    /// One or more custom fields were filled in wrong: one FieldError per field, named "fields.<field id>".
    #[error("some fields are not filled in correctly")]
    InvalidFieldAnswers(Vec<FieldError>),
    /// No sale with this id in this organization.
    #[error("sale not found")]
    SaleNotFound,
    /// The sale counted for a month whose leaderboard prize was already given out, so it can't be deleted anymore.
    #[error("the prize for this month was already given out, so its sales can't be deleted")]
    MonthAwarded,
    /// No custom field with this id in this organization.
    #[error("sale field not found")]
    FieldNotFound,
    #[error("a field with this name already exists")]
    FieldNameTaken,
    #[error("use 1 to 40 characters")]
    InvalidFieldName,
    #[error("an organization can have at most {MAX_SALE_FIELDS} fields")]
    TooManyFields,
    /// The new order is not a list of exactly this organization's fields.
    #[error("the fields changed in the meantime, reload them and try again")]
    FieldsChanged,
    /// Errors of the organization checks (for example NotAMember from check_organization_membership).
    #[error(transparent)]
    Organization(#[from] OrganizationError),
    /// Errors of the team checks (for example NotFound from require_team_visible).
    #[error(transparent)]
    Team(#[from] TeamError),
    #[error(transparent)]
    Db(sqlx::Error),
}

/// Turns known constraint violations from the sales migrations into specific variants.
/// Every other database error stays Db (a 500).
impl From<sqlx::Error> for SaleError {
    fn from(error: sqlx::Error) -> Self {
        match error.as_database_error().and_then(|error| error.constraint()) {
            Some("saleAmountRange") => Self::InvalidAmount,
            Some("saleFieldNameKey") => Self::FieldNameTaken,
            Some("saleFieldNameLength") => Self::InvalidFieldName,
            // The team was deleted between the checks and the insert.
            Some("saleTeamIdFkey") => Self::InvalidTeam,
            // The organization or the caller's account was deleted between the checks and the insert.
            Some("saleOrganizationIdFkey") | Some("saleUserIdFkey") | Some("saleFieldOrganizationIdFkey") => {
                Self::Organization(OrganizationError::NotAMember)
            }
            Some(_) | None => Self::Db(error),
        }
    }
}

impl From<SaleError> for AppError {
    fn from(error: SaleError) -> Self {
        match error {
            // Field errors, so the app can show them under the input.
            SaleError::TeamRequired | SaleError::InvalidTeam => {
                Self::Validation(vec![FieldError::new("teamId", error.to_string())])
            }
            SaleError::InvalidAmount => Self::Validation(vec![FieldError::new("amount", error.to_string())]),
            SaleError::InvalidPeriod | SaleError::PeriodTooLong => {
                Self::Validation(vec![FieldError::new("to", error.to_string())])
            }
            SaleError::PreviousFromRequired => {
                Self::Validation(vec![FieldError::new("previousFrom", error.to_string())])
            }
            SaleError::PreviousToRequired
            | SaleError::InvalidPreviousPeriod
            | SaleError::PreviousPeriodTooLong => {
                Self::Validation(vec![FieldError::new("previousTo", error.to_string())])
            }
            SaleError::InvalidTimeZone => Self::Validation(vec![FieldError::new("timeZone", error.to_string())]),
            SaleError::InvalidFieldAnswers(errors) => Self::Validation(errors),
            SaleError::SaleNotFound => Self::NotFound("sale"),
            SaleError::FieldNotFound => Self::NotFound("sale field"),
            SaleError::InvalidFieldName => Self::Validation(vec![FieldError::new("name", error.to_string())]),
            SaleError::FieldNameTaken
            | SaleError::TooManyFields
            | SaleError::FieldsChanged
            | SaleError::MonthAwarded => {
                Self::Conflict(error.to_string())
            }
            // OrganizationError and TeamError already know their HTTP answers.
            SaleError::Organization(error) => error.into(),
            SaleError::Team(error) => error.into(),
            SaleError::Db(error) => Self::internal(error),
        }
    }
}
