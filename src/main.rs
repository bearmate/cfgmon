use cfgmon::monitor::{
    DisplayMonitor, FeatureValueAccess, FeatureValueType, MonitorCapabilities, PhysicalMonitor,
    PhysicalMonitorList, VcpDatabase,
};
use structopt::StructOpt;

#[derive(Debug, StructOpt)]
#[structopt(name = "cfgmon", about = "Monitor Configuration Tool")]
enum CfgMon {
    /// List all physical monitors and their capabilities
    List {
        /// Monitor name
        #[structopt(short, long)]
        monitor: Option<String>,
    },
    /// Set a VCP feature value
    Vcp {
        /// Monitor name
        #[structopt(short, long)]
        monitor: String,
        /// VCP feature code
        #[structopt(short, long)]
        feature: u8,
        /// VCP code Value
        #[structopt()]
        value: u32,
    },
}

fn main() {
    let args = CfgMon::from_args();

    match args {
        CfgMon::List { monitor } => list_monitors(monitor),
        CfgMon::Vcp {
            monitor,
            feature,
            value,
        } => set_monitor_vcp(monitor, feature, value),
    }
}

fn filter_monitors(physical_monitors: &[PhysicalMonitorList], filter: String) -> PhysicalMonitor {
    let mut monitors = physical_monitors
        .iter()
        .map(|mon| mon.iter())
        .flatten()
        .filter(|mon| mon.description() == filter.as_str());
    let monitor = monitors.next().unwrap_or_else(|| {
        eprintln!(
            "Could not find a phyiscal monitor with the name: {}",
            filter
        );
        std::process::exit(1)
    });
    if monitors.next().is_some() {
        eprintln!("The monitor name {} is ambiguous", filter);
        std::process::exit(1)
    };
    monitor
}

fn print_capabilities(caps: Option<MonitorCapabilities>) {
    if let Some(caps) = caps {
        println!("DDC/CI: supported");
        println!("Protocol: {}", caps.protocol());
        println!("Display Type: {}", caps.display_type());
        println!("Model: {}", caps.model());
        println!("Features:");

        let database = VcpDatabase::open(&caps);

        for (code, feature) in caps.features() {
            println!("\n- Code: {}", code);
            if let Some(desc) = database.feature(code) {
                println!("- Name: {}", desc.name.as_deref().unwrap_or("Unknown"));
                println!(
                    "- Description: {}",
                    desc.description.as_deref().unwrap_or("Unknown")
                );
                println!("- Group: {}", desc.group.as_deref().unwrap_or("Unknown"));

                let value_type = match desc.ty {
                    FeatureValueType::Unknown => "Unknown",
                    FeatureValueType::Continuous { interpretation: _ } => "Continuous",
                    FeatureValueType::NonContinuous {
                        values: _,
                        interpretation: _,
                    } => "Non Continuous",
                    FeatureValueType::Table { interpretation: _ } => "Table",
                };

                println!("- Value Type: {}", value_type);

                let access = match desc.access {
                    FeatureValueAccess::ReadOnly => "read only",
                    FeatureValueAccess::WriteOnly => "write only",
                    FeatureValueAccess::ReadWrite => "read and write",
                };

                println!("- Access: {}", access);
            } else {
                println!("- Name: {}", feature.name.as_deref().unwrap_or("Unknown"));
            }

            let features = feature
                .values
                .iter()
                .map(|(code, name)| {
                    if name.is_some() {
                        format!("{}: {}", code, name.as_deref().unwrap())
                    } else {
                        format!("{}", code)
                    }
                })
                .fold(String::new(), |s, elem| {
                    if s.is_empty() {
                        elem
                    } else {
                        format!("{}, {}", s, elem)
                    }
                });
            println!("- Values: [{}]", features);
        }
        println!("");
    } else {
        println!("DDC/CI: not supported");
    }
}

fn list_monitors(monitor: Option<String>) {
    eprintln!("Enumerating display monitors...");
    let display_monitors = DisplayMonitor::enumerate();

    eprintln!("Enumerating phyiscal monitors...");
    let physical_monitors: Vec<_> = display_monitors
        .into_iter()
        .map(|mon| mon.phyiscal_monitors())
        .collect();

    if let Some(monitor) = monitor {
        eprintln!("Searching for phyiscal monitor {}...", monitor);
        let monitor = filter_monitors(&physical_monitors, monitor);

        eprintln!("Querying phyical monitor capabilities...");
        let caps = monitor.capabilities();

        println!("Description: {}", monitor.description().to_string_lossy());
        print_capabilities(caps);
    } else {
        eprintln!("Enumerating display monitors and phyiscal monitors...");
        for (index, physical_monitors) in physical_monitors.iter().enumerate() {
            println!("Display Monitor {}:", index);
            for physical_monitor in physical_monitors.iter() {
                println!("- {}", physical_monitor.description().to_string_lossy());
            }
        }
    }
}

fn set_monitor_vcp(monitor: String, feature: u8, value: u32) {
    eprintln!("Enumerating display monitors...");
    let display_monitors = DisplayMonitor::enumerate();

    eprintln!("Enumerating phyiscal monitors...");
    let physical_monitors: Vec<_> = display_monitors
        .into_iter()
        .map(|mon| mon.phyiscal_monitors())
        .collect();

    eprintln!("Searching for phyiscal monitor {}...", monitor);
    let monitor = filter_monitors(&physical_monitors, monitor);

    eprintln!("Setting monitor vcp feature {} to value {}", feature, value);
    if let Err(err) = monitor.set_vcp_feature(feature, value) {
        eprintln!("Failed to set monitor vcp feature:\n{:#?}", err);
        std::process::exit(1)
    }
}
