use std::{
    alloc::{Layout, alloc},
    collections::BTreeMap,
    ffi::CStr,
    fmt,
    sync::Arc,
};

use igcl_sys::{
    _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_3D,
    _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_DISPLAY,
    _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_MEDIA, ControlLib,
    ctl_api_handle_t, ctl_device_adapter_handle_t, ctl_device_adapter_properties_t,
    ctl_device_type_t, ctl_display_output_handle_t, ctl_init_args_t, ctl_result_t,
};
use thiserror::Error;

const VERSION: u8 = 1; // TODO: what version to use?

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

impl fmt::Debug for Igcl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Igcl")
            .field("api_handle", &self.api_handle)
            .field("api_description", &self.api_description)
            .finish()
    }
}

impl Igcl {
    pub fn init(path: &str) -> Result<Igcl> {
        unsafe {
            let ctl = ControlLib::new(path)?;

            let mut args = ctl_init_args_t::default();
            args.Size = std::mem::size_of_val(&args) as u32;
            args.Version = VERSION;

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

    pub fn info(&self) -> Result<BTreeMap<String, String>> {
        let mut map = BTreeMap::new();
        map.insert(
            "version".to_string(),
            format!("{}", self.api_description.Version),
        );
        Ok(map)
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
                    _ctl: self.ctl.clone(),
                    display: handle,
                })
                .collect();

            Ok(displays)
        }
    }

    pub fn details(&self) -> BTreeMap<&'static str, String> {
        let mut props = ctl_device_adapter_properties_t::default();
        props.Size = std::mem::size_of_val(&props) as u32;
        props.Version = VERSION;
        props.pDeviceID = std::ptr::null_mut();
        props.device_id_size = 0;

        if unsafe {
            self.ctl
                .ctlGetDeviceProperties(self.adapter, &mut props)
                .as_result()
                .is_err()
        } {
            return BTreeMap::default();
        }

        let mut map = BTreeMap::new();

        let device_type = match props.device_type {
            ctl_device_type_t::CTL_DEVICE_TYPE_GRAPHICS => Some("Graphics"),
            ctl_device_type_t::CTL_DEVICE_TYPE_SYSTEM => Some("System"),
            _ => None,
        };
        if let Some(device_type) = device_type {
            map.insert("Type", device_type.to_string());
        }

        let mut supported_subfunctions = String::new();
        if check_bit(
            props.supported_subfunction_flags,
            _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_DISPLAY,
        ) {
            supported_subfunctions += "Display, ";
        }
        if check_bit(
            props.supported_subfunction_flags,
            _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_3D,
        ) {
            supported_subfunctions += "3D, ";
        }
        if check_bit(
            props.supported_subfunction_flags,
            _ctl_supported_functions_flag_t_CTL_SUPPORTED_FUNCTIONS_FLAG_MEDIA,
        ) {
            supported_subfunctions += "Media, ";
        }
        let supported_subfunctions = supported_subfunctions.strip_suffix(", ");

        if let Some(supported_subfunctions) = supported_subfunctions {
            map.insert("Supported Subfunctions", supported_subfunctions.to_string());
        }

        map.insert("Driver Version", format!("{}", props.driver_version));

        map.insert(
            "Firmware Version",
            format!(
                "{}.{}.{}",
                props.firmware_version.major_version,
                props.firmware_version.minor_version,
                props.firmware_version.build_number
            ),
        );

        map.insert("PCI Vendor ID", format!("0x{:08x}", props.pci_vendor_id));
        map.insert("PCI Device ID", format!("0x{:08x}", props.pci_device_id));
        map.insert("PCI Revision ID", format!("0x{:08x}", props.rev_id));
        map.insert(
            "Number of EUs per sub-slice",
            format!("{}", props.num_eus_per_sub_slice),
        );
        map.insert(
            "Number of sub-slices per slice",
            format!("{}", props.num_sub_slices_per_slice),
        );
        map.insert("Number of slices", format!("{}", props.num_slices));

        let name = unsafe { CStr::from_ptr(props.name.as_ptr()) };
        map.insert("Name", name.to_string_lossy().to_string());

        todo!()
    }
}

impl fmt::Debug for Adapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.adapter, f)
    }
}

pub struct Display {
    _ctl: Arc<ControlLib>,
    display: ctl_display_output_handle_t,
}

impl Display {
    pub fn details(&self) -> BTreeMap<&'static str, String> {
        // TODO
        BTreeMap::new()
    }
}

impl Drop for Igcl {
    fn drop(&mut self) {
        unsafe {
            self.ctl.ctlClose(self.api_handle);
        }
    }
}

impl fmt::Debug for Display {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.display, f)
    }
}

#[derive(Debug)]
pub struct IgclError(ctl_result_t);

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

fn check_bit(value: u32, flag: i32) -> bool {
    let value: i32 = value.cast_signed();
    (value & flag) != 0
}
