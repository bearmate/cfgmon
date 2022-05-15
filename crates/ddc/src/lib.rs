use std::collections::BTreeMap;

pub use ddc_ci::CommandInterface;

mod sys;

pub type Error = ddc_ci::Error;
pub type Result<T> = ddc_ci::Result<T>;

pub struct Backend {
    backend: sys::Backend,
}

impl Backend {
    pub fn init() -> Backend {
        Backend {
            backend: sys::Backend::init(),
        }
    }

    pub fn name(&self) -> &'static str {
        self.backend.name()
    }

    pub fn monitors(&self) -> Result<impl Iterator<Item = Monitor>> {
        self.backend.monitors()
    }
}

pub use sys::Monitor;

impl Monitor {
    pub fn name(&self) -> String {
        self.mi().name()
    }
    pub fn details(&self) -> BTreeMap<String, String> {
        self.mi().details()
    }

    pub fn ci(&self) -> &dyn CommandInterface {
        self.mi().ci()
    }
}
