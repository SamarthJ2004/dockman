use std::collections::{BTreeMap, BTreeSet};

use dialoguer::{MultiSelect, Select, theme::ColorfulTheme};

#[derive(Debug)]
enum ItemKind {
    All,
    Group(String),
    Service { group: String, display: String },
}

#[derive(Debug)]
pub struct Item {
    label: String,
    kind: ItemKind,
}

#[derive(Debug)]
pub enum Action {
    Status,
    Up,
    Down,
    Stop,
    Restart,
    Pull,
    Exit,
}

pub fn build_items_from_group(groups: BTreeMap<String, Vec<String>>) -> Vec<Item> {
    let mut items = Vec::new();

    items.push(Item {
        label: String::from("all"),
        kind: ItemKind::All,
    });

    for (group, services) in groups {
        items.push(Item {
            label: group.clone(),
            kind: ItemKind::Group(group.clone()),
        });

        services.iter().for_each(|value| {
            items.push(Item {
                label: format!("  - {}", value),
                kind: ItemKind::Service {
                    group: group.to_string(),
                    display: value.clone(),
                },
            })
        });
    }

    // println!("Items: {:?}", items);
    items
}

pub fn select_services(items: &[Item]) -> anyhow::Result<Vec<String>> {
    let theme = ColorfulTheme::default();

    println!("\n\n");

    let selections = MultiSelect::with_theme(&theme)
        .with_prompt("Select services (SPACE to toggle, ENTER to confirm, ESC/Q to exit)")
        .items(items.iter().map(|i| i.label.clone()).collect::<Vec<_>>())
        // .max_length(4)
        .interact_opt()?;

    match selections {
        Some(selected) => Ok(resolve_selection(items, &selected)),
        None => {
            println!("Nothing selected");
            Ok(Vec::new())
        }
    }
}

fn resolve_selection(items: &[Item], picks: &[usize]) -> Vec<String> {
    if picks
        .iter()
        .any(|&i| matches!(items[i].kind, ItemKind::All))
    {
        return items
            .iter()
            .filter_map(|it| {
                if let ItemKind::Service { display, .. } = &it.kind {
                    Some(display.clone())
                } else {
                    None
                }
            })
            .collect();
    }

    let mut selected: BTreeSet<String> = BTreeSet::new();

    for &i in picks {
        match &items[i].kind {
            ItemKind::Service { display, .. } => {
                selected.insert(display.clone());
            }
            ItemKind::Group(group) => {
                for it in items {
                    if let ItemKind::Service { group: g, display } = &it.kind {
                        if group == g {
                            selected.insert(display.clone());
                        }
                    }
                }
            }
            ItemKind::All => {}
        }
    }

    selected.into_iter().collect()
}

pub fn select_action() -> anyhow::Result<Action> {
    let actions = ["status", "up", "down", "stop", "pull", "restart", "exit"];

    let idx = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Choose action")
        .items(&actions)
        .default(0)
        .interact()?;

    Ok(match actions[idx] {
        "status" => Action::Status,
        "up" => Action::Up,
        "down" => Action::Down,
        "stop" => Action::Stop,
        "restart" => Action::Restart,
        "pull" => Action::Pull,
        _ => Action::Exit,
    })
}
