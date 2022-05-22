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

    fn details(&self) -> BTreeMap<String, String> {
        /*
        let mut details = BTreeMap::new();

        let display_manufacturer = self.display_manufacturer().to_string();
        let adapter = self.adapter_name().to_string();
        let adapter_display = self.adapter_display_name().to_string();
        let adapter_pnp_id = self.adapter_pnp_id().to_string();
        let adapter_udid = self.adapter_udid().to_string();
        let adapter_driver = self.driver_path().to_string();

        if !display_manufacturer.is_empty() {
            details.insert("Manufacturer".to_string(), display_manufacturer);
        }
        if !adapter.is_empty() {
            details.insert("Adapter".to_string(), adapter);
        }
        if !adapter_display.is_empty() {
            details.insert("Adapter Display".to_string(), adapter_display);
        }
        if !adapter_pnp_id.is_empty() {
            details.insert("Adapter PnP ID".to_string(), adapter_pnp_id);
        }
        if !adapter_udid.is_empty() {
            details.insert("Adapter UDID".to_string(), adapter_udid);
        }
        if !adapter_driver.is_empty() {
            details.insert("Adapter Driver".to_string(), adapter_driver);
        }

        details
        */

        BTreeMap::new()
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
}

pub use ddc_adl::Monitor;
