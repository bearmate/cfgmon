use std::mem::transmute;
use std::num::NonZeroI32;
use std::os::raw::*;

use adl_sys::{ADLDisplayEDIDData, ADLDisplayInfo, LPAdapterInfo, ADL_MAIN_MALLOC_CALLBACK};
use adl_sys::{ADL_DDC_OPTION_SENDTOIMMEDIATEDEVICE, ADL_DDC_OPTION_SWITCHDDC2};

pub use adl_sys::ADLDisplayEDIDData as EdidData;
pub use adl_sys::ADLDisplayInfo as DisplayInfo;
pub use adl_sys::AdapterInfo;

use dll::DynamicLibrary;

#[derive(Debug)]
#[repr(transparent)]
pub struct AdlError(NonZeroI32);

impl AdlError {
    pub fn is_err(&self) -> bool {
        self.0.get() < 0
    }
    pub fn is_ok(&self) -> bool {
        self.0.get() > 0
    }

    pub fn needs_mode_change(&self) -> bool {
        self.0.get() as u32 == adl_sys::ADL_OK_MODE_CHANGE
    }
    pub fn needs_restart(&self) -> bool {
        self.0.get() as u32 == adl_sys::ADL_OK_RESTART
    }
    pub fn has_warnings(&self) -> bool {
        self.0.get() as u32 == adl_sys::ADL_OK_WARNING
    }

    pub fn name(&self) -> Option<&'static str> {
        Some(match self.0.get() {
            adl_sys::ADL_ERR => "ADL_ERR",
            adl_sys::ADL_ERR_CALL_TO_INCOMPATIABLE_DRIVER => "ADL_ERR_CALL_TO_INCOMPATIABLE_DRIVER",
            adl_sys::ADL_ERR_DISABLED_ADAPTER => "ADL_ERR_DISABLED_ADAPTER",
            adl_sys::ADL_ERR_INVALID_ADL_IDX => "ADL_ERR_INVALID_ADL_IDX",
            adl_sys::ADL_ERR_INVALID_CALLBACK => "ADL_ERR_INVALID_CALLBACK",
            adl_sys::ADL_ERR_INVALID_CONTROLLER_IDX => "ADL_ERR_INVALID_CONTROLLER_IDX",
            adl_sys::ADL_ERR_INVALID_DIPLAY_IDX => "ADL_ERR_INVALID_DIPLAY_IDX",
            adl_sys::ADL_ERR_INVALID_PARAM => "ADL_ERR_INVALID_PARAM",
            adl_sys::ADL_ERR_INVALID_PARAM_SIZE => "ADL_ERR_INVALID_PARAM_SIZE",
            adl_sys::ADL_ERR_NO_XDISPLAY => "ADL_ERR_NO_XDISPLAY",
            adl_sys::ADL_ERR_NOT_INIT => "ADL_ERR_NOT_INIT",
            adl_sys::ADL_ERR_NOT_SUPPORTED => "ADL_ERR_NOT_SUPPORTED",
            adl_sys::ADL_ERR_NULL_POINTER => "ADL_ERR_NULL_POINTER",
            adl_sys::ADL_ERR_RESOURCE_CONFLICT => "ADL_ERR_RESOURCE_CONFLICT",
            adl_sys::ADL_ERR_SET_INCOMPLETE => "ADL_ERR_SET_INCOMPLETE",
            err => match err as u32 {
                adl_sys::ADL_OK_MODE_CHANGE => "ADL_OK_MODE_CHANGE",
                adl_sys::ADL_OK_RESTART => "ADL_OK_RESTART",
                adl_sys::ADL_OK_WAIT => "ADL_OK_WAIT",
                adl_sys::ADL_OK_WARNING => "ADL_OK_WARNING",
                _ => return None,
            },
        })
    }

    pub fn description(&self) -> &'static str {
        match self.0.get() {
            adl_sys::ADL_ERR => {
                "Generic Error. Most likely one or more of the Escape calls to the driver failed!"
            }
            adl_sys::ADL_ERR_CALL_TO_INCOMPATIABLE_DRIVER => {
                "Escape call failed becuse of incompatiable driver found in driver store."
            }
            adl_sys::ADL_ERR_DISABLED_ADAPTER => "Call can't be made due to disabled adapter.",
            adl_sys::ADL_ERR_INVALID_ADL_IDX => "Invalid ADL index passed.",
            adl_sys::ADL_ERR_INVALID_CALLBACK => "Invalid Callback.",
            adl_sys::ADL_ERR_INVALID_CONTROLLER_IDX => "Invalid controller index passed.",
            adl_sys::ADL_ERR_INVALID_DIPLAY_IDX => "Invalid display index passed.",
            adl_sys::ADL_ERR_INVALID_PARAM => "One of the parameter passed is invalid.",
            adl_sys::ADL_ERR_INVALID_PARAM_SIZE => "One of the parameter size is invalid.",
            adl_sys::ADL_ERR_NO_XDISPLAY => {
                "There's no Linux XDisplay in Linux Console environment."
            }
            adl_sys::ADL_ERR_NOT_INIT => "ADL not initialized.",
            adl_sys::ADL_ERR_NOT_SUPPORTED => "Function not supported by the driver.",
            adl_sys::ADL_ERR_NULL_POINTER => "Null Pointer error.",
            adl_sys::ADL_ERR_RESOURCE_CONFLICT => "Display Resource conflict.",
            adl_sys::ADL_ERR_SET_INCOMPLETE => "",
            err => match err as u32 {
                adl_sys::ADL_OK_MODE_CHANGE => "All OK but need mode change.",
                adl_sys::ADL_OK_RESTART => "All OK, but need restart.",
                adl_sys::ADL_OK_WAIT => "",
                adl_sys::ADL_OK_WARNING => "All OK, but with warning.",
                _ => return "",
            },
        }
    }
}

impl std::fmt::Display for AdlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(name) = self.name() {
            write!(f, "{}: ", name)?;
        } else {
            write!(f, "{:08x}: ", self.0.get())?;
        }

        write!(f, "{}", self.description())
    }
}

impl std::error::Error for AdlError {}

pub type AdlResult<T> = std::result::Result<T, AdlError>;

#[allow(non_snake_case)]
struct AdlProcs {
    ADL_Main_Control_Create: unsafe extern "system" fn(
        callback: ADL_MAIN_MALLOC_CALLBACK,
        iEnumConnectedAdapters: c_int,
    ) -> AdlResult<()>,

    ADL_Main_Control_Destroy: unsafe extern "system" fn() -> AdlResult<()>,

    ADL_Adapter_NumberOfAdapters_Get:
        unsafe extern "system" fn(lpNumAdapters: *mut c_int) -> AdlResult<()>,

    ADL_Adapter_AdapterInfo_Get:
        unsafe extern "system" fn(lpInfo: LPAdapterInfo, iInputSize: c_int) -> AdlResult<()>,

    ADL_Display_DisplayInfo_Get: unsafe extern "system" fn(
        lAdapterIndex: c_int,
        lpNumDisplays: *mut c_int,
        lppInfo: *mut *mut ADLDisplayInfo,
        iForceDetect: c_int,
    ) -> AdlResult<()>,

    ADL_Display_EdidData_Get: unsafe extern "system" fn(
        lAdapterIndex: c_int,
        lDisplayIndex: c_int,
        lpEDIDData: *mut ADLDisplayEDIDData,
    ) -> AdlResult<()>,

    ADL_Display_DDCBlockAccess_Get: unsafe extern "system" fn(
        lAdapterIndex: c_int,
        lDisplayIndex: c_int,
        iOption: c_int,
        iCommandIndex: c_int,
        iSendMsgLen: c_int,
        lpucSendMsgBuf: *mut c_char,
        lpulRecvMsgLen: *mut c_int,
        lpucRecvMsgBuf: *mut c_char,
    ) -> AdlResult<()>,
}

impl std::fmt::Debug for AdlProcs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        #[allow(dead_code, non_snake_case)]
        #[derive(Debug)]
        struct Procs {
            ADL_Main_Control_Create: *const c_void,
            ADL_Main_Control_Destroy: *const c_void,
            ADL_Adapter_NumberOfAdapters_Get: *const c_void,
            ADL_Adapter_AdapterInfo_Get: *const c_void,
            ADL_Display_DisplayInfo_Get: *const c_void,
            ADL_Display_EdidData_Get: *const c_void,
            ADL_Display_DDCBlockAccess_Get: *const c_void,
        }
        let procs = Procs {
            ADL_Main_Control_Create: self.ADL_Main_Control_Create as _,
            ADL_Main_Control_Destroy: self.ADL_Main_Control_Destroy as _,
            ADL_Adapter_NumberOfAdapters_Get: self.ADL_Adapter_NumberOfAdapters_Get as _,
            ADL_Adapter_AdapterInfo_Get: self.ADL_Adapter_AdapterInfo_Get as _,
            ADL_Display_DisplayInfo_Get: self.ADL_Display_DisplayInfo_Get as _,
            ADL_Display_EdidData_Get: self.ADL_Display_EdidData_Get as _,
            ADL_Display_DDCBlockAccess_Get: self.ADL_Display_DDCBlockAccess_Get as _,
        };

        std::fmt::Debug::fmt(&procs, f)
    }
}

impl AdlProcs {
    fn new(library: &DynamicLibrary) -> Option<AdlProcs> {
        unsafe {
            Some(AdlProcs {
                ADL_Main_Control_Create: transmute(
                    library.get_proc_address("ADL_Main_Control_Create")?,
                ),
                ADL_Main_Control_Destroy: transmute(
                    library.get_proc_address("ADL_Main_Control_Destroy")?,
                ),
                ADL_Adapter_NumberOfAdapters_Get: transmute(
                    library.get_proc_address("ADL_Adapter_NumberOfAdapters_Get")?,
                ),
                ADL_Adapter_AdapterInfo_Get: transmute(
                    library.get_proc_address("ADL_Adapter_AdapterInfo_Get")?,
                ),
                ADL_Display_DisplayInfo_Get: transmute(
                    library.get_proc_address("ADL_Display_DisplayInfo_Get")?,
                ),
                ADL_Display_DDCBlockAccess_Get: transmute(
                    library.get_proc_address("ADL_Display_DDCBlockAccess_Get")?,
                ),
                ADL_Display_EdidData_Get: transmute(
                    library.get_proc_address("ADL_Display_EdidData_Get")?,
                ),
            })
        }
    }
}

#[derive(Debug)]
pub struct Adl {
    _library: DynamicLibrary,
    procs: AdlProcs,
}

impl Drop for Adl {
    fn drop(&mut self) {
        unsafe {
            (self.procs.ADL_Main_Control_Destroy)().expect("Failed to destroy ADL main control");
        }
    }
}

impl Adl {
    const ALIGN: usize = std::mem::align_of::<*mut c_void>();

    unsafe extern "C" fn adl_alloc(size: c_int) -> *mut c_void {
        let layout = std::alloc::Layout::from_size_align_unchecked(size as usize, Self::ALIGN);
        std::alloc::alloc(layout) as *mut c_void
    }
    unsafe extern "C" fn adl_free(ptr: *mut c_void, size: c_int) {
        let layout = std::alloc::Layout::from_size_align_unchecked(size as usize, Self::ALIGN);
        std::alloc::dealloc(ptr as _, layout);
    }

    pub fn init(library: DynamicLibrary) -> AdlResult<Adl> {
        let procs = AdlProcs::new(&library)
            .expect("Could not find correct ADL function in dynamic library");

        const DISPLAY_CURRENT_ADAPTERS: c_int = 1;

        unsafe {
            (procs.ADL_Main_Control_Create)(Some(Self::adl_alloc), DISPLAY_CURRENT_ADAPTERS)?;
        }

        Ok(Adl {
            _library: library,
            procs,
        })
    }

    pub fn get_number_of_adapters(&self) -> AdlResult<usize> {
        let mut num = 0;
        unsafe { (self.procs.ADL_Adapter_NumberOfAdapters_Get)(&mut num)? };
        Ok(num as usize)
    }

    pub fn get_adapter_info(&self, num: usize) -> AdlResult<Vec<AdapterInfo>> {
        let size = std::mem::size_of::<AdapterInfo>() as c_int;

        let mut infos = vec![AdapterInfo::default(); num as usize];

        unsafe {
            (self.procs.ADL_Adapter_AdapterInfo_Get)(infos.as_mut_ptr(), size * num as c_int)?
        };

        Ok(infos)
    }

    pub fn get_display_info(
        &self,
        adapter_index: usize,
        force_detection: bool,
    ) -> AdlResult<Vec<DisplayInfo>> {
        let mut num = 0;
        let mut infos = std::ptr::null_mut();
        let force_detection = if force_detection { 1 } else { 0 };
        unsafe {
            (self.procs.ADL_Display_DisplayInfo_Get)(
                adapter_index as c_int,
                &mut num,
                &mut infos,
                force_detection,
            )?
        };

        let mut display_infos = vec![ADLDisplayInfo::default(); num as usize];

        unsafe {
            for (src, dst) in std::slice::from_raw_parts(infos, num as usize)
                .iter()
                .zip(display_infos.iter_mut())
            {
                *dst = src.clone();
            }

            Self::adl_free(
                infos as *mut c_void,
                std::mem::size_of::<ADLDisplayInfo>() as c_int * num,
            );
        }

        Ok(display_infos)
    }

    pub fn get_ddc_block_access(
        &self,
        send_msg: &mut [u8],
        recv_buf: Option<&mut [u8]>,
        adapter_index: usize,
        display_index: usize,
    ) -> AdlResult<usize> {
        let adapter_index = adapter_index as c_int;
        let display_index = display_index as c_int;
        let option = (ADL_DDC_OPTION_SWITCHDDC2 | ADL_DDC_OPTION_SENDTOIMMEDIATEDEVICE) as i32;
        let command_index = 0;
        let send_len = send_msg.len() as c_int;
        let send_msg = send_msg.as_mut_ptr() as *mut c_char;
        let mut recv_len = recv_buf.as_ref().map(|buf| buf.len() as c_int).unwrap_or(0);
        let recv_buf = recv_buf
            .map(|buf| buf.as_mut_ptr() as *mut c_char)
            .unwrap_or(std::ptr::null_mut());

        unsafe {
            (self.procs.ADL_Display_DDCBlockAccess_Get)(
                adapter_index,
                display_index,
                option,
                command_index,
                send_len,
                send_msg,
                &mut recv_len,
                recv_buf,
            )?
        };

        Ok(recv_len as usize)
    }

    pub fn get_edid_data(&self, adapter_index: usize, display_index: usize) -> AdlResult<EdidData> {
        let mut edid_data = ADLDisplayEDIDData::default();
        unsafe {
            (self.procs.ADL_Display_EdidData_Get)(
                adapter_index as c_int,
                display_index as c_int,
                &mut edid_data,
            )?
        };
        Ok(edid_data)
    }
}
