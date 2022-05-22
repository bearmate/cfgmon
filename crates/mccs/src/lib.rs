// pub mod caps;
// pub mod db;
//
// pub type VcpCode = u8;
// pub type VcpValue = u16;
//
// pub use mccs_sys::Protocol;
// pub use mccs_sys::Type;
// pub use mccs_sys::Version;

pub use mccs_sys::*;

pub extern crate mccs_caps as caps;
pub extern crate mccs_db as db;
