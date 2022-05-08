use windows::Win32::Devices::Display::{
    CapabilitiesRequestAndCapabilitiesReply, DestroyPhysicalMonitors, GetCapabilitiesStringLength,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, SetVCPFeature,
    PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, HANDLE, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

use std::ffi::{CString, OsString};
use std::os::windows::prelude::OsStringExt;
use std::{mem, ptr};

#[derive(Debug)]
pub struct DisplayMonitor(HMONITOR);

impl DisplayMonitor {
    pub fn phyiscal_monitors(&self) -> PhysicalMonitorList {
        unsafe {
            let mut number = 0;
            BOOL(GetNumberOfPhysicalMonitorsFromHMONITOR(self.0, &mut number))
                .ok()
                .unwrap();

            let mut monitors = Vec::new();
            monitors.resize(number as usize, PHYSICAL_MONITOR::default());
            BOOL(GetPhysicalMonitorsFromHMONITOR(self.0, &mut monitors))
                .ok()
                .unwrap();

            PhysicalMonitorList(monitors)
        }
    }

    pub fn enumerate() -> Vec<DisplayMonitor> {
        let mut monitors: Vec<DisplayMonitor> = Vec::new();

        unsafe {
            let lparam: LPARAM = mem::transmute(&mut monitors);
            EnumDisplayMonitors(None, ptr::null_mut(), Some(Self::monitor_enum_proc), lparam)
                .ok()
                .unwrap();
        }

        monitors
    }

    unsafe extern "system" fn monitor_enum_proc(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let monitors: &mut Vec<DisplayMonitor> = mem::transmute(lparam);
        monitors.push(DisplayMonitor(monitor));
        true.into()
    }
}

pub struct PhysicalMonitorList(Vec<PHYSICAL_MONITOR>);

impl PhysicalMonitorList {
    pub fn iter(&self) -> impl Iterator<Item = PhysicalMonitor> {
        self.0.iter().map(|mon| PhysicalMonitor(mon))
    }
}

impl Drop for PhysicalMonitorList {
    fn drop(&mut self) {
        unsafe { BOOL(DestroyPhysicalMonitors(&self.0)).ok().unwrap() }
    }
}

pub struct PhysicalMonitor<'a>(&'a PHYSICAL_MONITOR);

impl<'a> PhysicalMonitor<'a> {
    pub fn description(&self) -> OsString {
        let mut description = [0u16; 128];
        unsafe {
            let ptr = self.0 as *const PHYSICAL_MONITOR as *const u8;
            let ptr = ptr.offset(mem::size_of::<HANDLE>() as isize) as *const u16;
            for i in 0..128 {
                description[i] = ptr.offset(i as isize).read_unaligned();
            }
        };

        match description[..].iter().position(|c| *c == 0) {
            Some(len) => OsString::from_wide(&description[0..len]),
            None => OsString::from_wide(&description[0..]),
        }
    }

    pub fn capability_string(&self) -> Option<String> {
        let mut cap_str_len = 0;
        unsafe {
            BOOL(GetCapabilitiesStringLength(
                self.0.hPhysicalMonitor,
                &mut cap_str_len,
            ))
            .ok()
            .ok()?;
        }

        let mut buffer = vec![0; cap_str_len as usize];
        unsafe {
            BOOL(CapabilitiesRequestAndCapabilitiesReply(
                self.0.hPhysicalMonitor,
                &mut buffer,
            ))
            .ok()
            .unwrap();
        }

        Some(
            CString::from_vec_with_nul(buffer)
                .unwrap()
                .into_string()
                .unwrap(),
        )
    }

    pub fn capabilities(&self) -> Option<MonitorCapabilities> {
        let caps = self.capability_string()?;
        let caps = mccs_caps::parse_capabilities(caps).unwrap();

        Some(MonitorCapabilities(caps))
    }

    pub fn set_vcp_feature(&self, feature: FeatureCode, value: u32) -> windows::core::Result<()> {
        unsafe { BOOL(SetVCPFeature(self.0.hPhysicalMonitor, feature, value)).ok() }
    }
}

#[derive(Debug)]
pub struct MonitorCapabilities(mccs::Capabilities);

pub use mccs::FeatureCode;
pub type Feature = mccs::VcpDescriptor;

impl MonitorCapabilities {
    pub fn protocol(&self) -> &str {
        match self.0.protocol {
            Some(mccs::Protocol::Display) => "Display",
            Some(mccs::Protocol::Monitor) => "Monitor",
            Some(mccs::Protocol::Unknown(ref s)) => &s,
            None => "None",
        }
    }

    pub fn display_type(&self) -> &str {
        match self.0.ty {
            Some(mccs::Type::Crt) => "CRT",
            Some(mccs::Type::Lcd) => "LCD",
            Some(mccs::Type::Led) => "LED",
            Some(mccs::Type::Unknown(ref s)) => &s,
            None => "None",
        }
    }

    pub fn model(&self) -> &str {
        self.0.model.as_deref().unwrap_or_default()
    }

    pub fn features(&self) -> impl Iterator<Item = (FeatureCode, &Feature)> {
        self.0
            .vcp_features
            .iter()
            .map(|(code, feature)| (*code, feature))
    }
}

#[derive(Debug)]
pub struct VcpDatabase(mccs_db::Database);

pub use mccs_db::Access as FeatureValueAccess;
pub use mccs_db::Descriptor as FeatureDescription;
pub use mccs_db::ValueType as FeatureValueType;

impl VcpDatabase {
    pub fn open(monitor: &MonitorCapabilities) -> VcpDatabase {
        let mut db = monitor
            .0
            .mccs_version
            .map(|ref version| mccs_db::Database::from_version(version))
            .unwrap_or_default();

        db.apply_capabilities(&monitor.0);

        VcpDatabase(db)
    }

    pub fn feature(&self, code: FeatureCode) -> Option<&FeatureDescription> {
        self.0.get(code)
    }
}
