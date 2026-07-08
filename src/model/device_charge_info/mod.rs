use std::collections::HashMap;

use aws_sdk_dynamodb::types::AttributeValue;
use chrono::Utc;
use serde::Serialize;

use crate::model::time_series::{TimeSeries, TimeValue, TIME_SERIES_DEFAULT_ENTRIES};

const ID_KEY: &str = "id";
const CHARGE_LIST_KEY: &str = "cL";
const TTL_KEY: &str = "ttl";

#[derive(Debug, Clone, Serialize)]
pub struct DeviceChargeInfo {
    pub device_id: String,
    device_charge_series: TimeSeries<f32, TIME_SERIES_DEFAULT_ENTRIES>,
}

impl DeviceChargeInfo {
    pub fn new(device_id: impl Into<String>) -> Self {
        Self {
            device_id: device_id.into(),
            device_charge_series: TimeSeries::new(),
        }
    }

    pub fn device_charge_time_series(&self) -> &TimeSeries<f32, TIME_SERIES_DEFAULT_ENTRIES> {
        &self.device_charge_series
    }

    pub fn add_device_charge(&mut self, device_charge: f32) {
        self.device_charge_series
            .push(TimeValue::new(device_charge));
    }
}

impl TryFrom<&HashMap<String, AttributeValue>> for DeviceChargeInfo {
    type Error = anyhow::Error;

    fn try_from(value: &HashMap<String, AttributeValue>) -> Result<Self, Self::Error> {
        Ok(Self {
            device_id: value
                .get(ID_KEY)
                .ok_or(anyhow::anyhow!(""))
                .and_then(|v| match v {
                    AttributeValue::S(s) => Ok(s.clone()),
                    _ => Err(anyhow::anyhow!("Invalid type for key {}", ID_KEY)),
                })?,
            device_charge_series: value
                .get(CHARGE_LIST_KEY)
                .map(|attribute_value| match attribute_value {
                    AttributeValue::L(v) => v.try_into(),
                    _ => Err(anyhow::anyhow!("Invalid type for key {}", CHARGE_LIST_KEY)),
                })
                .transpose()?
                .unwrap_or(TimeSeries::default()),
        })
    }
}

pub struct DynamoDBMapping(pub HashMap<String, AttributeValue>);
impl From<DeviceChargeInfo> for DynamoDBMapping {
    fn from(value: DeviceChargeInfo) -> Self {
        let mut mapping = HashMap::new();

        mapping.insert(ID_KEY.to_owned(), AttributeValue::S(value.device_id));
        mapping.insert(
            CHARGE_LIST_KEY.to_owned(),
            AttributeValue::L(value.device_charge_series.into()),
        );

        mapping.insert(
            TTL_KEY.to_owned(),
            AttributeValue::N(
                (Utc::now() + chrono::TimeDelta::days(72))
                    .timestamp()
                    .to_string(),
            ),
        );

        DynamoDBMapping(mapping)
    }
}
