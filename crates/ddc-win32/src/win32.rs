use std::os::windows::prelude::*;

use std::ffi::OsString;

use windows::Win32::Devices::Display::{
    CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitor, GetCapabilitiesStringLength,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, GetTimingReport,
    GetVCPFeatureAndVCPFeatureReply, SaveCurrentSettings, SetVCPFeature, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

pub use windows::Win32::Devices::Display::{
    MC_MOMENTARY, MC_SET_PARAMETER, MC_TIMING_REPORT, MC_VCP_CODE_TYPE,
};

pub type Result<T> = windows::core::Result<T>;

pub fn get_display_monitors() -> Result<Vec<DisplayMonitor>> {
    unsafe extern "system" fn monitor_enum_proc(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let monitors: &mut Vec<DisplayMonitor> = std::mem::transmute(lparam);
        monitors.push(DisplayMonitor(monitor));
        true.into()
    }

    let mut monitors: Vec<DisplayMonitor> = Vec::new();

    unsafe {
        let lparam: LPARAM = std::mem::transmute(&mut monitors);
        EnumDisplayMonitors(None, std::ptr::null_mut(), Some(monitor_enum_proc), lparam).ok()?;
    }

    Ok(monitors)
}

#[derive(Debug)]
#[repr(transparent)]
pub struct DisplayMonitor(HMONITOR);

impl DisplayMonitor {
    pub fn physical_monitors(&self) -> Result<Vec<(PhysicalMonitor, OsString)>> {
        unsafe {
            let mut number = 0;
            BOOL(GetNumberOfPhysicalMonitorsFromHMONITOR(self.0, &mut number)).ok()?;

            let mut monitors = Vec::new();
            monitors.resize(number as usize, PHYSICAL_MONITOR::default());
            BOOL(GetPhysicalMonitorsFromHMONITOR(self.0, &mut monitors)).ok()?;

            let monitors = monitors
                .iter()
                .map(|monitor| {
                    let handle = monitor.hPhysicalMonitor;

                    let mut description = [0u16; 128];
                    let ptr = monitor as *const PHYSICAL_MONITOR as *const u8;
                    let ptr = ptr.offset(std::mem::size_of::<HANDLE>() as isize) as *const u16;
                    for i in 0..128 {
                        description[i] = ptr.offset(i as isize).read_unaligned();
                    }

                    let description = match description[..].iter().position(|c| *c == 0) {
                        Some(len) => OsString::from_wide(&description[0..len]),
                        None => OsString::from_wide(&description[0..]),
                    };

                    (PhysicalMonitor(handle), description)
                })
                .collect();

            Ok(monitors)
        }
    }
}

#[derive(Debug)]
#[repr(transparent)]
pub struct PhysicalMonitor(HANDLE);

impl Drop for PhysicalMonitor {
    fn drop(&mut self) {
        unsafe {
            BOOL(DestroyPhysicalMonitor(self.0))
                .ok()
                .expect("Failed to destroy physical monitor handle")
        }
    }
}

impl PhysicalMonitor {
    pub fn get_capabilities_string(&self) -> Result<Vec<u8>> {
        unsafe {
            let mut cap_str_len = 0;
            BOOL(GetCapabilitiesStringLength(self.0, &mut cap_str_len)).ok()?;

            let mut buffer = vec![0; cap_str_len as usize];
            BOOL(CapabilitiesRequestAndCapabilitiesReply(self.0, &mut buffer)).ok()?;

            Ok(buffer)
        }
    }

    pub fn get_vcp_feature_and_vcp_feature_reply(
        &self,
        code: u8,
        code_type: Option<&mut MC_VCP_CODE_TYPE>,
        current_value: Option<&mut u32>,
        max_value: Option<&mut u32>,
    ) -> Result<()> {
        unsafe {
            BOOL(GetVCPFeatureAndVCPFeatureReply(
                self.0,
                code,
                code_type
                    .map(|ty| ty as *mut _)
                    .unwrap_or(std::ptr::null_mut()),
                current_value
                    .map(|val| val as *mut _)
                    .unwrap_or(std::ptr::null_mut()),
                max_value
                    .map(|val| val as *mut _)
                    .unwrap_or(std::ptr::null_mut()),
            ))
            .ok()
        }
    }

    pub fn set_vcp_feature(&self, code: u8, value: u32) -> Result<()> {
        unsafe { BOOL(SetVCPFeature(self.0, code, value)).ok() }
    }

    pub fn get_timing_report(&self) -> Result<MC_TIMING_REPORT> {
        unsafe {
            let mut report = MC_TIMING_REPORT::default();
            BOOL(GetTimingReport(self.0, &mut report)).ok()?;
            Ok(report)
        }
    }

    pub fn save_current_settings(&self) -> Result<()> {
        unsafe { BOOL(SaveCurrentSettings(self.0)).ok() }
    }
}
