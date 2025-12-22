mod adl;
mod igcl;
mod win32;

use std::{collections::BTreeMap, fmt::Debug, str::FromStr};

use ddc_ci::CommandInterface;

use crate::Result;

pub trait MonitorInterface: CommandInterface + Debug {
    fn ci(&self) -> &dyn CommandInterface;
    fn name(&self) -> String;

    fn adapter_details(&self) -> BTreeMap<&'static str, String> {
        BTreeMap::new()
    }
    fn monitor_details(&self) -> BTreeMap<&'static str, String> {
        BTreeMap::new()
    }
}

#[derive(Debug)]
pub enum BackendType {
    Adl,
    Igcl,
    Win32,
}

impl FromStr for BackendType {
    type Err = String;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        let backend = s.to_lowercase();

        match backend.as_str() {
            "adl" | "amd" | "amd display" | "amd display library" => Ok(BackendType::Adl),
            "igcl" | "intel" | "intel graphics" | "intel graphics control library" => {
                Ok(BackendType::Igcl)
            }
            "win" | "win32" | "windows" | "windows api" => Ok(BackendType::Win32),
            _ => Err(format!("Unknown Backend Type: {}", s)),
        }
    }
}

#[derive(Debug)]
pub enum Backend {
    Adl(adl::Backend),
    Igcl(igcl::Backend),
    Win32(win32::Backend),
}

impl Backend {
    pub fn init() -> Result<Self> {
        Self::init_backend(BackendType::Adl).or_else(|_| Self::init_backend(BackendType::Win32))
    }

    pub fn init_backend(backend_type: BackendType) -> Result<Self> {
        match backend_type {
            BackendType::Adl => Ok(Backend::Adl(adl::Backend::init()?)),
            BackendType::Igcl => Ok(Backend::Igcl(igcl::Backend::init()?)),
            BackendType::Win32 => Ok(Backend::Win32(win32::Backend::init()?)),
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Backend::Adl(_) => "AMD Display Library",
            Backend::Igcl(_) => "Intel Graphics Control Library",
            Backend::Win32(_) => "Windows Monitor Configuration API",
        }
    }

    pub fn info(&self) -> Result<BTreeMap<String, String>> {
        match self {
            Backend::Adl(backend) => backend.info(),
            Backend::Igcl(backend) => backend.info(),
            Backend::Win32(backend) => backend.info(),
        }
    }

    pub fn monitors(&self) -> Result<impl Iterator<Item = Monitor>> {
        match self {
            Backend::Adl(backend) => backend.monitors().map(|monitors| {
                monitors
                    .into_iter()
                    .map(|mon| Monitor(Box::new(mon)))
                    .collect::<Vec<_>>()
                    .into_iter()
            }),
            Backend::Igcl(backend) => backend.monitors().map(|monitors| {
                monitors
                    .into_iter()
                    .map(|mon| Monitor(Box::new(mon)))
                    .collect::<Vec<_>>()
                    .into_iter()
            }),
            Backend::Win32(backend) => backend.monitors().map(|monitors| {
                monitors
                    .into_iter()
                    .map(|mon| Monitor(Box::new(mon)))
                    .collect::<Vec<_>>()
                    .into_iter()
            }),
        }
    }
}

#[derive(Debug)]
pub struct Monitor(Box<dyn MonitorInterface>);

impl Monitor {
    pub(crate) fn mi(&self) -> &dyn MonitorInterface {
        &*self.0
    }
}
