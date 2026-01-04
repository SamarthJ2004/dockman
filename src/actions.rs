use std::{
    collections::{HashMap, HashSet, VecDeque},
    process::Command,
};

use crate::{data_structures::DependencyGraph, docker_status::ServiceStatus};

#[derive(Debug)]
enum PlanStep {
    Start(String),
    Stop(String),
    Pause(String),
    Skip(String, &'static str),
}

#[derive(Debug)]
pub struct ExecutionPlan {
    steps: Vec<PlanStep>,
}

fn expand_dependencies(graph: &DependencyGraph, targets: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();

    for t in targets {
        queue.push_back(t.clone());
    }

    while let Some(service) = queue.pop_front() {
        if seen.insert(service.clone()) {
            if let Some(deps) = graph.deps.get(&service) {
                for dep in deps {
                    queue.push_back(dep.clone());
                }
            }
        }
    }

    seen.into_iter().collect()
}

fn expand_dependents(graph: &DependencyGraph, targets: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut queue = VecDeque::new();

    for t in targets {
        queue.push_back(t.clone());
    }

    while let Some(service) = queue.pop_front() {
        if seen.insert(service.clone()) {
            if let Some(rev_deps) = graph.rev_deps.get(&service) {
                for rev_dep in rev_deps {
                    queue.push_back(rev_dep.clone());
                }
            }
        }
    }

    seen.into_iter().collect()
}

fn topo_sort(graph: &DependencyGraph, services: &[String]) -> Vec<String> {
    let mut result = Vec::new();

    let mut remaining = services.to_vec();

    while !remaining.is_empty() {
        let mut progressed = false;

        let next_remaining = remaining
            .iter()
            .filter(|&svc| {
                let deps_done = graph
                    .deps
                    .get(svc)
                    .map(|deps| deps.iter().all(|d| !remaining.contains(d)))
                    .unwrap_or(true);

                if deps_done {
                    result.push(svc.clone());
                    progressed = true;
                    false
                } else {
                    true
                }
            })
            .cloned()
            .collect();

        remaining = next_remaining;

        if !progressed {
            break;
        }
    }

    result
}

pub fn build_up_plan(
    graph: &DependencyGraph,
    status: HashMap<String, ServiceStatus>,
    selected: &[String],
) -> ExecutionPlan {
    let expanded = expand_dependencies(graph, selected);
    let ordered = topo_sort(graph, &expanded);

    let mut steps = Vec::new();

    for service in ordered {
        match status.get(&service) {
            Some(ServiceStatus::Running) => {
                steps.push(PlanStep::Skip(service, "already running"));
            }
            _ => {
                steps.push(PlanStep::Start(service));
            }
        }
    }

    ExecutionPlan { steps }
}

pub fn build_down_plan(
    graph: &DependencyGraph,
    status: HashMap<String, ServiceStatus>,
    selected: &[String],
) -> ExecutionPlan {
    let expanded = expand_dependents(graph, selected);
    let mut ordered = topo_sort(graph, &expanded);
    ordered.reverse();

    let mut steps = Vec::new();

    for service in ordered {
        match status.get(&service) {
            Some(ServiceStatus::Removed) => {
                steps.push(PlanStep::Skip(service, "already removed"));
            }
            _ => steps.push(PlanStep::Stop(service)),
        }
    }

    ExecutionPlan { steps }
}

pub fn build_stop_plan(
    graph: &DependencyGraph,
    status: HashMap<String, ServiceStatus>,
    selected: &[String],
) -> ExecutionPlan {
    let expanded = expand_dependents(graph, selected);
    let mut ordered = topo_sort(graph, &expanded);
    ordered.reverse();

    let mut steps = Vec::new();

    for service in ordered {
        match status.get(&service) {
            Some(ServiceStatus::Paused) => {
                steps.push(PlanStep::Skip(service, "already paused"));
            }
            Some(ServiceStatus::Removed) => {
                steps.push(PlanStep::Skip(service, "already removed"));
            }
            _ => steps.push(PlanStep::Pause(service)),
        }
    }

    ExecutionPlan { steps }
}

pub fn print_plan(plan: &ExecutionPlan) {
    println!("\nPlan: ");

    for step in &plan.steps {
        match step {
            PlanStep::Start(s) => println!(" ▶ start   {}", s),
            PlanStep::Stop(s) => println!(" ▶ stop    {}", s),
            PlanStep::Pause(s) => println!("⏸ pause    {}", s),
            PlanStep::Skip(s, r) => println!(" ⏭ skip    {} ({})", s, r),
        }
    }
}

pub fn confirm() -> anyhow::Result<bool> {
    use dialoguer::Confirm;
    Ok(Confirm::new()
        .with_prompt("Proceed?")
        .default(false)
        .interact()?)
}

pub fn execute_plan(plan: &ExecutionPlan) -> anyhow::Result<()> {
    for step in &plan.steps {
        match step {
            PlanStep::Start(svc) => {
                Command::new("docker")
                    .args(["compose", "up", "-d", svc])
                    .status()?;
            }
            PlanStep::Stop(svc) => {
                Command::new("docker")
                    .args(["compose", "down", svc])
                    .status()?;
            }
            PlanStep::Pause(svc) => {
                Command::new("docker")
                    .args(["compose", "stop", svc])
                    .status()?;
            }
            PlanStep::Skip(_, _) => {}
        }
    }
    Ok(())
}
