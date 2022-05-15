use mccs_caps::parse_capabilities;

use crate::{Protocol, Version};

use std::io::Result;

#[derive(Debug)]
pub struct Capabilities {
    caps: mccs_sys::Capabilities,
}

impl Capabilities {
    pub fn parse(caps: &str) -> Result<Capabilities> {
        let caps = parse_capabilities(caps)?;
        Ok(Capabilities { caps })
    }
    pub fn protocol(&self) -> Option<Protocol> {
        self.caps.protocol.clone()
    }
    pub fn model(&self) -> Option<&str> {
        self.caps.model.as_deref()
    }
    pub fn ms_whql(&self) -> Option<bool> {
        self.caps.ms_whql.map(|val| val != 0)
    }
    pub fn version(&self) -> Option<Version> {
        self.caps.mccs_version.clone()
    }

    pub fn commands(&self) -> impl Iterator<Item = &u8> {
        self.caps.commands.iter()
    }
    pub fn supports(&self, code: u8) -> bool {
        self.caps.commands.contains(&code)
    }
    pub fn find(&self, name: &str) -> Option<u8> {
        self.caps
            .vcp_features
            .iter()
            .find(|(_, vcp)| {
                vcp.name.as_ref().map(|s| s.to_lowercase()) == Some(name.to_lowercase())
            })
            .map(|(code, _)| *code)
    }
    pub fn find_value(&self, code: u8, value: &str) -> Option<u8> {
        let code = self.caps.vcp_features.get(&code)?;
        code.values
            .iter()
            .find(|(_, name)| name.as_ref().map(|s| s.to_lowercase()) == Some(value.to_lowercase()))
            .map(|(val, _)| *val)
    }
}
