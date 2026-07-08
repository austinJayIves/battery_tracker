use std::collections::HashMap;

use aws_sdk_dynamodb::types::{AttributeValue, KeysAndAttributes, PutRequest, WriteRequest};
use tracing::instrument;

use crate::model::device_charge_info::{DeviceChargeInfo, DynamoDBMapping};

#[derive(Debug, Clone)]
pub struct DeviceStateClient {
    dynamo_client: aws_sdk_dynamodb::Client,
}

impl DeviceStateClient {
    pub fn new(client: aws_sdk_dynamodb::Client) -> Self {
        Self {
            dynamo_client: client,
        }
    }

    #[instrument(skip(self))]
    pub async fn get_device_state(
        &mut self,
        device_id: &str,
    ) -> Result<Option<DeviceChargeInfo>, anyhow::Error> {
        let mut key_map: HashMap<String, AttributeValue> = HashMap::new();
        key_map.insert("id".to_owned(), AttributeValue::S(device_id.to_owned()));

        let response = self
            .dynamo_client
            .batch_get_item()
            .request_items(
                "DeviceInfo",
                KeysAndAttributes::builder().keys(key_map).build()?,
            )
            .send()
            .await?;

        let device_state: Option<Vec<DeviceChargeInfo>> = response
            .responses()
            .and_then(|map| map.get("DeviceInfo"))
            .map(|values| {
                values
                    .iter()
                    .take(1)
                    .map(|item| item.try_into())
                    .collect::<Result<Vec<_>, _>>()
            })
            .transpose()?;

        Ok(device_state.and_then(|v| v.first().cloned()))
    }

    pub async fn set_device_state(
        &mut self,
        device_charge_info: DeviceChargeInfo,
    ) -> Result<(), anyhow::Error> {
        let ddb_mapping: DynamoDBMapping = device_charge_info.into();

        let request = WriteRequest::builder()
            .put_request(
                PutRequest::builder()
                    .set_item(Some(ddb_mapping.0))
                    .build()?,
            )
            .build();
        let response = self
            .dynamo_client
            .batch_write_item()
            .request_items("DeviceInfo", vec![request])
            .send()
            .await?;

        dbg!(response);

        Ok(())
    }
}
