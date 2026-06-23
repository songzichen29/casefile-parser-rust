use std::sync::atomic::{AtomicUsize, Ordering};

/// 线程安全的进度输出。
pub struct Progress {
    /// 总文件数。
    total: usize,
    /// 已完成的文件数。
    done: AtomicUsize,
    /// 是否静默模式。
    quiet: bool,
}

impl Progress {
    pub fn new(total: usize, quiet: bool) -> Self {
        Self {
            total,
            done: AtomicUsize::new(0),
            quiet,
        }
    }

    /// 在处理文件前输出进度信息。
    pub fn start(&self, index: usize, filename: &str) {
        if self.quiet {
            return;
        }
        eprintln!(
            "[INFO] [{}/{}] 解析: {}",
            index + 1,
            self.total,
            filename
        );
    }

    /// 文件处理完成后调用。
    pub fn mark_done(&self) {
        self.done.fetch_add(1, Ordering::SeqCst);
    }

    /// 返回已完成的文件数。
    pub fn completed(&self) -> usize {
        self.done.load(Ordering::SeqCst)
    }

    /// 输出完成摘要。
    pub fn summary(&self, success: usize, fail: usize) {
        if self.quiet {
            return;
        }
        eprintln!(
            "\n[INFO] 全部完成: {} 成功, {} 失败",
            success, fail
        );
    }
}
