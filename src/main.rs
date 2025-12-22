use anyhow::{anyhow, Context, Result};
use structopt::StructOpt;

use ddc::{Backend, BackendType, Monitor};

use cfgmon::{Capabilities, Database};

#[derive(Debug, StructOpt)]
#[structopt(name = "cfgmon", about = "Monitor Configuration Tool")]
struct CfgMonArgs {
    /// Backend for monitor access.
    ///
    /// If no backend is selected, cfgmon will attempt to chose the best one.
    ///
    /// Currently supported:
    /// - ADL (AMD Display Library)
    /// - IGCL (Intel Graphics Display Library)
    /// - Win32 (Windows Monitor Configuration API)
    #[structopt(short, long)]
    backend: Option<BackendType>,

    /// Print additional information about the used backend
    #[structopt(short, long)]
    verbose: bool,

    #[structopt(subcommand)]
    cmd: CfgMonCmd,
}

#[derive(Debug, StructOpt)]
enum CfgMonCmd {
    /// Get the current value of a VCP feature
    Get {
        #[structopt(flatten)]
        feature: VcpFeature,
    },
    /// Set the current value of a VCP feature
    Set {
        #[structopt(flatten)]
        feature: VcpFeature,

        /// Wait until the value can be read back
        #[structopt(short, long)]
        wait: bool,

        /// VCP feature code value
        #[structopt()]
        value: String,
    },
    /// List available monitors and VCP features
    List {
        /// Monitor name or index
        #[structopt(short, long)]
        monitor: Option<String>,
    },
}

#[derive(Debug, StructOpt)]
struct VcpFeature {
    /// Monitor name or index
    #[structopt(short, long)]
    monitor: String,
    /// VCP Feature name or code
    #[structopt(short, long)]
    feature: String,
    /// Force the usage of unknown commands and values
    #[structopt(long)]
    force: bool,
}

fn main() -> Result<()> {
    let CfgMonArgs {
        backend,
        verbose,
        cmd,
    } = CfgMonArgs::from_args();

    let cfgmon = CfgMon::init(backend, verbose)?;

    match cmd {
        CfgMonCmd::Get {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
        } => cfgmon.get(monitor, feature, force),
        CfgMonCmd::Set {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
            wait,
            value,
        } => cfgmon.set(monitor, feature, force, wait, value),
        CfgMonCmd::List {
            monitor: Some(monitor),
        } => cfgmon.list_vcps(monitor),
        CfgMonCmd::List { monitor: None } => cfgmon.list_monitors(),
    }
}

struct CfgMon {
    backend: Backend,
    verbose: bool,
}

impl CfgMon {
    pub fn init(backend: Option<BackendType>, verbose: bool) -> Result<CfgMon> {
        let mon = CfgMon {
            backend: Backend::init(backend).context("Failed to initialize backend")?,
            verbose,
        };

        if mon.verbose {
            println!("Backend: {}", mon.backend.name());
            for (key, value) in mon.backend.info() {
                println!("- {key}: {value}");
            }
            println!("");
        }

        Ok(mon)
    }

    pub fn get(&self, monitor: String, feature: String, force: bool) -> Result<()> {
        let (_, monitor) = self
            .get_monitor(&monitor)
            .context("Could not find monitor")?;

        let caps = monitor
            .ci()
            .request_capabilities()
            .context("Failed to get supported controls")?;

        let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
        let db = Database::new(caps.version().context("Missing MCCS version")?);

        let code = parse_num(&feature)
            .map(|num| num as u8)
            .or_else(|| caps.find(&feature, Some(&db)))
            .context("Could not identify command code")?;

        if !caps.supports(code) && !force {
            return Err(anyhow!(
                "Code is not supported for Monitor. Use '--force' to skip code support checks."
            ));
        }

        let value = monitor
            .ci()
            .get_vcp_feature(code)
            .context("Failed to get current command value")?
            .context("Command value is not supported")?
            .current_value;

        let name = format!("0x{:02X}", code);
        let name = db.get_name(code).unwrap_or(&name);

        println!("{}: 0x{:02X}", name, value);

        Ok(())
    }

    fn set(
        &self,
        monitor: String,
        feature: String,
        force: bool,
        wait: bool,
        value: String,
    ) -> Result<()> {
        let (_, monitor) = self
            .get_monitor(&monitor)
            .context("Could not find monitor")?;

        let caps = monitor
            .ci()
            .request_capabilities()
            .context("Failed to get supported controls")?;

        let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
        let db = Database::new(caps.version().context("Missing MCCS version")?);

        let code = parse_num(&feature)
            .map(|num| num as u8)
            .or_else(|| caps.find(&feature, Some(&db)))
            .context("Could not interpret command code")?;

        if !caps.supports(code) && !force {
            return Err(anyhow!(
                "Code is not supported for Monitor. Use '--force' to skip code support checks."
            ));
        }

        let value = parse_num(&value)
            .map(|num| num as u16)
            .or_else(|| caps.find_value(code, &value, Some(&db)))
            .context("Could not interpret command value")?;

        monitor
            .ci()
            .set_vcp_feature(code, value)
            .context("Failed to set current command value")?;

        if wait {
            eprintln!("Waiting for value to be updated");

            loop {
                let current = match monitor.ci().get_vcp_feature(code) {
                    Ok(Some(reply)) => reply.current_value,
                    Err(_) => continue,
                    Ok(None) => return Err(anyhow!("Command value cannot be read")),
                };

                if current == value {
                    break;
                }
            }
        }

        let name = format!("0x{:02X}", code);
        let name = db.get_name(code).unwrap_or(&name);

        println!("{}: 0x{:02X}", name, value);

        Ok(())
    }

    fn list_monitors(&self) -> Result<()> {
        for (index, monitor) in self.backend.monitors()?.enumerate() {
            println!("Display {}: {}", index, monitor.name());

            if self.verbose {
                display_adapter_details(&monitor);
            }

            let caps = if let Ok(caps) = monitor.ci().request_capabilities() {
                caps
            } else {
                println!("- DDC/CI: not supported");
                continue;
            };

            let caps =
                Capabilities::parse(&caps).context("Capability string could not be parsed")?;

            display_monitor_capabilities(&caps);

            println!("");
        }

        Ok(())
    }

    fn list_vcps(&self, monitor: String) -> Result<()> {
        let (index, monitor) = self
            .get_monitor(&monitor)
            .context("Could not find monitor")?;

        println!("Display {}: {}", index, monitor.name());

        if self.verbose {
            display_adapter_details(&monitor);
        }

        let caps = monitor
            .ci()
            .request_capabilities()
            .context("Failed to get supported controls. DDC/CI probably not suported.")?;

        let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
        let db = Database::new(caps.version().context("Missing MCCS version")?);

        display_monitor_capabilities(&caps);

        println!("- VCP Features:");

        for code in caps.vcps() {
            let name = db.get_name(code).unwrap_or_else(|| {
                if code >= 0xE0 {
                    "[Manufacturer Specific]"
                } else {
                    "[Unknown]"
                }
            });
            println!("|-- 0x{:02X}: {}", code, name);
        }

        Ok(())
    }

    fn get_monitor(&self, id: &str) -> Option<(usize, Monitor)> {
        let monitors: Vec<Monitor> = self.backend.monitors().ok()?.collect();
        let mut index = None;

        for (i, monitor) in monitors.iter().enumerate() {
            if monitor.name().to_lowercase() == id.to_lowercase() {
                index = Some(i);
                break;
            }
        }

        if index.is_none() {
            if let Some(i) = parse_num(id) {
                index = Some(i as usize);
            }
        }

        index
            .map(|index| monitors.into_iter().nth(index).map(|mon| (index, mon)))
            .flatten()
    }
}

fn display_adapter_details(monitor: &Monitor) {
    println!("- Adapter:");
    for (key, value) in monitor.adapter_details() {
        println!("|-- {}: {}", key, value);
    }
}

fn display_monitor_capabilities(caps: &Capabilities) {
    if let Some(version) = caps.version() {
        println!("- DDC/CI: MCCS Version {}", version);
    } else {
        println!("- DDC/CI: MCCS Version Unknown");
    }

    if let Some(protocol) = caps.protocol() {
        println!("- Protocol: {}", protocol);
    }
    if let Some(model) = caps.model() {
        println!("- Model: {}", model);
    }
    if let Some(ms_whql) = caps.ms_whql() {
        println!("- Microsoft Windows Hardware Quality Lab Test: {}", ms_whql);
    }

    println!("- Commands: {}", caps.cmds_as_string());
    println!("- Features: {}", caps.vcps_as_string());
}

fn parse_num(s: &str) -> Option<usize> {
    let s = s.trim();
    if s.starts_with("0x") || s.starts_with("0X") {
        usize::from_str_radix(&s[2..], 16).ok()
    } else {
        s.parse().ok()
    }
}
