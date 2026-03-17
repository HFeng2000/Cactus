use tracing_subscriber::{fmt, EnvFilter, layer::SubscriberExt};
use tracing::subscriber::set_global_default;
use std::io::stderr;

pub fn init_logging() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let fmt_layer = fmt::layer()
        .with_writer(stderr)
        .with_timer(fmt::time::LocalTime::rfc_3339())
        .with_level(true)
        .with_target(true)
        .with_thread_ids(true)
        .with_thread_names(true)
        .with_file(true)
        .with_line_number(true);

    let subscriber = tracing_subscriber::registry()
        .with(env_filter)
        .with(fmt_layer);

    set_global_default(subscriber)?;
    Ok(())
}
