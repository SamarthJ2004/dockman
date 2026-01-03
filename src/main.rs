use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::Context;
use serde::Deserialize;

#[derive(Debug)]
struct Service {
    name: String,
    compose_path: PathBuf,
}

#[derive(Debug, Deserialize)]
struct RootCompose {
    include: Option<Vec<IncludeBlock>>,
}

#[derive(Debug, Deserialize)]
struct IncludeBlock {
    path: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct ComposeFile {
    services: Option<HashMap<String, serde_yaml::Value>>,
}

fn main() {
    let services = load_services().unwrap();
    // println!("{:?}", services);

    let groups = group_services(services);
    // println!("{:?}", groups);

    print_service_list(groups);
}

fn load_services() -> anyhow::Result<Vec<Service>> {
    dotenvy::dotenv().ok();

    let mut services = Vec::new();

    let include_path = env::var("INCLUDE_PATH").expect("INCLUDE_PATH is not a set");
    println!("{include_path}");

    let root_docker_compose_path = Path::new(&include_path).join("docker-compose.yml");
    // println!("{:?}", root_docker_compose_path);

    let root_docker_compose_content = fs::read_to_string(&root_docker_compose_path)
        .with_context(|| format!("Unable to read {:?}", root_docker_compose_path))?;
    // println!("{:?}", root_docker_compose_content);

    let root_docker_compose_service_list: RootCompose =
        serde_yaml::from_str(&root_docker_compose_content)
            .context("Failed to parse root docker-compose.yml")?;
    println!("{:?}", root_docker_compose_service_list);

    if let Some(includes) = root_docker_compose_service_list.include {
        for block in includes {
            for raw_path in block.path {
                let full_path = raw_path.replace("${INCLUDE_PATH}", &include_path);

                load_compose_file(full_path, &mut services);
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

    if let Some(services_map) = service_compose_parsed.services {
        for service_name in services_map.keys() {
            services.push(Service {
                name: service_name.to_string(),
                compose_path: PathBuf::from(&path),
            })
        }
    }

    Ok(())
}

fn group_services(services: Vec<Service>) -> BTreeMap<String, Vec<String>> {
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for service in services {
        let group = group_from_path(&service.compose_path);
        groups.entry(group).or_default().push(service.name);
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

fn print_service_list(groups: BTreeMap<String, Vec<String>>) {
    println!("all\n");

    for (group, services) in groups {
        println!("{group}");
        for service in services {
            println!("  - {service}");
        }
        println!();
    }
}
