//! run with `$ cargo run --example basic

// Nearly identical to https://github.com/open-telemetry/opentelemetry-rust/blob/main/opentelemetry-appender-tracing/examples/basic.rs

use opentelemetry::global;
use opentelemetry_appender_tracing::layer;
use opentelemetry_sdk::{logs::SdkLoggerProvider, trace::SdkTracerProvider, Resource};
use tracing::{error, span, Level};
use tracing_opentelemetry::layer as otel_tracing_layer;
use tracing_subscriber::{prelude::*, EnvFilter};
use opentelemetry::trace::TracerProvider;
fn main() {
    // Set up the resource that will be shared between logs and traces
    let resource = Resource::builder()
        .with_service_name("opentelemetry-appender-tracing-example")
        .build();

    // Set up the logger provider for OpenTelemetry logs
    let exporter = opentelemetry_stdout::LogExporter::default();
    let log_provider: SdkLoggerProvider = SdkLoggerProvider::builder()
        .with_resource(resource.clone())
        .with_simple_exporter(exporter)
        .build();

    // Set up the tracer provider for OpenTelemetry traces
    // This is required to generate trace IDs
    global::set_text_map_propagator(opentelemetry_sdk::propagation::TraceContextPropagator::new());
    let tracer_provider = SdkTracerProvider::builder()
        .with_resource(resource)
        .build();
    global::set_tracer_provider(tracer_provider.clone());

    // To prevent a telemetry-induced-telemetry loop, OpenTelemetry's own internal
    // logging is properly suppressed. However, logs emitted by external components
    // (such as reqwest, tonic, etc.) are not suppressed as they do not propagate
    // OpenTelemetry context. Until this issue is addressed
    // (https://github.com/open-telemetry/opentelemetry-rust/issues/2877),
    // filtering like this is the best way to suppress such logs.
    //
    // The filter levels are set as follows:
    // - Allow `info` level and above by default.
    // - Completely restrict logs from `hyper`, `tonic`, `h2`, and `reqwest`.
    //
    // Note: This filtering will also drop logs from these components even when
    // they are used outside of the OTLP Exporter.
    let filter_otel = EnvFilter::new("info")
        .add_directive("hyper=off".parse().unwrap())
        .add_directive("opentelemetry=off".parse().unwrap())
        .add_directive("tonic=off".parse().unwrap())
        .add_directive("h2=off".parse().unwrap())
        .add_directive("reqwest=off".parse().unwrap());
    let otel_log_layer = layer::OpenTelemetryTracingBridge::new(&log_provider).with_filter(filter_otel);

    // Add the OpenTelemetry tracing layer to capture spans and generate trace IDs
    let tracer = tracer_provider.tracer("opentelemetry-appender-tracing-example");
    let otel_trace_layer = otel_tracing_layer().with_tracer(tracer);

    // Create a new tracing::Fmt layer to print the logs to stdout. It has a
    // default filter of `info` level and above, and `debug` and above for logs
    // from OpenTelemetry crates. The filter levels can be customized as needed.
    // The fmt layer will automatically include trace IDs when there's an active span.
    let filter_fmt = EnvFilter::new("info").add_directive("opentelemetry=debug".parse().unwrap());
    let fmt_layer = tracing_subscriber::fmt::layer()
        .with_thread_names(true)
        .with_filter(filter_fmt);

    tracing_subscriber::registry()
        .with(otel_trace_layer)
        .with(otel_log_layer)
        .with(fmt_layer)
        .init();

    // Create a span so that trace IDs are generated and included in the log output
    let app_span = span!(Level::INFO, "app", operation = "example");
    let _enter = app_span.enter();

    error!(name: "my-event-name", target: "my-system", event_id = 20, user_name = "otel", user_email = "otel@opentelemetry.io", message = "This is an example message");
    
    let _ = log_provider.shutdown();
    let _ = tracer_provider.shutdown();
}