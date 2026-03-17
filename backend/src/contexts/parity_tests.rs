#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{Method, Request, StatusCode},
        routing::{get, post},
        Router,
    };
    use tower::ServiceExt;

    use crate::contexts::{
        billing::presentation as billing_routes, identity::presentation as identity_routes,
        reseller::presentation as reseller_routes,
    };

    async fn assert_route_exists(router: Router, method: Method, uri: &str) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .expect("request");

        let response = router.oneshot(request).await.expect("response");
        assert_ne!(
            response.status(),
            StatusCode::NOT_FOUND,
            "route {uri} is not registered"
        );
    }

    #[tokio::test]
    async fn identity_deleted_routes_are_still_mapped() {
        let auth_routes = Router::new()
            .route("/login", post(identity_routes::login_handler))
            .route("/refresh", post(identity_routes::refresh_handler))
            .route("/logout", post(identity_routes::logout_handler))
            .route("/register", post(identity_routes::register_handler))
            .route("/confirm/{token}", get(identity_routes::confirm_handler))
            .merge(identity_routes::oauth_routes());

        assert_route_exists(auth_routes.clone(), Method::POST, "/login").await;
        assert_route_exists(auth_routes.clone(), Method::POST, "/refresh").await;
        assert_route_exists(auth_routes.clone(), Method::POST, "/logout").await;
        assert_route_exists(auth_routes.clone(), Method::POST, "/register").await;
        assert_route_exists(auth_routes.clone(), Method::GET, "/confirm/token123").await;
        assert_route_exists(auth_routes.clone(), Method::GET, "/google").await;
        assert_route_exists(auth_routes.clone(), Method::GET, "/google/callback").await;
        assert_route_exists(auth_routes.clone(), Method::GET, "/x").await;
        assert_route_exists(auth_routes, Method::GET, "/x/callback").await;

        let app_routes = Router::new()
            .route("/api/users/me", get(identity_routes::current_user_handler))
            .route(
                "/api/trial/activate",
                post(identity_routes::trial_activate_handler),
            );

        assert_route_exists(app_routes.clone(), Method::GET, "/api/users/me").await;
        assert_route_exists(app_routes, Method::POST, "/api/trial/activate").await;
    }

    #[tokio::test]
    async fn billing_deleted_routes_are_still_mapped() {
        let public_routes = billing_routes::public_routes();

        assert_route_exists(public_routes.clone(), Method::POST, "/api/payment/create").await;
        assert_route_exists(
            public_routes.clone(),
            Method::POST,
            "/api/payment/create-checkout",
        )
        .await;
        assert_route_exists(
            public_routes.clone(),
            Method::POST,
            "/api/payment/create-crypto",
        )
        .await;
        assert_route_exists(
            public_routes.clone(),
            Method::POST,
            "/api/payment/crypto/submit",
        )
        .await;
        assert_route_exists(
            public_routes.clone(),
            Method::GET,
            "/api/payment/crypto/status/abc",
        )
        .await;
        assert_route_exists(public_routes.clone(), Method::POST, "/api/payment/webhook").await;
        assert_route_exists(public_routes.clone(), Method::GET, "/payment/success").await;
        assert_route_exists(public_routes, Method::GET, "/payment/cancel").await;

        let admin_routes = billing_routes::admin_routes();
        assert_route_exists(admin_routes.clone(), Method::GET, "/coupons").await;
        assert_route_exists(admin_routes.clone(), Method::POST, "/coupons").await;
        assert_route_exists(admin_routes.clone(), Method::PUT, "/coupons/TEST").await;
        assert_route_exists(admin_routes, Method::DELETE, "/coupons/TEST").await;
    }

    #[tokio::test]
    async fn reseller_deleted_routes_are_still_mapped() {
        let public_routes = reseller_routes::public_routes();
        assert_route_exists(public_routes.clone(), Method::POST, "/register").await;
        assert_route_exists(public_routes.clone(), Method::GET, "/me").await;
        assert_route_exists(public_routes.clone(), Method::POST, "/purchase/quote").await;
        assert_route_exists(public_routes.clone(), Method::POST, "/purchase/checkout").await;
        assert_route_exists(public_routes.clone(), Method::POST, "/link").await;
        assert_route_exists(public_routes.clone(), Method::GET, "/sales").await;
        assert_route_exists(public_routes, Method::GET, "/decode?token=t").await;

        let admin_routes = reseller_routes::admin_routes();
        assert_route_exists(admin_routes.clone(), Method::POST, "/resellers/approve").await;
        assert_route_exists(admin_routes.clone(), Method::POST, "/resellers/credits").await;
        assert_route_exists(admin_routes.clone(), Method::GET, "/resellers/performance").await;
        assert_route_exists(admin_routes.clone(), Method::GET, "/resellers/sales").await;
        assert_route_exists(
            admin_routes.clone(),
            Method::GET,
            "/resellers/pricing-config",
        )
        .await;
        assert_route_exists(admin_routes, Method::PUT, "/resellers/pricing-config").await;
    }
}
