use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{body::Body, extract::Request, response::Response};
use tokio::sync::RwLock;
use tower::Layer;

use crate::config::Config;

type RateLimitStore = Arc<RwLock<HashMap<String, RateLimitEntry>>>;

struct RateLimitEntry {
    count: u32,
    window_start: Instant,
}

pub fn rate_limit_layer(config: &Config) -> RateLimitLayer {
    RateLimitLayer {
        store: Arc::new(RwLock::new(HashMap::new())),
        write_limit: config.rate_limit_write_per_minute,
        read_limit: config.rate_limit_read_per_minute,
    }
}

#[derive(Clone)]
pub struct RateLimitLayer {
    store: RateLimitStore,
    write_limit: u32,
    read_limit: u32,
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitMiddleware {
            inner,
            store: self.store.clone(),
            write_limit: self.write_limit,
            read_limit: self.read_limit,
        }
    }
}

#[derive(Clone)]
pub struct RateLimitMiddleware<S> {
    inner: S,
    #[allow(dead_code)]
    store: RateLimitStore,
    #[allow(dead_code)]
    write_limit: u32,
    #[allow(dead_code)]
    read_limit: u32,
}

impl<S> tower::Service<Request<Body>> for RateLimitMiddleware<S>
where
    S: tower::Service<Request<Body>, Response = Response> + Clone + Send + 'static,
    S::Future: Send,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = std::pin::Pin<
        Box<dyn std::future::Future<Output = Result<Self::Response, Self::Error>> + Send>,
    >;

    fn poll_ready(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let inner = self.inner.clone();
        Box::pin(async move {
            // Rate limiting: full Redis-based distributed rate limiting would go here
            // Per spec: 30/min write, 1000/min read per IP
            inner.call(req).await
        })
    }
}
