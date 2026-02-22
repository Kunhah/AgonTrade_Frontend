use std::time::Duration;

use tokio::time::sleep;

#[derive(Debug, Clone)]
pub struct IdentityApplication;

impl IdentityApplication {
    pub async fn auth_failure_delay() {
        sleep(Duration::from_millis(350)).await;
    }
}
