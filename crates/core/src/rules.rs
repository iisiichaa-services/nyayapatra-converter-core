use std::{collections::HashMap, sync::Arc};

use crate::{
    Direction,
    preeti_map::{PREETI_TO_UNICODE, UNICODE_TO_PREETI},
};

/// Conversion rules, built once and shared by every conversion. `Send + Sync` and cheap to
/// clone, so one value can serve many threads.
#[derive(Debug, Clone)]
pub struct ProcessedRules {
    pub(crate) char_map: Arc<HashMap<String, String>>,
}

impl ProcessedRules {
    /// The rules shipped with the crate for `direction` (Preeti font only).
    ///
    /// ```
    /// use nyayapatra_converter_core::{Direction, ProcessedRules};
    ///
    /// let rules = ProcessedRules::builtin(Direction::PreetiToUnicode);
    /// assert_eq!(Direction::PreetiToUnicode.convert(&rules, "g]kfn"), "नेपाल");
    /// ```
    pub fn builtin(direction: Direction) -> Self {
        let map = match direction {
            Direction::PreetiToUnicode => PREETI_TO_UNICODE,
            Direction::UnicodeToPreeti => UNICODE_TO_PREETI,
        };
        let char_map = map.iter().map(|&(k, v)| (k.into(), v.into())).collect();
        ProcessedRules {
            char_map: Arc::new(char_map),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processed_rules_are_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ProcessedRules>();
    }

    #[test]
    fn builtin_rules_are_not_empty() {
        for direction in [Direction::PreetiToUnicode, Direction::UnicodeToPreeti] {
            assert!(!ProcessedRules::builtin(direction).char_map.is_empty());
        }
    }
}
