use anyhow::{anyhow, Context, Result};
use structopt::StructOpt;

use ddc::{Backend, Monitor};
use mccs::caps::Capabilities;
use mccs::db::{Database, VcpFunction, VcpType};

#[derive(Debug, StructOpt)]
#[structopt(name = "cfgmon", about = "Monitor Configuration Tool")]
enum CfgMon {
    /// Get the current value of a VCP feature
    Get {
        #[structopt(flatten)]
        feature: VcpFeature,
    },
    /// Set the current value of a VCP feature
    Set {
        #[structopt(flatten)]
        feature: VcpFeature,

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
    let opts = CfgMon::from_args();

    match opts {
        CfgMon::Get {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
        } => cfgmon_get(monitor, feature, force),
        CfgMon::Set {
            feature:
                VcpFeature {
                    monitor,
                    feature,
                    force,
                },
            value,
        } => cfgmon_set(monitor, feature, force, value),
        CfgMon::List {
            monitor: Some(monitor),
        } => cfgmon_list_vcps(monitor),
        CfgMon::List { monitor: None } => cfgmon_list_monitors(),
    }
}

fn cfgmon_get(monitor: String, feature: String, force: bool) -> Result<()> {
    let backend = Backend::init();

    let monitor = get_monitor(&backend, &monitor).context("Could not find monitor")?;

    let caps = monitor
        .ci()
        .get_supported_controls()
        .context("Failed to get supported controls")?;

    let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
    let db = Database::new(caps.version().context("Missing MCCS version")?);

    let code = parse_num(&feature)
        .or_else(|| caps.find(&feature))
        .or_else(|| db.find(&feature))
        .context("Could not identify command code")?;

    if !caps.supports(code) && !force {
        return Err(anyhow!(
            "Code is not supported for Monitor. Use '--force' to skip code support checks."
        ));
    }

    let value = monitor
        .ci()
        .get_current(code)
        .context("Failed to get current command value")?;

    let prefer_dec = db
        .get(code)
        .map(|vcp| matches!(vcp.function, VcpFunction::Continuous))
        .unwrap_or(false);

    let name = db
        .get(code)
        .map(|vcp| vcp.name.clone())
        .unwrap_or_else(|| format!("{:#x}", code));

    if prefer_dec {
        println!("{}: {}", name, value)
    } else {
        println!("{}: {:#x}", name, value)
    };

    Ok(())
}

fn cfgmon_set(monitor: String, feature: String, force: bool, value: String) -> Result<()> {
    let backend = Backend::init();

    let monitor = get_monitor(&backend, &monitor).context("Could not find monitor")?;

    let caps = monitor
        .ci()
        .get_supported_controls()
        .context("Failed to get supported controls")?;

    let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
    let db = Database::new(caps.version().context("Missing MCCS version")?);

    let code = parse_num(&feature)
        .or_else(|| caps.find(&feature))
        .or_else(|| db.find(&feature))
        .context("Could not interpret command code")?;

    if !caps.supports(code) && !force {
        return Err(anyhow!(
            "Code is not supported for Monitor. Use '--force' to skip code support checks."
        ));
    }

    let value = parse_num(&value)
        .or_else(|| caps.find_value(code, &value))
        .context("Could not interpret command value")?;

    monitor
        .ci()
        .set_current(code, value as u32)
        .context("Failed to set current command value")?;

    let prefer_dec = db
        .get(code)
        .map(|vcp| matches!(vcp.function, VcpFunction::Continuous))
        .unwrap_or(false);

    let name = db
        .get(code)
        .map(|vcp| vcp.name.clone())
        .unwrap_or_else(|| format!("{:#x}", code));

    if prefer_dec {
        println!("{}: {}", name, value)
    } else {
        println!("{}: {:#x}", name, value)
    };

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
}

fn cfgmon_list_monitors() -> Result<()> {
    let backend = Backend::init();

    for (index, monitor) in backend.monitors()?.enumerate() {
        println!("Display {}: {}", index, monitor.name());

        display_monitor_details(&monitor);

        let caps = if let Ok(caps) = monitor.ci().get_supported_controls() {
            caps
        } else {
            println!("- DDC/CI: not supported");
            continue;
        };

        println!("- Capabilities: {}", caps);

        let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;

        display_monitor_capabilities(&caps);

        println!("");
    }

    Ok(())
}

fn cfgmon_list_vcps(monitor: String) -> Result<()> {
    let backend = Backend::init();

    let monitor = get_monitor(&backend, &monitor).context("Could not find monitor")?;

    display_monitor_details(&monitor);

    let caps = monitor
        .ci()
        .get_supported_controls()
        .context("Failed to get supported controls. DDC/CI probably not suported.")?;

    let caps = Capabilities::parse(&caps).context("Capability string could not be parsed")?;
    let db = Database::new(caps.version().context("Missing MCCS version")?);

    display_monitor_capabilities(&caps);

    println!("- VCP Features:");

    for &code in caps.commands() {
        let command = db.get(code);

        let code = format!("{:#x}", code);
        let name = command.map(|vcp| vcp.name.as_str()).unwrap_or("Unknown");
        let r#type = command
            .map(|vcp| match vcp.r#type {
                VcpType::ReadOnly => "RO",
                VcpType::WriteOnly => "WO",
                VcpType::ReadWrite => "RW",
            })
            .unwrap_or("??");
        let function = command
            .map(|vcp| match vcp.function {
                VcpFunction::Continuous => "C",
                VcpFunction::NonContinuous => "NC",
                VcpFunction::Table => "Table",
            })
            .unwrap_or("??");

        print!(
            "|-- {}: {} (Type: {}, Function: {})",
            code, name, r#type, function
        );
    }

    Ok(())
}

fn get_monitor(backend: &Backend, id: &str) -> Option<Monitor> {
    let monitors: Vec<Monitor> = backend.monitors().ok()?.collect();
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

fn parse_num(s: &str) -> Option<u8> {
    let s = s.trim();
    if s.starts_with("0x") || s.starts_with("0X") {
        u8::from_str_radix(&s[2..], 16).ok()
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
