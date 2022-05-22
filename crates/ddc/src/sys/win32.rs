use std::collections::BTreeMap;

use super::MonitorInterface;
use crate::Result;

impl MonitorInterface for Monitor {
    fn ci(&self) -> &dyn ddc_ci::CommandInterface {
        self
    }

    fn name(&self) -> String {
        self.description().to_string_lossy().into()
    }

    fn details(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

#[derive(Debug)]
pub struct Backend;

impl Backend {
    pub fn init() -> Result<Self> {
        Ok(Backend)
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>> {
        ddc_win32::get_monitors().map_err(|err| crate::Error::System(Box::new(err)))
    }
}

pub use ddc_win32::Monitor;
