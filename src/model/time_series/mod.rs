use std::{collections::HashMap, str::FromStr};

use aws_sdk_dynamodb::types::AttributeValue;
use ringbuffer::{ConstGenericRingBuffer, RingBuffer};
use serde::{ser::SerializeSeq, Serialize};
use time::OffsetDateTime;

pub const TIME_SERIES_DEFAULT_ENTRIES: usize = 10;

pub const TIMESTAMP_KEY: &str = "ts";
pub const CHARGE_KEY: &str = "v";

#[derive(Debug, Clone)]
pub struct TimeSeries<T, const N: usize> {
    pub buffer: ConstGenericRingBuffer<TimeValue<T>, N>,
}

impl<T, const N: usize> Serialize for TimeSeries<T, N>
where
    T: Serialize,
{
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(self.size()))?;
        for e in self.buffer.iter() {
            seq.serialize_element(e)?;
        }
        seq.end()
    }
}

impl<T, const N: usize> TimeSeries<T, N>
where
    T: Copy,
{
    pub fn new() -> Self {
        Self::default()
    }
}

impl<T, const N: usize> Default for TimeSeries<T, N>
where
    T: Copy,
{
    fn default() -> Self {
        Self {
            buffer: Default::default(),
        }
    }
}

impl<T, const N: usize> TimeSeries<T, N> {
    pub const fn capacity(&self) -> usize {
        N
    }

    pub fn size(&self) -> usize {
        self.buffer.len()
    }

    pub fn push(&mut self, element: TimeValue<T>) -> Option<TimeValue<T>> {
        self.buffer.enqueue(element)
    }

    pub fn pop(&mut self) -> Option<TimeValue<T>> {
        self.buffer.dequeue()
    }

    pub fn last(&self) -> Option<&TimeValue<T>> {
        self.buffer.back()
    }
}

impl<T, const N: usize> IntoIterator for TimeSeries<T, N> {
    type Item = TimeValue<T>;

    type IntoIter = <ConstGenericRingBuffer<TimeValue<T>, N> as IntoIterator>::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.buffer.into_iter()
    }
}

impl<T, const N: usize> TryFrom<&Vec<AttributeValue>> for TimeSeries<T, N>
where
    T: FromStr + Send + Clone,
{
    type Error = anyhow::Error;

    fn try_from(value: &Vec<AttributeValue>) -> Result<Self, Self::Error> {
        let time_values = value
            .iter()
            .map(TimeValue::try_from)
            .collect::<Result<Vec<TimeValue<T>>, _>>()?;

        Ok(TimeSeries {
            buffer: ConstGenericRingBuffer::from(time_values.as_slice()),
        })
    }
}

impl<const N: usize> From<TimeSeries<f32, N>> for Vec<AttributeValue> {
    fn from(value: TimeSeries<f32, N>) -> Self {
        value.into_iter().map(AttributeValue::from).collect()
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct TimeValue<T> {
    #[serde(with = "time::serde::rfc3339")]
    pub timestamp: OffsetDateTime,
    pub value: T,
}

impl<T> TimeValue<T> {
    pub fn new(value: T) -> Self {
        Self {
            timestamp: OffsetDateTime::now_utc(),
            value,
        }
    }
}

impl From<TimeValue<f32>> for AttributeValue {
    fn from(value: TimeValue<f32>) -> Self {
        let mut mapping = HashMap::new();

        // Rfc3339 is a stable formatting format, we should panic on failure to format
        mapping.insert(
            TIMESTAMP_KEY.to_owned(),
            AttributeValue::S(
                value
                    .timestamp
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap(),
            ),
        );

        mapping.insert(
            CHARGE_KEY.to_owned(),
            AttributeValue::N(value.value.to_string()),
        );

        AttributeValue::M(mapping)
    }
}

impl<T> TryFrom<&AttributeValue> for TimeValue<T>
where
    T: FromStr + Send,
{
    type Error = anyhow::Error;

    fn try_from(value: &AttributeValue) -> Result<Self, Self::Error> {
        match value {
            AttributeValue::M(mapping) => {
                let timestamp: OffsetDateTime = mapping
                    .get(TIMESTAMP_KEY)
                    .map(|v| match v {
                        AttributeValue::S(timestamp) => OffsetDateTime::parse(
                            timestamp,
                            &time::format_description::well_known::Rfc3339,
                        )
                        .map_err(anyhow::Error::new),
                        _ => Err(anyhow::anyhow!("Unexpected attribute type for timestamp")),
                    })
                    .ok_or(anyhow::anyhow!(
                        "Unable to find key {}: {:?}",
                        TIMESTAMP_KEY,
                        value
                    ))
                    .inspect_err(|e| tracing::error!("{:?}", e))
                    .flatten()?;

                let charge: T = mapping
                    .get(CHARGE_KEY)
                    .map(|v| match v {
                        AttributeValue::N(charge) => charge
                            .parse()
                            .map_err(|_| anyhow::anyhow!("Error parsing value")),
                        _ => Err(anyhow::anyhow!("Unexpected attribute type for timestamp")),
                    })
                    .ok_or(anyhow::anyhow!("Unable to find key {}", CHARGE_KEY))
                    .flatten()?;

                Ok(TimeValue {
                    timestamp: timestamp,
                    value: charge,
                })
            }
            _ => Err(anyhow::anyhow!(
                "Invalid AttributeValue, expected Mapping found {:?}",
                value
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::model::time_series::{TimeSeries, TimeValue};

    #[test]
    pub fn it_should_allow_inserts() {
        let mut time_series: TimeSeries<usize, 10> = TimeSeries::new();

        for i in 0..11 {
            time_series.push(TimeValue::new(i));
        }

        for i in 11..1 {
            assert_eq!(time_series.pop(), Some(TimeValue::new(i)));
        }
    }
}
