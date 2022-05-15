use std::ffi::{CString, OsStr, OsString};
use std::os::windows::prelude::*;

use ddc_ci::{CommandInterface, Result, VcpCode};

use windows::Win32::Devices::Display::{
    CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitor, GetCapabilitiesStringLength,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR,
    GetVCPFeatureAndVCPFeatureReply, SetVCPFeature, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

#[derive(Debug)]
struct SystemError(windows::core::Error);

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

fn get_display_monitors() -> windows::core::Result<Vec<DisplayMonitor>> {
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
struct DisplayMonitor(HMONITOR);

impl DisplayMonitor {
    fn physical_monitors(&self) -> windows::core::Result<Vec<Monitor>> {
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

                    Monitor {
                        monitor: PhysicalMonitor(handle),
                        description,
                    }
                })
                .collect();

            Ok(monitors)
        }
    }
}

#[derive(Debug)]
#[repr(transparent)]
struct PhysicalMonitor(HANDLE);

impl Drop for PhysicalMonitor {
    fn drop(&mut self) {
        unsafe {
            BOOL(DestroyPhysicalMonitor(self.0))
                .ok()
                .expect("Failed to destroy physical monitor handle")
        }
    }
}

#[derive(Debug)]
pub struct Monitor {
    monitor: PhysicalMonitor,
    description: OsString,
}

impl Monitor {
    fn handle(&self) -> HANDLE {
        self.monitor.0
    }

    pub fn description(&self) -> &OsStr {
        &self.description
    }
}

impl CommandInterface for Monitor {
    fn get_supported_controls(&self) -> Result<String> {
        let buffer = unsafe {
            let mut cap_str_len = 0;
            BOOL(GetCapabilitiesStringLength(self.handle(), &mut cap_str_len))
                .ok()
                .map_err(|err| SystemError(err))?;

            let mut buffer = vec![0; cap_str_len as usize];
            BOOL(CapabilitiesRequestAndCapabilitiesReply(
                self.handle(),
                &mut buffer,
            ))
            .ok()
            .map_err(|err| SystemError(err))?;

            buffer
        };

        Ok(CString::from_vec_with_nul(buffer)
            .expect("Monitor send invalid capability string")
            .into_string()
            .expect("Capability string is not valid UTF-8"))
    }

    fn get_max(&self, code: VcpCode) -> Result<u32> {
        let mut value = 0;

        unsafe {
            BOOL(GetVCPFeatureAndVCPFeatureReply(
                self.handle(),
                code,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut value,
            ))
            .ok()
            .map_err(|err| SystemError(err))?;
        }

        Ok(value)
    }

    fn get_possible(&self, _: VcpCode) -> Result<Vec<u32>> {
        Err(ddc_ci::Error::NotSupported(
            "Unable to query possible values in Win32",
        ))
    }

    fn get_current(&self, code: VcpCode) -> Result<u32> {
        let mut value = 0;

        unsafe {
            BOOL(GetVCPFeatureAndVCPFeatureReply(
                self.handle(),
                code,
                std::ptr::null_mut(),
                &mut value,
                std::ptr::null_mut(),
            ))
            .ok()
            .map_err(|err| SystemError(err))?;
        }

        Ok(value)
    }

    fn set_current(&self, code: VcpCode, value: u32) -> Result<()> {
        Ok(unsafe {
            BOOL(SetVCPFeature(self.handle(), code, value))
                .ok()
                .map_err(|err| SystemError(err))?;
        })
    }

    fn get_edid(&self) -> Result<Vec<u8>> {
        Err(ddc_ci::Error::NotSupported("Unable to get edid in Win32"))
    }

    fn get_control_relation(&self, _: VcpCode) -> Result<Vec<VcpCode>> {
        Err(ddc_ci::Error::NotSupported(
            "Unable to query control relations in Win32",
        ))
    }

    fn get_table(&self, _: VcpCode) -> Result<Vec<u8>> {
        Err(ddc_ci::Error::NotSupported(
            "Unable to get table VCP command values in Win32",
        ))
    }

    fn set_table(&self, _: u8, _: &[u32]) -> Result<()> {
        Err(ddc_ci::Error::NotSupported(
            "Unable to set table VCP command values in Win32",
        ))
    }
}

pub fn get_monitors() -> windows::core::Result<Vec<Monitor>> {
    let mut monitors = Vec::new();

    for display_monitor in get_display_monitors()? {
        for monitor in display_monitor.physical_monitors()? {
            monitors.push(monitor);
        }
    }

    Ok(monitors)
}
