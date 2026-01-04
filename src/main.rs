use std::{collections::HashMap, process::Command};

use anyhow::Context;

use crate::{
    actions::{build_down_plan, build_stop_plan, build_up_plan, confirm, execute_plan, print_plan},
    data_structures::{DependencyGraph, Service},
    docker_compose_parser::{group_services, load_services},
    docker_status::{DockerState, ServiceStatus, compute_service_status, format_status},
    ui_dialogue::{Action, build_items_from_group, select_action, select_services},
};

mod actions;
mod data_structures;
mod docker_compose_parser;
mod docker_status;
mod ui_dialogue;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let services = load_services().unwrap();

    let groups = group_services(&services);

    // print_service_list(groups);

    let items = build_items_from_group(groups);

    loop {
        let selected = select_services(&items)?;

        if selected.is_empty() {
            return Ok(());
        }

        println!("Selected: {:?}", selected);

        let action = select_action()?;

        if matches!(action, Action::Exit) {
            break;
        }

        run_action(action, selected, &services).await?;
    }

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

async fn run_action(
    action: Action,
    selected: Vec<String>,
    services: &[Service],
) -> anyhow::Result<()> {
    let dependency_graph = build_dependency_graph(&services);
    // println!("Dependency: {:?}", dependency_graph);

    let docker_state = DockerState::new()
        .await
        .with_context(|| "Docker is not running")?;
    // println!("States: {:?}", docker_state.states);
    let mut status = compute_service_status(&services, &dependency_graph, &docker_state);
    // println!("States after {:?}", status);

    // to add the stopped status for uncreated contained
    selected.iter().for_each(|service| {
        if !status.contains_key(service) {
            status.insert(service.clone(), ServiceStatus::Removed);
        }
    });

    match action {
        Action::Status => {
            for service in selected {
                println!(" - {:<25} {}", service, format_status(status[&service]))
            }
        }
        Action::Up => {
            let plan = build_up_plan(&dependency_graph, status, &selected);
            print_plan(&plan);
            if confirm()? {
                execute_plan(&plan)?;
            }
        }
        Action::Down => {
            let plan = build_down_plan(&dependency_graph, status, &selected);
            print_plan(&plan);
            if confirm()? {
                execute_plan(&plan)?;
            }
        }
        Action::Stop => {
            let plan = build_stop_plan(&dependency_graph, status, &selected);
            print_plan(&plan);
            if confirm()? {
                execute_plan(&plan)?;
            }
        }
        Action::Restart => {
            let down_plan = build_down_plan(&dependency_graph, status.clone(), &selected);
            print_plan(&down_plan);
            let up_plan = build_up_plan(&dependency_graph, status, &selected);
            print_plan(&up_plan);
            if confirm()? {
                execute_plan(&down_plan)?;
                execute_plan(&up_plan)?;
            }
        }
        Action::Pull => {
            for service in selected {
                Command::new("docker")
                    .args(["compose", "pull", &service])
                    .status()?;
            }
        }
        Action::Exit => {}
    }

    Ok(())
}
