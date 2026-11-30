//! Counts accepted by the generation and Banco session forms.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const MIN_COUNT: u32 = 1;
const DEFAULT_COUNT: u32 = 10;

#[derive(Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum CountContext {
    Generation,
}

#[derive(Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CountLimits {
    pub min: u32,
    pub max: u32,
    pub initial: u32,
}

impl CountContext {
    pub fn limits(self) -> CountLimits {
        match self {
            Self::Generation => CountLimits {
                min: MIN_COUNT,
                max: crate::ai::generate::MAX_COUNT,
                initial: DEFAULT_COUNT,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_limits_use_the_validated_range() {
        assert_eq!(
            CountContext::Generation.limits(),
            CountLimits {
                min: 1,
                max: 30,
                initial: 10
            }
        );
    }
}
