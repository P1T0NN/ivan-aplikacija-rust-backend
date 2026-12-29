use crate::{
    errors::AppError,
    features::{
        jobs::jobs_errors::JobError, organizations::organizations_errors::OrganizationError,
        stripe::stripe_errors::StripeError,
    },
};

#[derive(Debug, thiserror::Error)]
pub enum SubscriptionError {
    /// SUBSCRIPTION_PAYMENTS_ENABLED is false, or a Stripe variable is missing in .env.
    #[error("payments are turned off")]
    PaymentsDisabled,
    /// "organization"."isFree" is true.
    #[error("this organization is free, it does not have to be paid for")]
    OrganizationIsFree,
    /// Paying again would charge the owner twice. If the last payment failed, they need to change the card instead.
    #[error("this organization already has a subscription")]
    AlreadySubscribed,
    /// Nobody ever started paying for this organization, so there is nothing to manage.
    #[error("this organization has no subscription")]
    NoSubscription,
    /// Stripe can't be reached or refused our request, or a webhook doesn't come from Stripe.
    #[error(transparent)]
    Stripe(#[from] StripeError),
    /// The job for a Stripe event could not be saved.
    #[error(transparent)]
    Job(#[from] JobError),
    /// Errors of the organization checks (for example NotAMember from check_organization_membership).
    #[error(transparent)]
    Organization(#[from] OrganizationError),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

impl From<SubscriptionError> for AppError {
    fn from(error: SubscriptionError) -> Self {
        match error {
            SubscriptionError::PaymentsDisabled => Self::ServiceUnavailable("payments are turned off"),
            error @ (SubscriptionError::OrganizationIsFree | SubscriptionError::AlreadySubscribed) => {
                Self::Conflict(error.to_string())
            }
            SubscriptionError::NoSubscription => Self::NotFound("subscription"),
            // These errors already know their HTTP answers.
            SubscriptionError::Job(error) => error.into(),
            SubscriptionError::Stripe(error) => error.into(),
            SubscriptionError::Organization(error) => error.into(),
            SubscriptionError::Db(error) => Self::internal(error),
        }
    }
}
