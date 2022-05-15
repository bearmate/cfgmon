use std::ffi::CString;

use windows::core::PCSTR;
use windows::Win32::Foundation::{FARPROC, HINSTANCE};
use windows::Win32::System::LibraryLoader::{FreeLibrary, GetProcAddress, LoadLibraryA};

#[derive(Debug)]
pub struct DynamicLibrary(HINSTANCE);

impl DynamicLibrary {
    pub fn load(filename: &str) -> windows::core::Result<DynamicLibrary> {
        let filename = CString::new(filename).expect("Invalid library filename");
        let filename = PCSTR(filename.as_ptr() as _);

        unsafe { LoadLibraryA(filename).map(|module| DynamicLibrary(module)) }
    }

    pub fn get_proc_address(&self, procname: &str) -> FARPROC {
        let procname = CString::new(procname).expect("Invalid library filename");
        let procname = PCSTR(procname.as_ptr() as _);

        unsafe { GetProcAddress(self.0, procname) }
    }
}

impl Drop for DynamicLibrary {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}
