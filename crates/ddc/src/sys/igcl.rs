use std::collections::BTreeMap;

use super::MonitorInterface;
use crate::Result;

pub use ddc_igcl::Monitor;

#[derive(Debug)]
pub struct Backend {
    igcl: ddc_igcl::IgclBackend,
}

impl Backend {
    pub fn init() -> Result<Backend> {
        let igcl =
            ddc_igcl::IgclBackend::init().map_err(|err| ddc_ci::Error::System(Box::new(err)))?;

        Ok(Backend { igcl })
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>> {
        self.igcl
            .get_monitors()
            .map_err(|err| ddc_ci::Error::System(Box::new(err)))
    }

    pub fn info(&self) -> Result<BTreeMap<String, String>> {
        self.igcl
            .info()
            .map_err(|err| crate::Error::System(Box::new(err)))
    }
}

impl MonitorInterface for Monitor {
    fn ci(&self) -> &dyn ddc_ci::CommandInterface {
        self
    }

    fn name(&self) -> String {
        self.name()
    }

    fn adapter_details(&self) -> BTreeMap<&'static str, String> {
        self.adapter.details()
    }

    fn monitor_details(&self) -> BTreeMap<&'static str, String> {
        self.display.details()
    }
}
