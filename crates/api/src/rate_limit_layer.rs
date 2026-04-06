use axum::{http::{Request, StatusCode}, response::Response};
use tower::{Layer, Service};
use std::{task::{Context, Poll}, pin::Pin};
use crate::rate_limit::RateLimiter;

#[derive(Clone)]
pub struct RateLimitLayer {
    limiter: RateLimiter,
}

#[derive(Clone)]
pub struct RateLimitService<S> {
    inner: S,
    limiter: RateLimiter,
}

impl RateLimitLayer {
    pub fn new(limiter: RateLimiter) -> Self { Self { limiter } }
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitService<S>;
    fn layer(&self, inner: S) -> Self::Service {
        RateLimitService { inner, limiter: self.limiter.clone() }
    }
}

impl<S, ReqBody> Service<Request<ReqBody>> for RateLimitService<S>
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
    fn call(&mut self, req: Request<ReqBody>) -> Self::Future {
        let user = req.extensions().get::<String>().cloned().unwrap_or_default();
        let limiter = self.limiter.clone();
        let mut svc = self.inner.clone();
        Box::pin(async move {
            if let Err(code) = limiter.check(&user) {
                return Ok(Response::builder().status(code).body(axum::body::Body::empty()).unwrap());
            }
            svc.call(req).await
        })
    }
}
