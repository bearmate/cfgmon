use std::collections::BTreeMap;

pub use ddc_ci::*;

mod sys;

pub type Error = ddc_ci::Error;
pub type Result<T> = ddc_ci::Result<T>;

#[derive(Debug)]
pub struct Backend {
    backend: sys::Backend,
}

impl Backend {
    pub fn init(backend_type: Option<BackendType>) -> Result<Backend> {
        let backend = if let Some(backend_type) = backend_type {
            sys::Backend::init_backend(backend_type)?
        } else {
            sys::Backend::init()?
        };

        Ok(Backend { backend })
    }

    pub fn name(&self) -> &'static str {
        self.backend.name()
    }

    pub fn info(&self) -> BTreeMap<String, String> {
        self.backend.info().unwrap_or(BTreeMap::new())
    }

    pub fn monitors(&self) -> Result<impl Iterator<Item = Monitor>> {
        self.backend.monitors()
    }
}

pub use sys::BackendType;

pub use sys::Monitor;

impl Monitor {
    pub fn name(&self) -> String {
        self.mi().name()
    }
    pub fn adapter_details(&self) -> BTreeMap<&'static str, String> {
        self.mi().adapter_details()
    }
    pub fn monitor_details(&self) -> BTreeMap<&'static str, String> {
        self.mi().monitor_details()
    }

    pub fn ci(&self) -> &dyn CommandInterface {
        self.mi().ci()
    }
}
