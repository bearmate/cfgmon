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

/// Value for a VCP command
pub type VcpValue = u16;

#[derive(Debug)]
pub enum VcpCodeType {
    SetParameter,
    Momentary,
}

#[derive(Debug)]
pub struct VcpFeatureReply {
    pub code_type: VcpCodeType,
    pub maximum_value: VcpValue,
    pub current_value: VcpValue,
}

#[derive(Debug)]
pub enum SyncPolarity {
    Positive,
    Negative,
}

#[derive(Debug)]
pub struct TimingMessage {
    pub sync_freq_out_of_range: bool,
    pub unstable_count: bool,
    pub horizontal_sync_polarity: SyncPolarity,
    pub vertical_sync_polarity: SyncPolarity,
    pub horizontal_frequency: u16,
    pub vertical_frequency: u16,
}

pub trait CommandInterface {
    /// Receive information about a VCP feature
    ///
    /// This provides information about the current value, maximum value as well
    /// as how the value is interpreted.
    ///
    /// If the feature code is not supported, ``None`` is returned instead.
    fn get_vcp_feature(&self, code: VcpCode) -> Result<Option<VcpFeatureReply>>;

    /// Set a VCP feature to a new value
    fn set_vcp_feature(&self, code: VcpCode, value: VcpValue) -> Result<()>;

    /// Save the current adjustments to non-volatile inside the display.
    fn save_current_settings(&self) -> Result<()>;

    /// Request the capabilities from the display.
    fn request_capabilities(&self) -> Result<Vec<u8>>;

    /// Receive a timing report for the currently operating video signal.
    fn get_timing_report(&self) -> Result<TimingMessage>;

    /// Read the value of a table VCP feature
    fn read_table(&self, code: VcpCode) -> Result<Vec<u8>>;

    /// Write the value of a table VCP feature
    fn write_table(&self, code: VcpCode, value: &[u8]) -> Result<()>;

    /// Query the EDID data
    fn get_edid_data(&self) -> Result<Vec<u8>>;
}
