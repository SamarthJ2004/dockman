use serde::Deserialize;
use std::{collections::HashMap, path::PathBuf};

#[derive(Debug)]
pub struct Service {
    pub name: String,
    pub compose_path: PathBuf,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct RootCompose {
    pub include: Option<Vec<IncludeBlock>>,
}

#[derive(Debug, Deserialize)]
pub struct IncludeBlock {
    pub path: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ComposeFile {
    pub services: Option<HashMap<String, serde_yaml::Value>>,
}

#[derive(Debug)]
pub struct DependencyGraph {
    pub deps: HashMap<String, Vec<String>>,
    pub rev_deps: HashMap<String, Vec<String>>,
}
