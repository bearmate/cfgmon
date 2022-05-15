//! Display Data Channel Command Interface
//!
//! This library provides interface types for the Display Data Channel Command Interface (DDC/CI).

/// DDC/CI error
///
/// It distinguishes between features not supported by the backend and internal system errors.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("function not supported by backend: {0}")]
    NotSupported(&'static str),
    #[error("system error occured during DDC/CI operation")]
    System(#[from] Box<dyn std::error::Error + Send + Sync>),
    #[error("unknown DDC/CI error occured")]
    Unknown,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Code indentifying a VCP command
pub type VcpCode = u8;

/// The main interface type for DDC/CI
///
/// It defines access functions for the generalized host requests as defined in the MCCS
/// specification
pub trait CommandInterface {
    /// This request from the host must cause the display to respond with a
    /// “capability string” that defines supported VCP codes.
    fn get_supported_controls(&self) -> Result<String>;

    /// Requests the possible range of values of the VCP codes supported by the
    /// display device.
    ///
    /// The display responds with either the maximum possible value (in case of
    /// a continuous control) or the maximum number of different values of the
    /// control (in case of a non-continuous control).
    fn get_max(&self, code: VcpCode) -> Result<u32>;

    /// Requests the possible values of the non-continuous VCP codes supported
    /// by the display.
    ///
    /// The display responds with the supported values for the specified non-
    /// continuous VCP code.
    fn get_possible(&self, code: VcpCode) -> Result<Vec<u32>>;

    /// Requests the current value of the specified VCP code.
    ///
    /// The display responds with the current value of the specified VCP code.
    fn get_current(&self, code: VcpCode) -> Result<u32>;

    /// Sets the current values of the virtual controls supported by the display
    /// device.
    ///
    /// The display must overwrite the currently stored value of the specified
    /// VCP code with the new value supplied.
    fn set_current(&self, code: VcpCode, value: u32) -> Result<()>;

    /// This request is issued by the host to get the EDID information (in the
    /// binary format specified in the E-EDID standard) of the display.
    fn get_edid(&self) -> Result<Vec<u8>>;

    /// This request asks for the identification of any other VCP codes affected
    /// by the alteration of the control indicated by the VCP code.
    ///
    /// Required for cases where there is interaction between controls.
    fn get_control_relation(&self, code: VcpCode) -> Result<Vec<VcpCode>>;

    /// Requests that a block of data, specified by the control code, is transferred
    /// to the host
    fn get_table(&self, code: VcpCode) -> Result<Vec<u8>>;

    /// Transfers a block of data to the display, storage location is defined in the
    /// definition of the control code.
    fn set_table(&self, command: u8, value: &[u32]) -> Result<()>;
}
