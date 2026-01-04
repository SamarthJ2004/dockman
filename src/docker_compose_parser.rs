use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

use crate::data_structures::{ComposeFile, RootCompose, Service};
use anyhow::Context;

pub fn load_services() -> anyhow::Result<Vec<Service>> {
    dotenvy::dotenv().ok();

    let mut services = Vec::new();

    let include_path = env::var("INCLUDE_PATH").expect("INCLUDE_PATH is not a set");
    // println!("{include_path}");

    let root_docker_compose_path = Path::new(&include_path).join("docker-compose.yml");
    // println!("{:?}", root_docker_compose_path);

    let root_docker_compose_content = fs::read_to_string(&root_docker_compose_path)
        .with_context(|| format!("Unable to read {:?}", root_docker_compose_path))?;
    // println!("{:?}", root_docker_compose_content);

    let root_docker_compose_service_list: RootCompose =
        serde_yaml::from_str(&root_docker_compose_content)
            .context("Failed to parse root docker-compose.yml")?;
    // println!("{:?}", root_docker_compose_service_list);

    if let Some(includes) = root_docker_compose_service_list.include {
        for block in includes {
            for raw_path in block.path {
                let full_path = raw_path.replace("${INCLUDE_PATH}", &include_path);

                let _ = load_compose_file(full_path, &mut services);
            }
        }
    }

    Ok(services)
}

fn load_compose_file(path: String, services: &mut Vec<Service>) -> anyhow::Result<()> {
    let service_compose_content = fs::read_to_string(Path::new(&path))
        .with_context(|| format!("Failed to read {:?}", path))?;

    let service_compose_parsed: ComposeFile = serde_yaml::from_str(&service_compose_content)
        .with_context(|| format!("Failed to parse {:?}", service_compose_content))?;

    // println!("Parsed compose: {:?}", service_compose_parsed);

    if let Some(services_map) = service_compose_parsed.services {
        for (service_name, service_def) in services_map {
            services.push(Service {
                name: service_name.to_string(),
                compose_path: PathBuf::from(&path),
                depends_on: extract_depends_on(&service_def),
            })
        }
    }

    Ok(())
}

pub fn group_services(services: &Vec<Service>) -> BTreeMap<String, Vec<String>> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for service in services {
        let group = group_from_path(&service.compose_path);
        groups.entry(group).or_default().push(service.name.clone());
    }

    for services in groups.values_mut() {
        services.sort();
    }

    groups
}

fn group_from_path(path: &PathBuf) -> String {
    path.parent()
        .and_then(|p| p.file_name())
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_else(|| "root".to_string())
}

// pub fn print_service_list(groups: BTreeMap<String, Vec<String>>) {
//     println!("all\n");
//
//     for (group, services) in groups {
//         println!("{group}");
//         for service in services {
//             println!("  - {service}");
//         }
//         println!();
//     }
// }

fn extract_depends_on(service_def: &serde_yaml::Value) -> Vec<String> {
    let mut deps = Vec::new();

    let depends_on = match service_def.get("depends_on") {
        Some(v) => v,
        None => return deps,
    };

    match depends_on {
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                if let serde_yaml::Value::String(name) = item {
                    deps.push(name.clone());
                }
            }
        }
        _ => {
            eprintln!("Invalid depends on entry")
        }
    }

    deps
}
