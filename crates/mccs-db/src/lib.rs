use std::{collections::BTreeMap, io::Read};

use serde::{Deserialize, Serialize};

use mccs::Version;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VcpType {
    #[serde(rename = "ro")]
    ReadOnly,
    #[serde(rename = "wo")]
    WriteOnly,
    #[serde(rename = "rw")]
    ReadWrite,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub enum VcpFunction {
    #[serde(rename = "c")]
    Continuous,
    #[serde(rename = "nc")]
    NonContinuous,
    #[serde(rename = "t")]
    Table,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VcpCommand {
    pub code: u8,
    // pub versions: Vec<u8>,
    pub name: String,
    pub r#type: VcpType,
    pub function: VcpFunction,
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VcpDatabase(Vec<VcpCommand>);

#[derive(Debug)]
pub struct Database {
    version: Version,
    commands: BTreeMap<u8, VcpCommand>,
}

impl Database {
    pub fn new(version: Version) -> Database {
        let mut db = Database {
            version,
            commands: Default::default(),
        };
        let builtin_db = include_bytes!("../data/mccs.yaml");
        db.load(&builtin_db[..]).unwrap();
        db
    }

    pub fn load<R: Read>(&mut self, db: R) -> serde_yaml::Result<()> {
        let db: VcpDatabase = serde_yaml::from_reader(db)?;
        let _version = self.version.major * 10 + self.version.minor;

        for cmd in db.0 {
            // if !cmd.versions.contains(&version) {
            //     continue;
            // }

            self.commands.insert(cmd.code, cmd);
        }

        Ok(())
    }

    pub fn get(&self, code: u8) -> Option<&VcpCommand> {
        self.commands.get(&code)
    }
    pub fn find(&self, name: &str) -> Option<u8> {
        self.commands
            .iter()
            .find(|(_, cmd)| cmd.name.to_lowercase() == name.to_lowercase())
            .map(|(code, _)| *code)
    }
}
