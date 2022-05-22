use std::ffi::{OsStr, OsString};

use ddc_ci::{SyncPolarity, TimingMessage, VcpCode, VcpCodeType, VcpFeatureReply, VcpValue};

use windows::core::HRESULT;

use win32::{PhysicalMonitor, MC_MOMENTARY, MC_SET_PARAMETER, MC_VCP_CODE_TYPE};

mod win32;

#[derive(Debug)]
pub struct SystemError(windows::core::Error);

pub type Result<T> = std::result::Result<T, SystemError>;

impl std::fmt::Display for SystemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}: {}", self.0.code(), self.0.message())
    }
}

impl std::error::Error for SystemError {}

impl From<SystemError> for ddc_ci::Error {
    fn from(err: SystemError) -> ddc_ci::Error {
        ddc_ci::Error::System(Box::new(err))
    }
}

impl From<windows::core::Error> for SystemError {
    fn from(err: windows::core::Error) -> Self {
        SystemError(err)
    }
}

#[derive(Debug)]
pub struct Monitor {
    monitor: PhysicalMonitor,
    description: OsString,
}

impl Monitor {
    pub fn description(&self) -> &OsStr {
        &self.description
    }

    pub fn get_vcp_feature(&self, code: VcpCode) -> Result<Option<VcpFeatureReply>> {
        let mut code_type = MC_VCP_CODE_TYPE::default();
        let mut current_value = 0;
        let mut max_value = 0;

        if let Err(err) = self.monitor.get_vcp_feature_and_vcp_feature_reply(
            code,
            Some(&mut code_type),
            Some(&mut current_value),
            Some(&mut max_value),
        ) {
            // could not find any officially documented error codes
            // testing seems to indicate: /* 0x80072584 */
            if err.code() == HRESULT(-2147015292) {
                Ok(None)
            } else {
                Err(err.into())
            }
        } else {
            let code_type = match code_type {
                MC_SET_PARAMETER => VcpCodeType::SetParameter,
                MC_MOMENTARY => VcpCodeType::Momentary,
                _ => unreachable!("Invalid VCP code type reported by Win32 API"),
            };
            let current_value = current_value as u16;
            let maximum_value = max_value as u16;

            Ok(Some(VcpFeatureReply {
                code_type,
                maximum_value,
                current_value,
            }))
        }
    }

    pub fn set_vcp_feature(&self, code: VcpCode, value: VcpValue) -> Result<()> {
        self.monitor
            .set_vcp_feature(code, value as u32)
            .map_err(|err| err.into())
    }

    pub fn request_capabilities(&self) -> Result<Vec<u8>> {
        let caps = self.monitor.get_capabilities_string()?;
        Ok(caps)
    }

    pub fn save_current_settings(&self) -> Result<()> {
        self.monitor
            .save_current_settings()
            .map_err(|err| err.into())
    }

    pub fn get_timing_report(&self) -> Result<TimingMessage> {
        let report = self.monitor.get_timing_report()?;

        let sync_freq_out_of_range = (report.bTimingStatusByte & 0b1000_0000) != 0;
        let unstable_count = (report.bTimingStatusByte & 0b0100_0000) != 0;
        let horizontal_sync_polarity = if (report.bTimingStatusByte & 0b0000_0010) != 0 {
            SyncPolarity::Positive
        } else {
            SyncPolarity::Negative
        };
        let vertical_sync_polarity = if (report.bTimingStatusByte & 0b0000_0001) != 0 {
            SyncPolarity::Positive
        } else {
            SyncPolarity::Negative
        };
        let horizontal_frequency = report.dwHorizontalFrequencyInHZ as u16;
        let vertical_frequency = report.dwVerticalFrequencyInHZ as u16;

        Ok(TimingMessage {
            sync_freq_out_of_range,
            unstable_count,
            horizontal_sync_polarity,
            vertical_sync_polarity,
            horizontal_frequency,
            vertical_frequency,
        })
    }
}

impl ddc_ci::CommandInterface for Monitor {
    fn get_vcp_feature(&self, code: VcpCode) -> ddc_ci::Result<Option<VcpFeatureReply>> {
        let reply = Monitor::get_vcp_feature(self, code)?;
        Ok(reply)
    }

    fn set_vcp_feature(&self, code: VcpCode, value: VcpValue) -> ddc_ci::Result<()> {
        Monitor::set_vcp_feature(self, code, value).map_err(|err| err.into())
    }

    fn save_current_settings(&self) -> ddc_ci::Result<()> {
        Monitor::save_current_settings(self).map_err(|err| err.into())
    }

    fn request_capabilities(&self) -> ddc_ci::Result<Vec<u8>> {
        let caps = Monitor::request_capabilities(self)?;
        Ok(caps)
    }

    fn get_timing_report(&self) -> ddc_ci::Result<TimingMessage> {
        Monitor::get_timing_report(self).map_err(|err| err.into())
    }

    fn read_table(&self, _: VcpCode) -> ddc_ci::Result<Vec<u8>> {
        Err(ddc_ci::Error::NotSupported(
            "Win32 Backend does not support table VCP commands",
        ))
    }

    fn write_table(&self, _: VcpCode, _: &[u8]) -> ddc_ci::Result<()> {
        Err(ddc_ci::Error::NotSupported(
            "Win32 Backend does not support table VCP commands",
        ))
    }

    fn get_edid_data(&self) -> ddc_ci::Result<Vec<u8>> {
        Err(ddc_ci::Error::NotSupported(
            "Win32 Backend does not support querying edid data",
        ))
    }
}

pub fn get_monitors() -> windows::core::Result<Vec<Monitor>> {
    let mut monitors = Vec::new();

    for display_monitor in win32::get_display_monitors()? {
        for (monitor, description) in display_monitor.physical_monitors()? {
            monitors.push(Monitor {
                monitor,
                description,
            });
        }
    }

    Ok(monitors)
}
