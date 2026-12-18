use laravel::http::middleware::{LimitUploads, Throttle};
use laravel::prelude::*;
use serde_json::json;

use crate::http::handlers::api::{device_attendance, device_heartbeat};

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route
        .prefix("/v1/device")
        .middleware(Throttle::per_minute(120).bucket("device-api"))
        .group(|route| {
            route.post("/heartbeat", device_heartbeat::store);
            route
                .post("/attendance", device_attendance::store)
                .middleware(LimitUploads::megabytes(6));
        });
}
