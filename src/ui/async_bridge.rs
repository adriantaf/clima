use std::cell::RefCell;
use std::future::Future;
use std::rc::Rc;

use tokio::runtime::Handle;
use tokio::sync::oneshot;

/// A future running on the background Tokio runtime whose result is delivered
/// back to the GTK main context.
pub struct BackgroundTask {
    handle: Rc<RefCell<Option<gtk::glib::JoinHandle<()>>>>,
}

impl BackgroundTask {
    /// Runs `future` on the Tokio runtime and invokes `callback` on the GTK main
    /// context with its output.
    pub fn spawn<F, T, C>(runtime: &Handle, future: F, callback: C) -> Self
    where
        F: Future<Output = T> + Send + 'static,
        T: Send + 'static,
        C: FnOnce(T) + 'static,
    {
        let (sender, receiver) = oneshot::channel();
        runtime.spawn(async move {
            let _ = sender.send(future.await);
        });

        let handle: Rc<RefCell<Option<gtk::glib::JoinHandle<()>>>> = Rc::new(RefCell::new(None));
        let handle_for_future = Rc::clone(&handle);

        let join_handle = gtk::glib::MainContext::default().spawn_local(async move {
            let result = receiver.await;
            // Mark the task as finished before running the callback, so a
            // callback that starts a new task can never abort this source
            // while it is being dispatched.
            let _ = handle_for_future.borrow_mut().take();

            if let Ok(value) = result {
                callback(value);
            }
        });

        *handle.borrow_mut() = Some(join_handle);
        Self { handle }
    }

    /// Cancels the task if it is still pending. Calling this after completion
    /// is a no-op.
    pub fn cancel(&self) {
        if let Some(handle) = self.handle.borrow_mut().take() {
            handle.abort();
        }
    }
}

impl Drop for BackgroundTask {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn delivers_results_on_the_main_context() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");

        let main_loop = gtk::glib::MainLoop::new(Some(&gtk::glib::MainContext::default()), false);
        let completed = std::rc::Rc::new(std::cell::Cell::new(false));

        let main_loop_for_callback = main_loop.clone();
        let completed_for_callback = std::rc::Rc::clone(&completed);
        let task = BackgroundTask::spawn(runtime.handle(), async { 42_u32 }, move |value| {
            assert_eq!(value, 42);
            completed_for_callback.set(true);
            main_loop_for_callback.quit();
        });

        // Safety valve so a broken bridge makes the test fail instead of hanging.
        let timeout_loop = main_loop.clone();
        gtk::glib::timeout_add_local_once(Duration::from_secs(2), move || {
            timeout_loop.quit();
        });

        main_loop.run();
        drop(task);
        assert!(completed.get(), "callback did not run on the main context");
    }
}
