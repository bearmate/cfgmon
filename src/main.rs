use anyhow::{anyhow, Context, Result};
use once_cell::sync::OnceCell;
use structopt::StructOpt;

use ddc::{Backend, BackendType, Monitor};

use cfgmon::{Capabilities, Database};

#[derive(Debug, StructOpt)]
#[structopt(name = "cfgmon", about = "Monitor Configuration Tool")]
struct CfgMon {
    /// Backend for monitor access.
    ///
    /// If no backend is selected, cfgmon will attempt to chose the best one.
    ///
    /// Currently supported: ADL (AMD Display Library), Win32 (Windows Monitor Configuration API)
    #[structopt(short, long)]
    backend: Option<BackendType>,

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

static BACKEND: OnceCell<Backend> = OnceCell::new();

fn main() -> Result<()> {
    let CfgMon { backend, cmd } = CfgMon::from_args();

    BACKEND
        .set(Backend::init(backend).context("Failed to initialize backend")?)
        .unwrap();

    match cmd {
        CfgMonCmd::Get {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
        } => cfgmon_get(monitor, feature, force),
        CfgMonCmd::Set {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
            wait,
            value,
        } => cfgmon_set(monitor, feature, force, wait, value),
        CfgMonCmd::List {
            monitor: Some(monitor),
        } => cfgmon_list_vcps(monitor),
        CfgMonCmd::List { monitor: None } => cfgmon_list_monitors(),
    }
}

fn cfgmon_get(monitor: String, feature: String, force: bool) -> Result<()> {
    let monitor = get_monitor(&monitor).context("Could not find monitor")?;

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

fn cfgmon_set(
    monitor: String,
    feature: String,
    force: bool,
    wait: bool,
    value: String,
) -> Result<()> {
    let monitor = get_monitor(&monitor).context("Could not find monitor")?;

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

fn display_monitor_details(monitor: &Monitor) {
    for (key, value) in monitor.details() {
        println!("- {}: {}", key, value);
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

fn cfgmon_list_monitors() -> Result<()> {
    for (index, monitor) in BACKEND.get().unwrap().monitors()?.enumerate() {
        println!("Display {}: {}", index, monitor.name());

        display_monitor_details(&monitor);

        let caps = if let Ok(caps) = monitor.ci().request_capabilities() {
            caps
        } else {
            println!("- DDC/CI: not supported");
            continue;
        };

        let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;

        display_monitor_capabilities(&caps);

        println!("");
    }

    Ok(())
}

fn cfgmon_list_vcps(monitor: String) -> Result<()> {
    let monitor = get_monitor(&monitor).context("Could not find monitor")?;

    display_monitor_details(&monitor);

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

fn get_monitor(id: &str) -> Option<Monitor> {
    let monitors: Vec<Monitor> = BACKEND.get().unwrap().monitors().ok()?.collect();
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

    index.map(|index| monitors.into_iter().nth(index)).flatten()
}

fn parse_num(s: &str) -> Option<usize> {
    let s = s.trim();
    if s.starts_with("0x") || s.starts_with("0X") {
        usize::from_str_radix(&s[2..], 16).ok()
    } else {
        s.parse().ok()
    }
}

// cfgmon list
//
// Display 0: XV272U
// - Adapter: AMD Radeon RX 6800
// - Adapter Display: \\.\DISPLAY1
// - Adapter Driver: \Registry\Machine\System\CurrentControlSet\Control\Video\{CDC2A0FD-25FE-11EC-9F6E-806E6F6E6963}\0000
// - Adapter PnP ID: PCI\VEN_1002&DEV_73BF&SUBSYS_67051EAE&REV_C3\6&17227D54&0&00000019
// - Adapter UDID: PCI_VEN_1002&DEV_73BF&SUBSYS_67051EAE&REV_C3_6&17227D54&0&00000019A
// - Capabilities: (prot(monitor)
//                  type(LCD)
//                  model(ACER XV272U P)
//                  cmds(01 02 03 07 0C E3 F3)
//                  vcp(04 10 12 14(05 06 08 0B) 16 18 1A 59 5A 5B 5C 5D 5E 60(0F 11 12)62 9B 9C 9D 9E 9F A0 D6 E0(00 04 05 06) E1(00 01 02)E2(00 01 02 03 05 06 07 0B 10 11 12)E3 E4 E5 E7(00 01 02) E8(00 01 02 03 04))
//                  mswhql(1)
//                  asset_eep(40)
//                  mccs_ver(2.2))
// - DDC/CI: MCCS Version 2.2
// - Protocol: monitor
// - Model: ACER XV272U P
// - Microsoft Windows Hardware Quality Lab Test: true
//
// Display 1: FS2333
// - Adapter: AMD Radeon RX 6800
// - Adapter Display: \\.\DISPLAY1
// - Adapter Driver: \Registry\Machine\System\CurrentControlSet\Control\Video\{CDC2A0FD-25FE-11EC-9F6E-806E6F6E6963}\0000
// - Adapter PnP ID: PCI\VEN_1002&DEV_73BF&SUBSYS_67051EAE&REV_C3\6&17227D54&0&00000019
// - Adapter UDID: PCI_VEN_1002&DEV_73BF&SUBSYS_67051EAE&REV_C3_6&17227D54&0&00000019A
// - Capabilities: (prot(monitor)
//                  type(LCD)
//                  model(FS333)
//                  cmds(01 02 03 07 0C E3 F3)
//                  vp(02 04 08 10 12 14(01 02 03 0405 06 08 09) 16 18 1A 62 8A 90 6 C0 DF E0 E1)
//                  mswhql(1)
//                  mccs?_ve2.0))
// Error: Capability string could not be parsed
//
// Caused by:
//     IsA
// error: process didn't exit successfully: `target\debug\cfgmon.exe list` (exit code: 1)
