use std::ffi::CString;

use windows::Win32::Foundation::{FARPROC, HINSTANCE};
use windows::Win32::System::LibraryLoader::{FreeLibrary, GetProcAddress, LoadLibraryA};
use windows::core::PCSTR;

pub type Error = windows::core::Error;
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct DynamicLibrary(HINSTANCE);

impl DynamicLibrary {
    pub fn load(filename: &str) -> Result<DynamicLibrary> {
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
