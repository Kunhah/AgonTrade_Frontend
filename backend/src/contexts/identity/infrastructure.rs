use std::sync::Arc;

use crate::{
    affiliate::AffiliateService, auth::AuthService, business_metrics::BusinessMetricsService,
};

#[derive(Clone)]
pub struct IdentityInfrastructure {
    pub auth_service: Arc<AuthService>,
    pub affiliate_service: Arc<AffiliateService>,
    pub business_metrics_service: Arc<BusinessMetricsService>,
}

impl IdentityInfrastructure {
    pub fn new(
        auth_service: Arc<AuthService>,
        affiliate_service: Arc<AffiliateService>,
        business_metrics_service: Arc<BusinessMetricsService>,
    ) -> Self {
        Self {
            auth_service,
            affiliate_service,
            business_metrics_service,
        }
    }
}
