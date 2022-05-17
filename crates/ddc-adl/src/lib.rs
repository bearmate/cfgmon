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

                monitors.push(Monitor {
                    adl: self.adl.clone(),
                    adapter: adapter.clone(),
                    display: display,
                })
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
        let mut buf = [0; 36];
        let mut offset = 0u16;

        loop {
            msg[4] = ((offset >> 8) & 0xFF) as u8;
            msg[5] = ((offset >> 0) & 0xFF) as u8;

            msg[6] = Self::checksum(&msg[0..6]);

            // msg = [0x6E, 0x51, 0x83, 0xF3, 0x00, 0x00, 0x4F]
            //        dst   src   len   cmd   ofsh  ofsl  chk

            self.adl
                .get_ddc_block_access(&mut msg, None, adapter, display)?;

            std::thread::sleep(std::time::Duration::from_millis(50));

            self.adl
                .get_ddc_block_access(&mut [0x6F], Some(&mut buf), adapter, display)?;

            // buf = [0x6E, 0x9D, 0xE3, 0x00, 0x00, 0x28, 0x70, 0x72, 0x6F, 0x74, 0x28, 0x6D, 0x6F,
            //        dst   src/len/op? ofsh  ofsl  (     p     r     o     t     (     m     o
            //
            //        0x6E, 0x69, 0x74, 0x6F, 0x72, 0x29, 0x74, 0x79, 0x70, 0x65, 0x28, 0x4C, 0x43,
            //        n     i     t     o     r     )     t     y     p     e     (     l     c
            //
            //        0x44, 0x29, 0x6D, 0x6F, 0x64, 0x28, 0x6E, 0x9D, 0xE3, 0x00]
            //        d     )     m     o     d     ??    ??    ??    ??    ??

            let len = (buf[1] & 0b0111_1111) - 3; // 3: op, ofsh, ofsl

            if len == 0 {
                break;
            }

            assert!(buf[2] == 0xE3);
            assert!(len >= 3 && len <= 35);

            offset += len as u16;

            for &byte in buf.iter().skip(5).take(len as usize) {
                caps.push(byte);
            }
        }

        // \xff: error during transmission? verify checksum?
        //
        // caps = (prot(monitor)
        //         type(LCD)
        //         model(FS333)
        //         cmds(01 02 03 07 0C E3 F3)
        //         v\xffp(02 04 08 10 12 14(01 02 03 005 06 08 09) 16 18 1A 62 8A 90 6 C0 DF E0 E1)
        //         mswhql(1)
        //         mccs_ver2.0))

        Ok(caps)
    }
}

impl ddc_ci::CommandInterface for Monitor {
    fn get_supported_controls(&self) -> ddc_ci::Result<String> {
        let mut caps = self
            .get_capabilities()
            .map_err(|err| ddc_ci::Error::System(Box::new(err)))?;

        for byte in &mut caps {
            if !byte.is_ascii() || *byte == 0 {
                *byte = b'?';
            }
        }

        caps.push(b'\0');

        Ok(CString::from_vec_with_nul(caps)
            .expect("Failed to convert capability string to CString")
            .into_string()
            .expect("Failed to convert capabilities to UTF-8 string"))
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
