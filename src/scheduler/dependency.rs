use crate::{ActiveKmsError, Result, SchedulerError};
use crate::scheduler::task::{Task, TaskId};
use std::collections::{HashMap, HashSet, VecDeque};

pub struct DependencyManager {
    tasks: HashMap<TaskId, Task>,
}

impl DependencyManager {
    pub fn new() -> Self {
        Self {
            tasks: HashMap::new(),
        }
    }

    pub fn add_task(&mut self, task: Task) -> Result<()> {
        let task_id = task.id.clone();
        
        let missing_deps: Vec<String> = task.dependencies
            .iter()
            .filter(|dep_id| !self.tasks.contains_key(*dep_id))
            .cloned()
            .collect();
        
        if !missing_deps.is_empty() {
            return Err(ActiveKmsError::from(SchedulerError::MissingDependencies {
                task_id,
                missing_deps: missing_deps.join(", "),
            }));
        }
        
        self.tasks.insert(task_id, task);
        
        Ok(())
    }

    pub fn topological_sort(&self) -> Result<Vec<TaskId>> {
        let mut in_degree: HashMap<TaskId, usize> = HashMap::new();
        let mut graph: HashMap<TaskId, Vec<TaskId>> = HashMap::new();
        let mut all_tasks: HashSet<TaskId> = HashSet::new();

        for (task_id, task) in &self.tasks {
            all_tasks.insert(task_id.clone());
            in_degree.entry(task_id.clone()).or_insert(0);
            
            for dep_id in &task.dependencies {
                all_tasks.insert(dep_id.clone());
                graph.entry(dep_id.clone()).or_default().push(task_id.clone());
                *in_degree.entry(task_id.clone()).or_insert(0) += 1;
            }
        }

        let mut queue: VecDeque<TaskId> = VecDeque::new();
        for task_id in &all_tasks {
            if in_degree.get(task_id).copied().unwrap_or(0) == 0 {
                queue.push_back(task_id.clone());
            }
        }

        let mut result = Vec::new();
        while let Some(task_id) = queue.pop_front() {
            result.push(task_id.clone());
            
            if let Some(neighbors) = graph.get(&task_id) {
                for neighbor in neighbors {
                    if let Some(degree) = in_degree.get_mut(neighbor) {
                        *degree -= 1;
                        if *degree == 0 {
                            queue.push_back(neighbor.clone());
                        }
                    }
                }
            }
        }

        if result.len() != all_tasks.len() {
            return Err(ActiveKmsError::from(SchedulerError::CircularDependency));
        }

        Ok(result)
    }

    pub fn get_dependencies(&self, task_id: &TaskId) -> Option<Vec<TaskId>> {
        self.tasks.get(task_id).map(|task| task.dependencies.clone())
    }

    pub fn get_dependents(&self, task_id: &TaskId) -> Vec<TaskId> {
        let mut dependents = Vec::new();
        for (id, task) in &self.tasks {
            if task.dependencies.contains(task_id) {
                dependents.push(id.clone());
            }
        }
        dependents
    }

    pub fn has_cycle(&self) -> bool {
        self.topological_sort().is_err()
    }

    pub fn validate(&self) -> Result<Vec<TaskId>> {
        self.topological_sort()
    }

    pub fn task_count(&self) -> usize {
        self.tasks.len()
    }

    pub fn get_task_ids(&self) -> Vec<TaskId> {
        self.tasks.keys().cloned().collect()
    }

    pub fn get_task(&self, task_id: &TaskId) -> Option<&Task> {
        self.tasks.get(task_id)
    }
}

impl Default for DependencyManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_topological_sort() {
        let mut manager = DependencyManager::new();
        
        let task_b = Task::new("task_b", "Task B");
        manager.add_task(task_b).unwrap();
        
        let task_a = Task::new("task_a", "Task A")
            .with_dependency("task_b");
        manager.add_task(task_a).unwrap();
        
        let sorted = manager.topological_sort().unwrap();
        assert_eq!(sorted, vec!["task_b", "task_a"]);
    }

    #[test]
    fn test_cycle_detection() {
        let mut manager = DependencyManager::new();
        
        let task_a = Task::new("task_a", "Task A")
            .with_dependency("task_b");
        let task_b = Task::new("task_b", "Task B")
            .with_dependency("task_a");
        
        manager.tasks.insert("task_a".to_string(), task_a);
        manager.tasks.insert("task_b".to_string(), task_b);
        
        assert!(manager.has_cycle());
    }
}
