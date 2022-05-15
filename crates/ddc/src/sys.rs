mod adl;
mod win32;

use std::{collections::BTreeMap, fmt::Debug};

use ddc_ci::CommandInterface;

use crate::Result;

pub trait MonitorInterface: CommandInterface + Debug {
    fn ci(&self) -> &dyn CommandInterface;
    fn name(&self) -> String;
    fn details(&self) -> BTreeMap<String, String>;
}

#[derive(Debug)]
pub enum Backend {
    Adl(adl::Backend),
    Win32(win32::Backend),
}

impl Backend {
    pub fn init() -> Self {
        if let Some(adl) = adl::Backend::init() {
            Backend::Adl(adl)
        } else {
            Backend::Win32(win32::Backend::init())
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Backend::Adl(_) => "AMD Display Library",
            Backend::Win32(_) => "Windows Monitor Configuration API",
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
