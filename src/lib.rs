use std::collections::BTreeMap;

use ddc::{VcpCode, VcpValue};
use mccs::{self, Protocol, Version};

fn str_eq_lc(lhs: &str, rhs: &str) -> bool {
    let mut lhs = lhs.chars();
    let mut rhs = rhs.chars();

    loop {
        let lhs = lhs.next();
        let rhs = rhs.next();

        let (mut lhs, mut rhs) = match (lhs, rhs) {
            (Some(lhs), Some(rhs)) => (lhs.to_lowercase(), rhs.to_lowercase()),
            (None, None) => break,
            _ => return false,
        };

        loop {
            let lhs = lhs.next();
            let rhs = rhs.next();

            match (lhs, rhs) {
                (Some(lhs), Some(rhs)) if lhs == rhs => continue,
                (None, None) => break,
                _ => return false,
            }
        }
    }

    true
}

#[derive(Debug)]
pub struct Capabilities {
    caps: mccs::Capabilities,
    vcps: Vec<VcpCode>,
}

impl Capabilities {
    pub fn parse(caps: &[u8]) -> std::io::Result<Self> {
        let caps = mccs::caps::parse_capabilities(caps)?;

        let mut vcps = Vec::new();

        for cmd in &caps.commands {
            if !vcps.contains(cmd) {
                vcps.push(*cmd)
            }
        }

        for (vcp, _) in &caps.vcp_features {
            if !vcps.contains(vcp) {
                vcps.push(*vcp)
            }
        }

        vcps.sort();

        Ok(Capabilities { caps, vcps })
    }

    pub fn version(&self) -> Option<Version> {
        self.caps.mccs_version
    }

    pub fn vcps<'a>(&'a self) -> impl Iterator<Item = VcpCode> + 'a {
        self.vcps.iter().map(|vcp| *vcp)
    }

    pub fn find(&self, feature: &str, db: Option<&Database>) -> Option<VcpCode> {
        let mut vcp = self
            .caps
            .vcp_features
            .iter()
            .find(|(_, vcp)| {
                vcp.name
                    .as_deref()
                    .map(|name| str_eq_lc(name, feature))
                    .unwrap_or(false)
            })
            .map(|(&code, _)| code);

        if vcp.is_none() {
            if let Some(db) = db {
                vcp = self.vcps().find_map(|vcp| {
                    let name = db.get_name(vcp)?;
                    str_eq_lc(name, feature).then_some(vcp)
                });
            }
        }

        vcp
    }

    pub fn find_value(
        &self,
        code: VcpCode,
        value: &str,
        db: Option<&Database>,
    ) -> Option<VcpValue> {
        let mut val = self
            .caps
            .vcp_features
            .get(&code)
            .map(|vcp| {
                vcp.values
                    .iter()
                    .filter_map(|(value, name)| Some((value, name.as_deref()?)))
                    .find(|(_, name)| str_eq_lc(name, value))
                    .map(|(&value, _)| value as u16)
            })
            .flatten();

        if val.is_none() {
            if let Some(db) = db {
                val = self.vcps().find_map(|code| {
                    let values = db.get_values(code)?;
                    let mut values = values
                        .iter()
                        .filter_map(|(&value, name)| Some((value, name.as_deref()?)));

                    values.find_map(|(val, name)| str_eq_lc(name, value).then_some(val as u16))
                });
            }
        }

        val
    }

    pub fn supports(&self, code: VcpCode) -> bool {
        self.caps.commands.contains(&code) || self.caps.vcp_features.contains_key(&code)
    }

    pub fn protocol(&self) -> Option<&Protocol> {
        self.caps.protocol.as_ref()
    }
    pub fn model(&self) -> Option<&str> {
        self.caps.model.as_deref()
    }
    pub fn ms_whql(&self) -> Option<bool> {
        self.caps.ms_whql.map(|val| val != 0)
    }
}

#[derive(Debug)]
pub struct Database {
    db: mccs::db::Database,
}

impl Database {
    pub fn new(version: Version) -> Self {
        Database {
            // db: mccs::db::Database::from_version(&version),
            db: mccs::db::Database::new(version),
        }
    }

    pub fn get_name(&self, code: VcpCode) -> Option<&str> {
        // self.db.get(code).map(|vcp| vcp.name.as_deref()).flatten()

        self.db.get(code).map(|vcp| vcp.name.as_str())
    }

    pub fn get_values(&self, _code: VcpCode) -> Option<&BTreeMap<u8, Option<String>>> {
        // self.db
        //     .get(code)
        //     .map(|vcp| match vcp.ty {
        //         mccs::db::ValueType::Unknown => None,
        //         mccs::db::ValueType::Continuous { interpretation: _ } => None,
        //         mccs::db::ValueType::NonContinuous {
        //             ref values,
        //             interpretation: _,
        //         } => Some(values),
        //         mccs::db::ValueType::Table { interpretation: _ } => None,
        //     })
        //     .flatten()

        None
    }
}
