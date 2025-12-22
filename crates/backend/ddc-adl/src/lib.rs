mod adl;

use std::sync::Arc;
use std::{collections::BTreeMap, ffi::CStr};

use adl::{Adl, AdlError};
use adl_sys::ADL_DISPLAY_DISPLAYINFO_DISPLAYCONNECTED;
use ddc_ci::{VcpCodeType, VcpFeatureReply};
use dll::DynamicLibrary;

#[derive(Debug, thiserror::Error)]
pub enum SystemError {
    #[error("A DLL load error has occured in the ADL backend")]
    DllLoadError(#[from] dll::Error),
    #[error("An ADL error has occured in the ADL backend")]
    AdlError(#[from] AdlError),
    #[error("Failed to get valid response after 5 retries")]
    InvalidResponse,
}

impl Into<ddc_ci::Error> for SystemError {
    fn into(self) -> ddc_ci::Error {
        ddc_ci::Error::System(Box::new(self))
    }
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

    pub fn info(&self) -> Result<BTreeMap<String, String>> {
        Ok(BTreeMap::new())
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
    const MAX_RETRIES: u8 = 5;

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

    fn verify_reply_checksum(buf: &mut [u8], len: usize) -> bool {
        // The checksum is assumed to follow the data
        let checksum = buf[len];

        // All checksums in replies are calculated with the virtual host address: 0x50.
        // For easier calculation we overwrite the checksum field and include in our
        // checksum calculation so we dont have to allocate any new memory.
        buf[len] = 0x50;

        Self::checksum(&buf[0..(len + 1)]) == checksum
    }

    fn adapter(&self) -> usize {
        self.adapter.iAdapterIndex as usize
    }
    fn display(&self) -> usize {
        // TODO: is this the correct index?
        self.display.displayID.iDisplayLogicalIndex as usize
    }

    pub fn request_capabilities(&self) -> Result<Vec<u8>> {
        let mut caps = Vec::new();

        let adapter = self.adapter();
        let display = self.display();

        let mut msg = [0x6E, 0x51, 0x83, 0xF3, 0x00, 0x00, 0x00];
        let mut buf = [0; 38];
        let mut offset = 0u16;

        let mut retries = 0;

        loop {
            if retries == Self::MAX_RETRIES {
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

            let [src, len, op, offset_hi, offset_lo, ..] = buf;

            let len = len & 0b0111_1111; // first bit seems to always be set, but not part of length?
            let len = len.wrapping_sub(3); // reduce to length of the capability string

            if src != 0x6E
                || op != 0xE3
                || offset != ((offset_hi as u16) << 8 | (offset_lo as u16) << 0)
                || len > 32
            {
                // one of the fields is invalid, retry
                retries += 1;
                continue;
            }

            let checksum_pos = 2 /* dst, len */ + 3 /* op, ofsh, ofsl */ + len as usize;
            if !Self::verify_reply_checksum(&mut buf, checksum_pos) {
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

        caps.push(b'\0');

        Ok(caps)
    }

    pub fn get_vcp_feature(&self, code: u8) -> Result<Option<VcpFeatureReply>> {
        let adapter = self.adapter();
        let display = self.display();

        let mut msg = [0x6E, 0x51, 0x82, 0x01, code, 0];
        let mut buf = [0; 11];

        msg[5] = Self::checksum(&msg[0..5]);

        for _ in 0..Self::MAX_RETRIES {
            self.adl
                .get_ddc_block_access(&mut msg, None, adapter, display)?;

            std::thread::sleep(std::time::Duration::from_millis(40));

            self.adl
                .get_ddc_block_access(&mut [0x6F], Some(&mut buf), adapter, display)?;

            let [src, len, op, rc, cp, tp, mh, ml, sh, sl, _] = buf;

            if src != 0x6E || len != 0x88 || op != 0x02 || cp != code {
                // any of the fixed values are wrong, retry
                continue;
            }

            if !Self::verify_reply_checksum(&mut buf, 10) {
                // checksum is wrong, retry
                continue;
            }

            if rc == 0 {
                let code_type = match tp {
                    0 => VcpCodeType::SetParameter,
                    1 => VcpCodeType::Momentary,
                    _ => continue,
                };

                let maximum_value = ((mh as u16) << 8) | ((ml as u16) << 0);
                let current_value = ((sh as u16) << 8) | ((sl as u16) << 0);

                return Ok(Some(VcpFeatureReply {
                    code_type,
                    maximum_value,
                    current_value,
                }));
            } else if rc == 1 {
                return Ok(None);
            } else {
                continue;
            }
        }

        Err(SystemError::InvalidResponse)
    }

    pub fn set_vcp_feature(&self, code: u8, value: u16) -> Result<()> {
        let sh = ((value & 0xFF00) >> 8) as u8;
        let sl = ((value & 0x00FF) >> 0) as u8;

        let mut msg = [0x6E, 0x51, 0x84, 0x03, code, sh, sl, 0];
        msg[7] = Self::checksum(&msg[0..7]);

        // TODO: doesn't seem to work?
        self.adl
            .get_ddc_block_access(&mut msg, None, self.adapter(), self.display())?;

        std::thread::sleep(std::time::Duration::from_millis(50));

        Ok(())
    }

    pub fn get_edid_data(&self) -> Result<Vec<u8>> {
        let edid_data = self.adl.get_edid_data(self.adapter(), self.display())?;
        let len = std::cmp::min(edid_data.iEDIDSize as usize, edid_data.cEDIDData.len());

        let mut data = Vec::with_capacity(len);
        for byte in edid_data.cEDIDData {
            data.push(byte as u8);
        }

        Ok(data)
    }
}

impl ddc_ci::CommandInterface for Monitor {
    fn get_vcp_feature(
        &self,
        code: ddc_ci::VcpCode,
    ) -> ddc_ci::Result<Option<ddc_ci::VcpFeatureReply>> {
        Monitor::get_vcp_feature(self, code).map_err(|err| err.into())
    }

    fn set_vcp_feature(&self, code: ddc_ci::VcpCode, value: u16) -> ddc_ci::Result<()> {
        Monitor::set_vcp_feature(self, code, value).map_err(|err| err.into())
    }

    fn save_current_settings(&self) -> ddc_ci::Result<()> {
        todo!()
    }

    fn request_capabilities(&self) -> ddc_ci::Result<Vec<u8>> {
        Monitor::request_capabilities(self).map_err(|err| err.into())
    }

    fn get_timing_report(&self) -> ddc_ci::Result<ddc_ci::TimingMessage> {
        todo!()
    }

    fn read_table(&self, _code: ddc_ci::VcpCode) -> ddc_ci::Result<Vec<u8>> {
        todo!()
    }

    fn write_table(&self, _code: ddc_ci::VcpCode, _value: &[u8]) -> ddc_ci::Result<()> {
        todo!()
    }

    fn get_edid_data(&self) -> ddc_ci::Result<Vec<u8>> {
        Monitor::get_edid_data(self).map_err(|err| err.into())
    }
}
