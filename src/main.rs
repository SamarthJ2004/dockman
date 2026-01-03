use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::Context;
use colored::*;
use serde::Deserialize;

use bollard::{Docker, secret::ContainerSummaryStateEnum};

#[derive(Debug)]
struct Service {
    name: String,
    compose_path: PathBuf,
    depends_on: Vec<String>,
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

#[derive(Debug)]
struct DependencyGraph {
    deps: HashMap<String, Vec<String>>,
    rev_deps: HashMap<String, Vec<String>>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum ServiceStatus {
    Running,
    Stopped,
    Error,
}

struct DockerState {
    states: HashMap<String, bool>,
}

impl DockerState {
    pub async fn new() -> anyhow::Result<Self> {
        let docker = Docker::connect_with_local_defaults()?;

        let containers = docker
            .list_containers(Some(bollard::query_parameters::ListContainersOptions {
                all: true,
                ..Default::default()
            }))
            .await?;

        let mut states = HashMap::new();

        for c in containers {
            let labels = match c.labels {
                Some(l) => l,
                None => continue,
            };

            let service = match labels.get("com.docker.compose.service") {
                Some(s) => s,
                None => continue,
            };

            let running = matches!(c.state, Some(ContainerSummaryStateEnum::RUNNING));

            states.insert(service.to_owned(), running);
        }

        Ok(Self { states })
    }
}

#[tokio::main]
async fn main() {
    let services = load_services().unwrap();
    // println!("{:?}", services);

    let groups = group_services(&services);
    // println!("{:?}", groups);

    print_service_list(groups);

    let dependency_graph = build_dependency_graph(&services);
    println!("Dependency: {:?}", dependency_graph);

    let docker_state = DockerState::new().await.unwrap();
    println!("States: {:?}", docker_state.states);
    let status = compute_service_status(&services, &dependency_graph, &docker_state);
    println!("States after {:?}", status);

    for service in services {
        println!(
            " - {:<25} {}",
            service.name,
            format_status(if status.contains_key(&service.name) {
                status[&service.name]
            } else {
                ServiceStatus::Stopped
            })
        )
    }

    let _ = DockerState::new().await;
}

fn load_services() -> anyhow::Result<Vec<Service>> {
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

fn group_services(services: &Vec<Service>) -> BTreeMap<String, Vec<String>> {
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

fn build_dependency_graph(services: &[Service]) -> DependencyGraph {
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    let mut rev_deps: HashMap<String, Vec<String>> = HashMap::new();

    for service in services {
        deps.entry(service.name.clone())
            .or_default()
            .extend(service.depends_on.iter().cloned());

        for dep in &service.depends_on {
            rev_deps
                .entry(dep.clone())
                .or_default()
                .push(service.name.clone());
        }
    }

    DependencyGraph { deps, rev_deps }
}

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

fn format_status(s: ServiceStatus) -> ColoredString {
    match s {
        ServiceStatus::Running => "running".green(),
        ServiceStatus::Stopped => "stopped".yellow(),
        ServiceStatus::Error => "error".red(),
    }
}

fn compute_service_status(
    services: &[Service],
    graph: &DependencyGraph,
    docker_state: &DockerState,
) -> HashMap<String, ServiceStatus> {
    let mut status = compute_raw_status(services, docker_state);
    propagate_dependency_failures(graph, &mut status);

    status
}

fn compute_raw_status(
    services: &[Service],
    docker_state: &DockerState,
) -> HashMap<String, ServiceStatus> {
    let mut status = HashMap::new();

    for service in services {
        if let Some(&running) = docker_state.states.get(&service.name) {
            status.insert(
                service.name.clone(),
                if running {
                    ServiceStatus::Running
                } else {
                    ServiceStatus::Stopped
                },
            );
        };
    }

    status
}

fn propagate_dependency_failures(
    graph: &DependencyGraph,
    status: &mut HashMap<String, ServiceStatus>,
) {
    let services: Vec<String> = status.keys().cloned().collect();

    for service in services {
        if let Some(deps) = graph.deps.get(&service) {
            for dep in deps {
                if let Some(dep_status) = status.get(dep) {
                    if *dep_status != ServiceStatus::Running {
                        status.insert(service.clone(), ServiceStatus::Error);
                        break;
                    }
                }
            }
        }
    }
}
