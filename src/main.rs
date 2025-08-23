use aws_config::BehaviorVersion;
use battery_tracker::{
    client::DeviceStateClient,
    model::{device_charge_info::DeviceChargeInfo, request::DeviceChargeRequest},
};
use lambda_http::{service_fn, Error, IntoResponse, Request, RequestExt, RequestPayloadExt};
use serde_json::json;
use time::Duration as TDuration;
use tracing::instrument;
use tracing_subscriber::fmt::format::FmtSpan;

#[tokio::main]
async fn main() -> Result<(), Error> {
    let func = service_fn(func);

    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_span_events(FmtSpan::ACTIVE)
            .with_target(true)
            .with_level(true)
            .with_thread_names(true)
            .json()
            .finish(),
    )?;

    lambda_http::run(func).await?;

    Ok(())
}

#[instrument]
async fn func(request: Request) -> Result<impl IntoResponse, Error> {
    let _context = request.lambda_context_ref();

    let device_charge_info: Option<DeviceChargeRequest> = request.payload()?;

    let device_charge_info = match device_charge_info {
        Some(device_charge_info) => device_charge_info,
        None => {
            tracing::warn!("Unable to fulfill request: parameters not provided");
            return Err(
                anyhow::anyhow!("Unable to fulfill request: parameters not provided").into(),
            );
        }
    };

    let DeviceChargeRequest {
        device_id,
        device_charge,
    } = device_charge_info;

    let config = aws_config::load_defaults(BehaviorVersion::latest()).await;
    let client = aws_sdk_dynamodb::Client::new(&config);
    let mut device_state_client = DeviceStateClient::new(client);

    let mut device_charge_info = device_state_client
        .get_device_state(&device_id)
        .await?
        .unwrap_or(DeviceChargeInfo::new(&device_id));

    let charge_delta = device_charge_info
        .device_charge_time_series()
        .last()
        .map(|last| device_charge - last.value);

    device_charge_info.add_device_charge(device_charge);

    let time_left =
        determine_time_remaining(&device_charge_info).map(|duration| format!("{:.2}", duration));

    let response = json!( {
        "deviceId": device_id,
        "deviceCharge": format!("{:.2}", device_charge),
        "timeLeft": time_left,
        "chargeDelta": charge_delta,
        "chargeSeries": &device_charge_info
    });

    device_state_client
        .set_device_state(device_charge_info)
        .await?;

    Ok(response)
}

fn determine_time_remaining(_device_charge_info: &DeviceChargeInfo) -> Option<TDuration> {
    Some(TDuration::days(3))
}
