mod adl;
mod dll;

use std::ffi::CStr;
use std::{ffi::CString, sync::Arc};

use adl::{Adl, AdlError};
use adl_sys::ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED;
use dll::DynamicLibrary;

#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    #[error("A Windows error has occured in the ADL backend")]
    WindowsError(#[from] windows::core::Error),
    #[error("An ADL error has occured in the ADL backend")]
    AdlError(#[from] AdlError),
    #[error("Failed to get valid response after 5 retries")]
    InvalidResponse,
    #[error("Monitor responded with invalid capacity string")]
    InvalidCapacityString(#[from] std::ffi::FromVecWithNulError),
}

pub type Result<T> = std::result::Result<T, SystemError>;

#[derive(Debug)]
pub struct AdlBackend {
    adl: Arc<Adl>,
}

impl AdlBackend {
    pub fn init() -> Result<AdlBackend> {
        let library = DynamicLibrary::load("atiadlxx.dll")
            .or_else(|_| DynamicLibrary::load("atiadlxy.dll"))?;

        let adl = Adl::init(library)?;

        Ok(AdlBackend { adl: Arc::new(adl) })
    }

    pub fn get_monitors(&self) -> Result<Vec<Monitor>> {
        // TODO: find a better way to collect monitors + adapters

        let mut monitors = Vec::new();

        let num_of_adapters = self.adl.get_number_of_adapters()?;
        let adapters = self.adl.get_adapter_info(num_of_adapters)?;

        for adapter in adapters {
            let displays = self
                .adl
                .get_display_info(adapter.iAdapterIndex as usize, false)?;

            for display in displays {
                if (display.iDisplayInfoMask as u32 & ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED) != 0
                    && (display.iDisplayInfoValue as u32 & ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED)
                        == 0
                {
                    continue;
                }

                let monitor = Monitor {
                    adl: self.adl.clone(),
                    adapter: adapter.clone(),
                    display: display,
                };

                if monitors
                    .iter()
                    .find(|mon: &&Monitor| mon.display() == monitor.display())
                    .is_none()
                {
                    monitors.push(monitor);
                }
            }
        }

        Ok(monitors)
    }
}

#[derive(Debug)]
pub struct Monitor {
    adl: Arc<Adl>,
    adapter: adl::AdapterInfo,
    display: adl::DisplayInfo,
}

impl Monitor {
    pub fn driver_path(&self) -> &str {
        unsafe { CStr::from_ptr(self.adapter.strDriverPath.as_ptr() as _) }
            .to_str()
            .expect("Invalid UTF-8 in adapter driver path")
    }
    pub fn adapter_pnp_id(&self) -> &str {
        unsafe { CStr::from_ptr(self.adapter.strPNPString.as_ptr() as _) }
            .to_str()
            .expect("Invalid UTF-8 in adapter Plug and Play ID")
    }
    pub fn adapter_udid(&self) -> &str {
        unsafe { CStr::from_ptr(self.adapter.strUDID.as_ptr() as _) }
            .to_str()
            .unwrap()
    }
    pub fn adapter_name(&self) -> &str {
        unsafe { CStr::from_ptr(self.adapter.strAdapterName.as_ptr() as _) }
            .to_str()
            .unwrap()
    }
    pub fn adapter_display_name(&self) -> &str {
        unsafe { CStr::from_ptr(self.adapter.strDisplayName.as_ptr() as _) }
            .to_str()
            .unwrap()
    }
    pub fn display_name(&self) -> &str {
        unsafe { CStr::from_ptr(self.display.strDisplayName.as_ptr() as _) }
            .to_str()
            .unwrap()
    }
    pub fn display_manufacturer(&self) -> &str {
        unsafe { CStr::from_ptr(self.display.strDisplayManufacturerName.as_ptr() as _) }
            .to_str()
            .unwrap()
    }

    fn checksum(msg: &[u8]) -> u8 {
        let mut checksum = 0;
        for &byte in msg {
            checksum ^= byte;
        }
        checksum
    }

    fn adapter(&self) -> usize {
        self.adapter.iAdapterIndex as usize
    }
    fn display(&self) -> usize {
        // TODO: is this the correct index?
        self.display.displayID.iDisplayLogicalIndex as usize
    }

    pub fn get_capabilities(&self) -> Result<Vec<u8>> {
        let mut caps = Vec::new();

        let adapter = self.adapter();
        let display = self.display();

        let mut msg = [0x6E, 0x51, 0x83, 0xF3, 0x00, 0x00, 0x00];
        let mut buf = [0; 38];
        let mut offset = 0u16;

        let mut retries = 0;
        const MAX_RETRIES: u8 = 5;

        loop {
            if retries == MAX_RETRIES {
                return Err(SystemError::InvalidResponse);
            }

            msg[4] = ((offset >> 8) & 0xFF) as u8;
            msg[5] = ((offset >> 0) & 0xFF) as u8;

            msg[6] = Self::checksum(&msg[0..6]);

            self.adl
                .get_ddc_block_access(&mut msg, None, adapter, display)?;

            std::thread::sleep(std::time::Duration::from_millis(50));

            self.adl
                .get_ddc_block_access(&mut [0x6F], Some(&mut buf), adapter, display)?;

            let [dst, len, op, offset_hi, offset_lo, ..] = buf;

            // 35
            let len = len & 0b0111_1111; // first bit seems to always be set, but not part of length?
            let len = len.wrapping_sub(3); // reduce to length of the capability string

            if dst != 0x6E
                || op != 0xE3
                || offset != ((offset_hi as u16) << 8 | (offset_lo as u16) << 0)
                || len > 32
            {
                // one of the fields is invalid, retry
                retries += 1;
                continue;
            }

            let checksum_pos = 2 /* dst, len */ + 3 /* op, ofsh, ofsl */ + len as usize;
            let checksum = buf[checksum_pos];

            // the checksum needs to be verified with the virtual host address: 0x50
            // we already stored the original checksum, so we can overwrite it
            buf[checksum_pos] = 0x50;

            if checksum != Self::checksum(&buf[0..(checksum_pos + 1)]) {
                // invalid checksum, retry
                retries += 1;
                continue;
            }

            if len == 0 {
                // capability string is completed
                break;
            }

            // validation was successfull: reset retry-attempts
            retries = 0;

            // do not include checksum in data
            let data = &buf[5.. /* dst, len, op, ofsh, ofsl */];
            let data = &data[..len as usize];

            for &byte in data {
                caps.push(byte);
            }

            // add length to offset for requesting the next part
            offset += len as u16;
        }

        Ok(caps)
    }
}

impl ddc_ci::CommandInterface for Monitor {
    fn get_supported_controls(&self) -> ddc_ci::Result<String> {
        let mut caps = self
            .get_capabilities()
            .map_err(|err| ddc_ci::Error::System(Box::new(err)))?;

        caps.push(b'\0');

        Ok(CString::from_vec_with_nul(caps)
            .map_err(|err| ddc_ci::Error::System(Box::new(SystemError::from(err))))?
            .into_string()
            .unwrap())
    }

    fn get_max(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<u32> {
        todo!()
    }

    fn get_possible(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<Vec<u32>> {
        todo!()
    }

    fn get_current(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<u32> {
        todo!()
    }

    fn set_current(&self, _code: ddc_ci::VcpCode, _value: u32) -> ddc_ci::Result<()> {
        todo!()
    }

    fn get_edid(&self) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }

    fn get_control_relation(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<Vec<ddc_ci::VcpCode>> {
        todo!()
    }

    fn get_table(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }

    fn set_table(&self, _command: u8, _value: &[u32]) -> ddc_ci::Result<()> {
        todo!()
    }
}
