use axum::{
    Extension, Router, middleware,
    routing::{get, post},
};
use rust_starting_template::features::{
    auth::{auth_middleware::require_rust_api_secret, auth_types::JwksCache},
    health::readiness::readiness,
    leaderboards::leaderboards_routes::leaderboards_routes,
    organizations::organizations_routes::organizations_routes,
    resend::{handlers::send_sign_in_code_email_endpoint::send_sign_in_code_email_endpoint, resend::resend_init},
    uploads::{r2_storage::R2Storage, upload_routes::upload_routes},
    sales::sales_routes::sales_routes,
    stripe::stripe_client::StripeClient,
    subscriptions::subscriptions_routes::subscriptions_routes,
    teams::teams_routes::teams_routes,
    user::{handlers::fetch_users_endpoint::fetch_users_endpoint, user_routes::user_routes},
};

use rust_starting_template::{
    crons::spawn_crons, database, env_config::EnvConfig, features::{
        affiliates::handlers::create_affiliate_endpoint::create_affiliate_endpoint, auth::auth_middleware::{require_admin, require_authenticated}, background_queue::{background_queue_types::{BackgroundQueue, BackgroundTask}, utils::run_background_queue_worker::run_background_queue_worker}, jobs::{handlers::test_job_mutation_endpoint::test_job_mutation_endpoint, jobs_types::JobQueue, utils::run_worker::run_worker}, posthog::initialize_posthog::initialize_posthog, ratelimit::ratelimit_types::RateLimitCache,
    }, state::AppState, tasks::spawn_tasks,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Missing file is fine (e.g. production sets real env vars).
    dotenvy::dotenv().ok();
    let config = EnvConfig::from_env()?;

    // NOTE FOR ME: Without "?" at await, I would need to write whole:
    // {
    //      Ok(()) => {}
    //      Err(error) => return Err(error)
    // }
    // "?" does the same as above, just no need to write it like that.
    initialize_posthog(
        config.public_posthog_project_api_key,
        config.public_posthog_host,
    )
    .await?;

    let db = database::pool::connect(&config.database_url).await?;
    // Create an empty shared cache. Default builds the HashMap, Mutex, and Arc. 
    // RateLimitCache::default() is the short version of Arc::new(Mutex::new(HashMap::new())).
    let ratelimit_cache = RateLimitCache::default();

    let resend = resend_init(&config.resend_api_key);

    let stripe = config.stripe.map(StripeClient::new);

    let jobs = JobQueue::new(db.clone());
    tokio::spawn(run_worker(jobs.clone(), resend.clone(), config.resend_from_email.clone(), stripe.clone()));

    // NOTE FOR ME: 64 here is the maximum number of tasks that can wait in the channel at once. Worker still runs
    // one task at a time
    let (sender, receiver) = tokio::sync::mpsc::channel::<BackgroundTask>(64);
    let background_queue = BackgroundQueue::new(sender);
    let background_queue_worker = tokio::spawn(run_background_queue_worker(receiver));

    // Tasks spawned periodically, mostly for cleaning up things
    spawn_tasks(&ratelimit_cache);
    spawn_crons(&db);

    let state = AppState {
        db,
        jwks: JwksCache::new(config.better_auth_url),
        ratelimit_cache,
        background_queue,
        jobs: jobs.clone(),
        r2: config.r2.map(R2Storage::new),
        resend,
        resend_from_email: config.resend_from_email,
        stripe,
        rust_api_secret: config.rust_api_secret,
    };

    // Server-to-server routes: only callers with RUST_API_SECRET (the Better Auth server) get through.
    let internal_routes = Router::new()
        .route("/internal/emails/sign-in-code", post(send_sign_in_code_email_endpoint))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_rust_api_secret));

    // The last layer wraps the earlier one, so authentication runs before the admin check.
    let admin_routes = Router::new()
        .route("/admin/users", post(fetch_users_endpoint))
        .route("/affiliates", post(create_affiliate_endpoint))
        .route("/jobs/test", post(test_job_mutation_endpoint).layer(Extension(jobs)))
        .route_layer(middleware::from_fn(require_admin))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_authenticated));

    let app = Router::new()
        .route("/", get(|| async { "Hello, world!" }))
        .route("/readyz", get(readiness))
        .merge(admin_routes)
        .merge(internal_routes)
        .merge(upload_routes(&state))
        .merge(organizations_routes(&state))
        .merge(teams_routes(&state))
        .merge(sales_routes(&state))
        .merge(leaderboards_routes(&state))
        .merge(subscriptions_routes(&state))
        .merge(user_routes(&state))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    
    #[cfg(unix)]
    let terminate = {
        use tokio::signal::unix::{SignalKind, signal};

        let mut terminate = signal(SignalKind::terminate())?;
        async move { terminate.recv().await }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    println!("listening on http://localhost:{}", config.port);
    // `with_connect_info` makes the client's address available to handlers via `ConnectInfo<SocketAddr>`.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        tokio::select! {
            result = tokio::signal::ctrl_c() => {
                if let Err(error) = result {
                    eprintln!("Failed to listen for Ctrl+C: {error}");
                }
            }
            _ = terminate => {}
        }
    })
    .await?;

    // The server has released its queue senders, so the worker can drain and exit.
    background_queue_worker.await?;
    
    Ok(())
}
