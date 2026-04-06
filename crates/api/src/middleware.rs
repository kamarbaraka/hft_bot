use axum::{http::{Request, HeaderValue}, response::Response};
use tower::{Layer, Service};
use uuid::Uuid;
use std::{task::{Context, Poll}, pin::Pin};
use tracing::info_span;
use std::time::Instant;
use axum::http::header::HeaderName;

#[derive(Clone)]
pub struct RequestIdLayer;

#[derive(Clone)]
pub struct RequestIdService<S> {
    inner: S,
}

impl RequestIdLayer {
    pub fn new() -> Self { Self }
}

impl<S> Layer<S> for RequestIdLayer {
    type Service = RequestIdService<S>;
    fn layer(&self, inner: S) -> Self::Service {
        RequestIdService { inner }
    }
}

impl<S, ReqBody> Service<Request<ReqBody>> for RequestIdService<S>
where
    S: Service<Request<ReqBody>, Response = Response> + Clone + Send + 'static,
    S::Future: Send + 'static,
    ReqBody: Send + 'static,
{
    type Response = Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>>;
    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }
    fn call(&mut self, mut req: Request<ReqBody>) -> Self::Future {
        let mut req_id = None;
        if let Some(v) = req.headers().get("X-Request-ID") {
            req_id = v.to_str().ok().map(|s| s.to_string());
        }
        let rid = req_id.unwrap_or_else(|| Uuid::new_v4().to_string());
        let _span = info_span!("req", request_id = rid.as_str(), method = %req.method(), uri = %req.uri());
        req.extensions_mut().insert(rid.clone());
        let mut svc = self.inner.clone();
        Box::pin(async move {
            let start = Instant::now();
            let mut res = svc.call(req).await?;
            res.headers_mut().insert(HeaderName::from_static("x-request-id"), HeaderValue::from_str(&rid).unwrap());
            let dur = start.elapsed();
            tracing::info!(request_id = rid.as_str(), latency_ms = dur.as_millis(), "api_request_done");
            Ok(res)
        })
    }
}
