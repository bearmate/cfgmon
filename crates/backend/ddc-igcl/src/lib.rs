mod igcl;

use std::sync::Arc;

use igcl::{Igcl, Result};

pub struct IgclBackend {
    igcl: Arc<Igcl>,
}

impl IgclBackend {
    pub fn init() -> Result<IgclBackend> {
        let igcl = Igcl::init("ControlLib.dll")?;
        Ok(IgclBackend {
            igcl: Arc::new(igcl),
        })
    }

    pub fn get_monitors(&self) -> Result<Vec<Monitor>> {
        let mut vec = Vec::new();

        for adapter in self.igcl.enumerate_devices()? {
            let adapter = Arc::new(adapter);

            for display in adapter.enumerate_monitors()? {
                vec.push(Monitor {
                    igcl: self.igcl.clone(),
                    adapter: adapter.clone(),
                    display,
                });
            }
        }

        todo!()
    }
}

pub struct Monitor {
    igcl: Arc<Igcl>,
    adapter: Arc<igcl::Adapter>,
    display: igcl::Display,
}

impl ddc_ci::CommandInterface for Monitor {
    fn get_vcp_feature(
        &self,
        code: ddc_ci::VcpCode,
    ) -> ddc_ci::Result<Option<ddc_ci::VcpFeatureReply>> {
        todo!()
    }

    fn set_vcp_feature(
        &self,
        code: ddc_ci::VcpCode,
        value: ddc_ci::VcpValue,
    ) -> ddc_ci::Result<()> {
        todo!()
    }

    fn save_current_settings(&self) -> ddc_ci::Result<()> {
        todo!()
    }

    fn request_capabilities(&self) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }

    fn get_timing_report(&self) -> ddc_ci::Result<ddc_ci::TimingMessage> {
        todo!()
    }

    fn read_table(&self, code: ddc_ci::VcpCode) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }

    fn write_table(&self, code: ddc_ci::VcpCode, value: &[u8]) -> ddc_ci::Result<()> {
        todo!()
    }

    fn get_edid_data(&self) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }
}
