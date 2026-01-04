use std::collections::HashMap;

use anyhow::Context;

use crate::{
    data_structures::{DependencyGraph, Service},
    docker_compose_parser::{group_services, load_services, print_service_list},
    docker_status::{DockerState, ServiceStatus, compute_service_status, format_status},
    ui_dialogue::{build_items_from_group, select_services},
};

mod data_structures;
mod docker_compose_parser;
mod docker_status;
mod ui_dialogue;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let services = load_services().unwrap();

    let groups = group_services(&services);

    // print_service_list(groups);

    let dependency_graph = build_dependency_graph(&services);
    // println!("Dependency: {:?}", dependency_graph);

    let docker_state = DockerState::new()
        .await
        .with_context(|| "Docker is not running")?;
    // println!("States: {:?}", docker_state.states);
    let status = compute_service_status(&services, &dependency_graph, &docker_state);
    // println!("States after {:?}", status);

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

    let items = build_items_from_group(groups);
    let selected = select_services(&items)?;

    if selected.is_empty() {
        return Ok(());
    }

    println!("Selected: {:?}", selected);

    Ok(())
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
