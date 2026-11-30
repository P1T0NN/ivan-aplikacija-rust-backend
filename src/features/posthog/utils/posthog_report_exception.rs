use posthog::CaptureExceptionOptions;
use serde_json::Value;

pub(crate) fn posthog_report_exception(
    message: &'static str,
    properties: impl IntoIterator<Item = (&'static str, Value)>,
) {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return;
    };

    let mut options = CaptureExceptionOptions::new();
    for (key, value) in properties {
        options = match options.property(key, value) {
            Ok(options) => options,
            Err(error) => {
                eprintln!("Failed to add PostHog exception property: {error}");
                return;
            }
        };
    }

    // Keep raw application error messages in local logs. They may contain private data.
    runtime.spawn(async move {
        let error = std::io::Error::other(message);
        match posthog::capture_exception_with(&error, options).await {
            Ok(()) | Err(posthog::Error::NotInitialized) => {}
            Err(error) => eprintln!("Failed to report exception to PostHog: {error}"),
        }
    });
}
