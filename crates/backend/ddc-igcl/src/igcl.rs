use std::{
    alloc::{Layout, alloc},
    fmt,
    sync::Arc,
};

use igcl_sys::{
    ControlLib, ctl_api_handle_t, ctl_device_adapter_handle_t, ctl_display_output_handle_t,
    ctl_init_args_t, ctl_result_t,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("A DLL load error has occured in the IGCL backend")]
    LoadError(#[from] libloading::Error),
    #[error("An IGCL error has occured in the IGCL backend")]
    IgclError(#[from] IgclError),
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Igcl {
    ctl: Arc<ControlLib>,
    api_handle: ctl_api_handle_t,
    api_description: ctl_init_args_t,
}

impl Igcl {
    pub fn init(path: &str) -> Result<Igcl> {
        unsafe {
            let ctl = ControlLib::new(path)?;

            let mut args = ctl_init_args_t::default();
            let mut api_handle = ctl_api_handle_t::default();
            ctl.ctlInit(&mut args, &mut api_handle).as_result()?;

            let igcl = Igcl {
                ctl: Arc::new(ctl),
                api_handle,
                api_description: args,
            };

            Ok(igcl)
        }
    }

    pub fn enumerate_devices(&self) -> Result<Vec<Adapter>> {
        unsafe {
            let mut count = 0;
            self.ctl
                .ctlEnumerateDevices(self.api_handle, &mut count, std::ptr::null_mut())
                .as_result()?;

            let layout = Layout::array::<ctl_device_adapter_handle_t>(count as usize)
                .expect("Failed to get layout for array allocation");
            let mem: *mut ctl_device_adapter_handle_t = alloc(layout).cast();

            self.ctl
                .ctlEnumerateDevices(self.api_handle, &mut count, mem)
                .as_result()?;

            let handles = Vec::from_raw_parts(mem, count as usize, count as usize);
            let adapters = handles
                .into_iter()
                .map(|handle| Adapter {
                    ctl: self.ctl.clone(),
                    adapter: handle,
                })
                .collect();

            Ok(adapters)
        }
    }
}

pub struct Adapter {
    ctl: Arc<ControlLib>,
    adapter: ctl_device_adapter_handle_t,
}

impl Adapter {
    pub fn enumerate_monitors(&self) -> Result<Vec<Display>> {
        unsafe {
            let mut count = 0;
            self.ctl
                .ctlEnumerateDisplayOutputs(self.adapter, &mut count, std::ptr::null_mut())
                .as_result()?;

            let layout = Layout::array::<ctl_display_output_handle_t>(count as usize)
                .expect("Failed to get layout for array allocation");
            let mem: *mut ctl_display_output_handle_t = alloc(layout).cast();

            self.ctl
                .ctlEnumerateDisplayOutputs(self.adapter, &mut count, mem)
                .as_result()?;

            let handles = Vec::from_raw_parts(mem, count as usize, count as usize);
            let displays = handles
                .into_iter()
                .map(|handle| Display {
                    ctl: self.ctl.clone(),
                    display: handle,
                })
                .collect();

            Ok(displays)
        }
    }
}

pub struct Display {
    ctl: Arc<ControlLib>,
    display: ctl_display_output_handle_t,
}

impl Drop for Igcl {
    fn drop(&mut self) {
        unsafe {
            self.ctl.ctlClose(self.api_handle);
        }
    }
}

#[derive(Debug)]
struct IgclError(ctl_result_t);

impl fmt::Display for IgclError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08x}", self.0.0)
    }
}

impl std::error::Error for IgclError {}

trait AsResult {
    fn as_result(&self) -> std::result::Result<(), Error>;
}

impl AsResult for ctl_result_t {
    fn as_result(&self) -> std::result::Result<(), Error> {
        match self.0 {
            0x0000..=0xFFFF => Ok(()),
            err => Err(Error::IgclError(IgclError(ctl_result_t(err)))),
        }
    }
}
