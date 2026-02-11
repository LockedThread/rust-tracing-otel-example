use opentelemetry::global;
use opentelemetry::trace::TracerProvider;
use opentelemetry::KeyValue;
use opentelemetry_appender_tracing::layer::OpenTelemetryTracingBridge;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::trace::SdkTracerProvider;
use opentelemetry_sdk::Resource;
use tracing::{error, info, span, Event, Level, Subscriber};
use tracing_opentelemetry::{layer as otel_tracing_layer, OpenTelemetrySpanExt};
use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;
use tracing_subscriber::{layer::SubscriberExt, Registry};
fn init_otel_resource() -> Resource {
    // Minimal OTEL resource so logs and traces share a common service identity
    Resource::builder()
        .with_attributes(vec![KeyValue::new("service.name", "logfmt-example")])
        .build()
}

fn init_logs(resource: Resource) -> SdkLoggerProvider {
    //let stdout_exporter = opentelemetry_stdout::LogExporter::default();

    SdkLoggerProvider::builder()
        //.with_simple_exporter(stdout_exporter)
        .with_resource(resource)
        .build()
}

fn init_traces(resource: Resource) -> SdkTracerProvider {
    // Standard W3C trace-context propagator
    global::set_text_map_propagator(opentelemetry_sdk::propagation::TraceContextPropagator::new());

    //let stdout_exporter = opentelemetry_stdout::SpanExporter::default();

    SdkTracerProvider::builder()
        //.with_simple_exporter(stdout_exporter)
        .with_resource(resource)
        .build()
}

fn init_tracing() {
    let resource = init_otel_resource();

    // Set up OTEL logs and traces
    let log_provider = init_logs(resource.clone());
    let tracer_provider = init_traces(resource);

    //global::set_logger_provider(log_provider.clone());
    global::set_tracer_provider(tracer_provider.clone());

    // Bridge tracing events into OTEL logs, preserving span/trace context
    let otel_log_layer =
        OpenTelemetryTracingBridge::new(&log_provider).with_filter(LevelFilter::INFO);

    // Export spans via OTEL from tracing spans
    let tracer = tracer_provider.tracer("logfmt-example");
    let otel_trace_layer = otel_tracing_layer().with_tracer(tracer);

    // Combine: logfmt formatting + OTEL log/trace export
    let subscriber = Registry::default()
        .with(otel_trace_layer)
        .with(otel_log_layer)
        .with(tracing_logfmt::layer());

    tracing::subscriber::set_global_default(subscriber)
        .expect("Global tracing subscriber has already been set");
}

fn main() {
    init_tracing();

    info!(
        event = "startup",
        msg = "application starting",
        version = env!("CARGO_PKG_VERSION")
    );

    let request_span = span!(
        Level::INFO,
        "http_request",
        method = "GET",
        path = "/health",
        request_id = 42
    );
    let _enter = request_span.enter();

    info!(status = 200, msg = "request completed");
    error!(error_code = 1234, msg = "something went wrong");

    // When you run this, you'll see logfmt-style output similar to:
    // level=INFO msg="application starting" event=startup version=0.1.0
    // level=INFO span=http_request method=GET path=/health request_id=42 msg="request completed" status=200
    // level=ERROR span=http_request error_code=1234 msg="something went wrong"
}
