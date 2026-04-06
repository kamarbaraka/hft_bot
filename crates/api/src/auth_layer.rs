use axum::{http::{Request, StatusCode}, response::Response};
use tower::{Layer, Service};
use std::{task::{Context, Poll}, pin::Pin};
use jsonwebtoken::{DecodingKey, Validation, decode, Algorithm};
use crate::auth::{JwtState, Claims, TokenIdentity};

#[derive(Clone)]
pub struct AuthLayer {
    jwt: JwtState,
}

#[derive(Clone)]
pub struct AuthService<S> {
    inner: S,
    jwt: JwtState,
}

impl AuthLayer {
    pub fn new(jwt: JwtState) -> Self { Self { jwt } }
}

impl<S> Layer<S> for AuthLayer {
    type Service = AuthService<S>;
    fn layer(&self, inner: S) -> Self::Service {
        AuthService { inner, jwt: self.jwt.clone() }
    }
}

impl<S, ReqBody> Service<Request<ReqBody>> for AuthService<S>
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
        let jwt = self.jwt.clone();
        let mut svc = self.inner.clone();
        Box::pin(async move {
            let header_val = req.headers().get(axum::http::header::AUTHORIZATION).and_then(|v| v.to_str().ok());
            if let Some(h) = header_val {
                if h.starts_with("Bearer ") {
                    let token = &h[7..];
                    if let Ok(data) = decode::<Claims>(token, &DecodingKey::from_secret(jwt.secret.as_bytes()), &Validation::new(Algorithm::HS256)) {
                        let sub = data.claims.sub.clone();
                        let jti = data.claims.jti.clone();
                        req.extensions_mut().insert(sub.clone());
                        req.extensions_mut().insert(TokenIdentity{ sub, jti });
                        return svc.call(req).await;
                    }
                }
            }
            Ok(Response::builder().status(StatusCode::UNAUTHORIZED).body(axum::body::Body::empty()).unwrap())
        })
    }
}
