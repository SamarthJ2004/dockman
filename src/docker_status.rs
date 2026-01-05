use bollard::{
    Docker,
    secret::{ContainerSummaryStateEnum, Port},
};
use colored::*;
use std::collections::{HashMap, HashSet};

use crate::data_structures::{DependencyGraph, Service};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum ServiceStatus {
    Running,
    Removed,
    Paused,
    Error,
}

pub struct DockerState {
    pub states: HashMap<String, bool>,
    pub ports: HashMap<String, Vec<Port>>,
    pub images: HashMap<String, String>,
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

        // println!("Containers: {:?}", containers);

        let mut states = HashMap::new();
        let mut ports = HashMap::new();
        let mut images = HashMap::new();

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
            if let Some(port) = c.ports {
                ports.insert(service.clone(), port);
            }
            if let Some(image) = c.image {
                images.insert(service.clone(), image);
            }

            states.insert(service.to_owned(), running);
        }

        // println!("Ports: {:?}", ports);
        // println!("Images: {:?}", images);

        Ok(Self {
            states,
            ports,
            images,
        })
    }
}

pub fn format_status(s: ServiceStatus) -> ColoredString {
    match s {
        ServiceStatus::Running => "running".green(),
        ServiceStatus::Removed => "removed".yellow(),
        ServiceStatus::Paused => "paused".bright_yellow(),
        ServiceStatus::Error => "error".red(),
    }
}

pub fn compute_service_status(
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
                    ServiceStatus::Paused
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

pub fn print_status(
    selected: &[String],
    status: HashMap<String, ServiceStatus>,
    docker_state: &DockerState,
) {
    println!(
        "{:<25} {:<10} {:<25} {}",
        "SERVICE", "STATE", "PORTS", "IMAGE"
    );
    println!("{}", "-".repeat(100));

    for service in selected {
        let ports_str = docker_state
            .ports
            .get(service)
            .map(|p| normalize_ports(p))
            .unwrap_or_else(|| "-".to_string());

        let image_str = docker_state
            .images
            .get(service)
            .map(|s| {
                if let Some(pos) = s.find("@sha256") {
                    &s[..pos]
                } else {
                    s.as_str()
                }
            })
            .unwrap_or("-");

        println!(
            "{:<25} {:<10} {:<25} {}",
            service,
            format_status(status[service]),
            ports_str,
            image_str
        );
    }
}

fn normalize_ports(ports: &[Port]) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for p in ports {
        let pub_p = match p.public_port {
            Some(p) => p,
            None => continue,
        };

        let priv_p = p.private_port;
        let proto = p.typ.clone().unwrap_or(bollard::secret::PortTypeEnum::TCP);

        let key = (pub_p, priv_p, proto.to_string());
        if !seen.insert(key.clone()) {
            continue;
        }

        let s = if pub_p == priv_p {
            format!("{pub_p}/{proto}")
        } else {
            format!("{pub_p}->{priv_p}/{proto}")
        };

        out.push(s);
    }

    out.sort();
    if out.is_empty() {
        "-".to_string()
    } else {
        out.join(",")
    }
}
