use std::collections::BTreeMap;

use super::MonitorInterface;
use crate::Result;

impl MonitorInterface for Monitor {
    fn ci(&self) -> &dyn ddc_ci::CommandInterface {
        self
    }

    fn name(&self) -> String {
        self.display_name().to_string()
    }

    fn adapter_details(&self) -> BTreeMap<&'static str, String> {
        let mut details = BTreeMap::new();

        let display_manufacturer = self.display_manufacturer().to_string();
        let adapter = self.adapter_name().to_string();
        let adapter_display = self.adapter_display_name().to_string();
        let adapter_pnp_id = self.adapter_pnp_id().to_string();
        let adapter_udid = self.adapter_udid().to_string();
        let adapter_driver = self.driver_path().to_string();

        if !display_manufacturer.is_empty() {
            details.insert("Manufacturer", display_manufacturer);
        }
        if !adapter.is_empty() {
            details.insert("Adapter", adapter);
        }
        if !adapter_display.is_empty() {
            details.insert("Adapter Display", adapter_display);
        }
        if !adapter_pnp_id.is_empty() {
            details.insert("Adapter PnP ID", adapter_pnp_id);
        }
        if !adapter_udid.is_empty() {
            details.insert("Adapter UDID", adapter_udid);
        }
        if !adapter_driver.is_empty() {
            details.insert("Adapter Driver", adapter_driver);
        }

        details
    }
}

#[derive(Debug)]
pub struct Backend {
    adl: ddc_adl::AdlBackend,
}

impl Backend {
    pub fn init() -> Result<Backend> {
        let adl =
            ddc_adl::AdlBackend::init().map_err(|err| ddc_ci::Error::System(Box::new(err)))?;
        Ok(Backend { adl })
    }

    pub fn monitors(&self) -> Result<Vec<Monitor>> {
        self.adl
            .get_monitors()
            .map_err(|err| crate::Error::System(Box::new(err)))
    }

    pub fn info(&self) -> Result<BTreeMap<String, String>> {
        self.adl
            .info()
            .map_err(|err| crate::Error::System(Box::new(err)))
    }
}

pub use ddc_adl::Monitor;
