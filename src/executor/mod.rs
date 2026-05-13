pub mod powershell;
pub mod winapi;
pub mod factory;

pub use powershell::AsyncPowerShellExecutor;
pub use winapi::WinApiExecutor;
pub use factory::{ExecutorFactory, ExecutorType};

use crate::Result;
use crate::scheduler::task::Task;
use async_trait::async_trait;

#[async_trait]
pub trait Executor: Send + Sync {
    async fn execute(&self, task: &Task) -> Result<()>;
    fn name(&self) -> &str;
    fn is_available(&self) -> bool { true }
    fn requires_powershell(&self) -> bool {
        false
    }
}
