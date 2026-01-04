use bollard::{Docker, secret::ContainerSummaryStateEnum};
use colored::*;
use std::collections::HashMap;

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
