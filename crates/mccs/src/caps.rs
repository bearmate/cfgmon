use std::collections::BTreeMap;

use mccs_caps::parse_capabilities;

use crate::{Protocol, Type, VcpCode, VcpValue, Version};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Failed to parse capability string")]
    ParseError(#[from] std::io::Error),
    #[error("Required field is missing in capability string: {0}")]
    MissingField(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub struct ValueInfo {
    pub name: Option<String>,
}

#[derive(Debug)]
pub struct VcpInfo {
    pub name: Option<String>,
    pub values: BTreeMap<VcpValue, ValueInfo>,
}

#[derive(Debug)]
pub struct Capabilities {
    pub protocol: Protocol,
    pub r#type: Type,
    pub commands: Vec<VcpCode>,
    pub version: Version,
    pub vcps: BTreeMap<VcpCode, VcpInfo>,
}

impl Capabilities {
    pub fn parse(caps: &[u8]) -> Result<Capabilities> {
        let caps = parse_capabilities(caps)?;

        let protocol = caps.protocol.ok_or(Error::MissingField("prot"))?;
        let r#type = caps.ty.ok_or(Error::MissingField("type"))?;
        let commands = caps.commands;
        let version = caps.mccs_version.ok_or(Error::MissingField("version"))?;
        let vcps = caps
            .vcp_features
            .into_iter()
            .map(|(code, descr)| {
                let info = VcpInfo {
                    name: descr.name,
                    values: descr
                        .values
                        .into_iter()
                        .map(|(value, name)| (value as u16, ValueInfo { name }))
                        .collect(),
                };
                (code, info)
            })
            .collect();

        Ok(Capabilities {
            protocol,
            r#type,
            commands,
            version,
            vcps,
        })
    }
}
