use std::time::{SystemTime, UNIX_EPOCH};

use crate::models::time::{Timestamp, XType};

impl Timestamp {
    pub fn now() -> Self {
        Self {
            now: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs() as usize,
        }
    }

    pub fn add(&self, x: i32, x_type: XType) -> usize {
        self.now + as_secs(x, x_type) as usize
    }
}

pub fn as_secs(x: i32, x_type: XType) -> i32 {
    match x_type {
        XType::Millisecond => x / 1000,
        XType::Minute => x * 60,
        XType::Hour => x * 60 * 60,
        XType::Day => (x * 60 * 60) * 24,
        XType::Week => (x * 60 * 60) * 24 * 7,
        XType::Month => (x * 60 * 60) * 24 * 30,
    }
}
