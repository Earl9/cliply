use super::ViewMessage;
use crate::runtime::AppContext;
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;

type Task = Box<dyn FnOnce(&AppContext) -> Result<ViewMessage, String> + Send>;

pub struct TaskQueue {
    sender: Option<mpsc::Sender<Task>>,
    pub results: mpsc::Receiver<Result<ViewMessage, String>>,
    workers: Vec<JoinHandle<()>>,
}

impl TaskQueue {
    #[cfg(test)]
    pub(super) fn intercepted() -> (Self, mpsc::Receiver<Task>) {
        // 交互回归只接收任务，不执行剪贴板、数据库或系统窗口操作。
        let (sender, tasks) = mpsc::channel();
        let (_, results) = mpsc::channel();
        (
            Self {
                sender: Some(sender),
                results,
                workers: Vec::new(),
            },
            tasks,
        )
    }

    pub fn new(app: AppContext) -> std::io::Result<Self> {
        let (sender, tasks) = mpsc::channel::<Task>();
        let (results, receiver) = mpsc::channel();
        let tasks = Arc::new(Mutex::new(tasks));
        let mut queue = Self {
            sender: Some(sender),
            results: receiver,
            workers: Vec::new(),
        };
        for index in 0..2 {
            let tasks = tasks.clone();
            let results = results.clone();
            let app = app.clone();
            queue.workers.push(
                std::thread::Builder::new()
                    .name(format!("cliply-task-{index}"))
                    .spawn(move || loop {
                        let task = tasks
                            .lock()
                            .unwrap_or_else(|error| error.into_inner())
                            .recv();
                        let Ok(task) = task else {
                            break;
                        };
                        let result =
                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(&app)))
                                .unwrap_or_else(|_| {
                                    crate::logger::error(
                                        &app,
                                        "background_task_panicked",
                                        "后台任务异常中止",
                                    );
                                    Ok(ViewMessage::TaskPanicked)
                                });
                        if results.send(result).is_err() {
                            break;
                        }
                        app.wake();
                    })?,
            );
        }
        Ok(queue)
    }

    pub fn submit(
        &self,
        task: impl FnOnce(&AppContext) -> Result<ViewMessage, String> + Send + 'static,
    ) -> Result<(), String> {
        self.sender
            .as_ref()
            .ok_or("后台任务已停止")?
            .send(Box::new(task))
            .map_err(|_| "无法提交后台任务".into())
    }
}

impl Drop for TaskQueue {
    fn drop(&mut self) {
        self.sender.take();
        for worker in self.workers.drain(..) {
            if worker.join().is_err() {
                eprintln!("Cliply 后台任务异常退出");
            }
        }
    }
}
