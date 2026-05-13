pub mod task;
pub mod state;
pub mod dependency;
pub mod state_manager;
pub mod context;

use crate::executor::ExecutorFactory;
use crate::{ActiveKmsError, Config, Logger, Result, SchedulerError};
use crate::tasks::BusinessTask;
use crate::console::{AppEvent, EventBus};
use dashmap::DashMap;
use std::sync::Arc;
use std::sync::RwLock;
use std::sync::mpsc::Sender;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::mpsc as async_mpsc;

pub use task::{Task, TaskId, TaskPriority};
pub use state::{TaskState, TaskStatus};
pub use dependency::DependencyManager;
pub use state_manager::TaskStateManager;
pub use context::TaskExecutionContext;

pub struct TaskScheduler {
    business_tasks: Arc<DashMap<TaskId, Box<dyn BusinessTask>>>,
    state_manager: Arc<TaskStateManager>,
    dependency_manager: Arc<RwLock<DependencyManager>>,
    executor_factory: Arc<ExecutorFactory>,
    #[allow(dead_code)]
    config: Config,
    logger: Logger,
    event_sender: Option<Sender<AppEvent>>,
    pause_flag: Option<Arc<AtomicBool>>,
}

impl TaskScheduler {
    pub fn new(config: Config, logger: Logger) -> Self {
        Self {
            business_tasks: Arc::new(DashMap::new()),
            state_manager: Arc::new(TaskStateManager::new()),
            dependency_manager: Arc::new(RwLock::new(DependencyManager::new())),
            executor_factory: Arc::new(ExecutorFactory::new(config.clone(), logger.clone())),
            config,
            logger,
            event_sender: None,
            pause_flag: None,
        }
    }

    pub fn with_event_sender(mut self, sender: Sender<AppEvent>) -> Self {
        self.event_sender = Some(sender.clone());
        let new_manager = Arc::try_unwrap(self.state_manager)
            .unwrap_or_else(|arc| (*arc).clone())
            .with_event_sender(sender);
        self.state_manager = Arc::new(new_manager);
        self
    }

    pub fn with_pause_flag(mut self, flag: Arc<AtomicBool>) -> Self {
        self.pause_flag = Some(flag);
        self
    }

    pub async fn register_task(&self, mut task: Box<dyn BusinessTask>) -> Result<()> {
        if let Some(sender) = &self.event_sender {
            task.set_event_sender(sender.clone());
        }
        
        let task_def = task.to_task();
        let task_id = task_def.id.clone();
        
        let missing_deps: Vec<String> = task_def.dependencies
            .iter()
            .filter(|dep_id| !self.business_tasks.contains_key(*dep_id))
            .cloned()
            .collect();
        
        if !missing_deps.is_empty() {
            return Err(ActiveKmsError::from(SchedulerError::MissingDependencies {
                task_id,
                missing_deps: missing_deps.join(", "),
            }));
        }

        {
            let mut manager = self.dependency_manager.write()
                .expect("DependencyManager 锁获取失败");
            manager.add_task(task_def)?;
        }
        
        self.business_tasks.insert(task_id.clone(), task);
        
        let state = TaskState::new(task_id.clone());
        self.state_manager.insert_state(task_id, state);
        
        Ok(())
    }

    pub async fn register_tasks(&self, tasks: Vec<Box<dyn BusinessTask>>) -> Result<()> {
        for task in tasks {
            self.register_task(task).await?;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<Vec<TaskId>> {
        let manager = self.dependency_manager.read()
            .expect("DependencyManager 锁获取失败");
        manager.validate()
    }

    pub fn task_count(&self) -> usize {
        self.business_tasks.len()
    }

    async fn wait_while_paused(pause_flag: &Option<Arc<AtomicBool>>) {
        if let Some(flag) = pause_flag {
            while flag.load(Ordering::Relaxed) {
                tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
            }
        }
    }

    pub async fn execute_all(&self) -> Result<Vec<TaskState>> {
        let sorted_ids = {
            let manager = self.dependency_manager.read()
                .expect("DependencyManager 锁获取失败");
            manager.topological_sort()?
        };
        
        let (tx, mut rx) = async_mpsc::channel::<TaskId>(32);
        
        let business_tasks = self.business_tasks.clone();
        let state_manager = self.state_manager.clone();
        let executor_factory = self.executor_factory.clone();
        let logger = self.logger.clone();
        let event_sender = self.event_sender.clone();
        let pause_flag = self.pause_flag.clone();
        let dependency_manager = self.dependency_manager.clone();
        
        let worker = tokio::spawn(async move {
            while let Some(task_id) = rx.recv().await {
                Self::wait_while_paused(&pause_flag).await;
                
                if let Some(ref_entry) = business_tasks.get(&task_id) {
                    let business_task: &dyn BusinessTask = ref_entry.value().as_ref();
                    let task_name = business_task.name().to_string();
                    let task_id_clone = task_id.clone();
                    
                    let task_logger = logger.with_task(&task_id);
                    
                    task_logger.info(format!("开始执行: {}", task_name));
                    
                    state_manager.update_status(&task_id, TaskStatus::Running);
                    
                    let executor = executor_factory.create_executor(business_task.executor_type());
                    
                    let event_bus = event_sender.clone().map(EventBus::new);
                    
                    let context = TaskExecutionContext {
                        task_id: task_id.clone(),
                        task_name: task_name.clone(),
                        executor,
                        logger: logger.clone(),
                        event_bus,
                        state_manager: state_manager.clone(),
                    };
                    
                    let (task_timeout, max_retries, retry_delay) = {
                        let manager = dependency_manager.read()
                            .expect("DependencyManager 锁获取失败");
                        manager.get_task(&task_id)
                            .map(|t| (t.timeout, t.max_retries, t.retry_delay))
                            .unwrap_or((None, 0, Duration::from_secs(1)))
                    };
                    
                    let mut attempt = 0u8;
                    let result = loop {
                        let exec_result = if let Some(timeout) = task_timeout {
                            tokio::time::timeout(timeout, business_task.execute(&context)).await
                        } else {
                            Ok(business_task.execute(&context).await)
                        };
                        
                        match exec_result {
                            Ok(Ok(r)) => break Ok(r),
                            Ok(Err(e)) if e.is_skipped() => break Err(e),
                            Ok(Err(e)) if attempt < max_retries => {
                                attempt += 1;
                                task_logger.warning(format!("任务失败，重试 {}/{}: {}", attempt, max_retries, e));
                                tokio::time::sleep(retry_delay).await;
                            }
                            Ok(Err(e)) => break Err(e),
                            Err(_) if attempt < max_retries => {
                                attempt += 1;
                                task_logger.warning(format!("任务超时，重试 {}/{}", attempt, max_retries));
                                tokio::time::sleep(retry_delay).await;
                            }
                            Err(_) => {
                                state_manager.update_status(&task_id_clone, TaskStatus::Timeout);
                                task_logger.error(format!("任务超时，已达最大重试次数（{}次）", max_retries));
                                continue;
                            }
                        }
                    };
                    
                    match result {
                        Ok(_) => {
                            state_manager.update_status(&task_id_clone, TaskStatus::Success);
                            if attempt > 0 {
                                task_logger.success(format!("完成（重试{}次后成功）", attempt));
                            } else {
                                task_logger.success("完成");
                            }
                        }
                        Err(e) => {
                            if e.is_skipped() {
                                let reason = e.skipped_reason().unwrap_or("未知原因").to_string();
                                state_manager.update_status(&task_id_clone, TaskStatus::Skipped(reason.clone()));
                                task_logger.info(format!("跳过: {}", reason));
                            } else {
                                state_manager.update_status(&task_id_clone, TaskStatus::Failed(e.to_string()));
                                if attempt > 0 {
                                    task_logger.error(format!("失败（已重试{}次）: {}", attempt, e));
                                } else {
                                    task_logger.error(format!("失败: {}", e));
                                }
                            }
                        }
                    }
                }
            }
        });

        for task_id in sorted_ids {
            Self::wait_while_paused(&self.pause_flag).await;
            tx.send(task_id).await.map_err(|e| {
                ActiveKmsError::Other(format!("发送任务失败: {}", e))
            })?;
        }
        
        drop(tx);
        
        worker.await.map_err(|e| {
            ActiveKmsError::Other(format!("任务执行器异常: {}", e))
        })?;
        
        let results: Vec<TaskState> = self.state_manager.get_all_states();
        
        Ok(results)
    }

    pub fn get_task_state(&self, task_id: &str) -> Option<TaskState> {
        self.state_manager.get_state(task_id)
    }

    pub fn get_all_states(&self) -> Vec<TaskState> {
        self.state_manager.get_all_states()
    }

    pub fn cancel_task(&self, task_id: &TaskId) -> Result<()> {
        if self.state_manager.get_state(task_id).is_none() {
            return Err(SchedulerError::TaskNotFound(task_id.clone()).into());
        }
        
        self.state_manager.update_status(task_id, TaskStatus::Cancelled);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;

    struct MockTask {
        id: TaskId,
        name: String,
        dependencies: Vec<TaskId>,
        should_fail: bool,
    }

    impl MockTask {
        fn new(id: &str, name: &str) -> Self {
            Self {
                id: id.to_string(),
                name: name.to_string(),
                dependencies: vec![],
                should_fail: false,
            }
        }

        fn with_dependencies(mut self, deps: Vec<&str>) -> Self {
            self.dependencies = deps.iter().map(|s| s.to_string()).collect();
            self
        }

        #[allow(dead_code)]
        fn with_failure(mut self) -> Self {
            self.should_fail = true;
            self
        }
    }

    #[async_trait]
    impl BusinessTask for MockTask {
        fn id(&self) -> &TaskId {
            &self.id
        }

        fn name(&self) -> &str {
            &self.name
        }

        fn priority(&self) -> TaskPriority {
            TaskPriority::normal()
        }

        fn dependencies(&self) -> Vec<TaskId> {
            self.dependencies.clone()
        }

        async fn execute(&self, _context: &TaskExecutionContext) -> Result<()> {
            if self.should_fail {
                return Err(ActiveKmsError::Other("Mock task failed".to_string()));
            }
            Ok(())
        }
    }

    #[tokio::test]
    async fn test_scheduler_register_single_task() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let task = Box::new(MockTask::new("task_a", "Task A"));
        let result = scheduler.register_task(task).await;
        
        assert!(result.is_ok());
        assert!(scheduler.get_task_state("task_a").is_some());
    }

    #[tokio::test]
    async fn test_scheduler_register_multiple_tasks() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let tasks: Vec<Box<dyn BusinessTask>> = vec![
            Box::new(MockTask::new("task_a", "Task A")),
            Box::new(MockTask::new("task_b", "Task B")),
            Box::new(MockTask::new("task_c", "Task C")),
        ];

        let result = scheduler.register_tasks(tasks).await;
        
        assert!(result.is_ok());
        assert_eq!(scheduler.get_all_states().len(), 3);
    }

    #[tokio::test]
    async fn test_scheduler_missing_dependency_error() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let task = Box::new(MockTask::new("task_a", "Task A").with_dependencies(vec!["non_existent"]));
        let result = scheduler.register_task(task).await;
        
        assert!(result.is_err());
        
        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("缺少依赖任务"));
        assert!(error_msg.contains("task_a"));
        assert!(error_msg.contains("non_existent"));
    }

    #[tokio::test]
    async fn test_scheduler_multiple_missing_dependencies() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let task = Box::new(MockTask::new("task_a", "Task A")
            .with_dependencies(vec!["dep1", "dep2", "dep3"]));
        let result = scheduler.register_task(task).await;
        
        assert!(result.is_err());
        
        let error_msg = result.unwrap_err().to_string();
        assert!(error_msg.contains("dep1, dep2, dep3"));
    }

    #[tokio::test]
    async fn test_scheduler_valid_dependencies() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let task_a = Box::new(MockTask::new("task_a", "Task A"));
        let task_b = Box::new(MockTask::new("task_b", "Task B").with_dependencies(vec!["task_a"]));
        
        let result_a = scheduler.register_task(task_a).await;
        assert!(result_a.is_ok());
        
        let result_b = scheduler.register_task(task_b).await;
        assert!(result_b.is_ok());
    }

    #[tokio::test]
    async fn test_scheduler_execute_tasks() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let tasks: Vec<Box<dyn BusinessTask>> = vec![
            Box::new(MockTask::new("task_a", "Task A")),
            Box::new(MockTask::new("task_b", "Task B")),
        ];

        scheduler.register_tasks(tasks).await.unwrap();
        let results = scheduler.execute_all().await.unwrap();
        
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|r| r.status.is_success()));
    }

    #[tokio::test]
    async fn test_scheduler_execute_with_dependencies() {
        let config = Config::default();
        let logger = Logger::new(None);
        let scheduler = TaskScheduler::new(config, logger);

        let task_a = Box::new(MockTask::new("task_a", "Task A"));
        let task_b = Box::new(MockTask::new("task_b", "Task B").with_dependencies(vec!["task_a"]));
        
        scheduler.register_task(task_a).await.unwrap();
        scheduler.register_task(task_b).await.unwrap();
        
        let results = scheduler.execute_all().await.unwrap();
        
        assert_eq!(results.len(), 2);
        
        let task_a_result = results.iter().find(|r| r.task_id == "task_a").unwrap();
        let task_b_result = results.iter().find(|r| r.task_id == "task_b").unwrap();
        
        assert!(task_a_result.status.is_success());
        assert!(task_b_result.status.is_success());
    }
}
