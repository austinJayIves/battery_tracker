use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct DeviceChargeRequest {
    pub device_id: String,
    pub device_charge: f32,
}
